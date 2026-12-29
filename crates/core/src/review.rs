//! Opt-in structural candidates. Never infer business intent from a single implementation.
use crate::facts::{Facts, Flow};
use crate::{Confidence, Evidence, Finding, Location, Severity};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Policy {
    pub forbidden: Vec<[String; 2]>,
    pub boundaries: Vec<String>,
    pub max_fan_out: Option<u32>,
}

fn inside(file: &str, prefix: &str) -> bool {
    file == prefix
        || file
            .strip_prefix(prefix)
            .is_some_and(|rest| rest.starts_with('/'))
}

fn issue(file: &str, line: usize, rule: &str, detail: String) -> Finding {
    Finding {
        rule_id: rule.into(),
        loc: Location {
            file: file.into(),
            start: line,
            end: line,
        },
        severity: Severity::Low,
        confidence: Confidence::Low,
        evidence: Evidence {
            detail,
            threshold: None,
        },
    }
}

fn local(flow: &Flow, file: &str, out: &mut Vec<Finding>) {
    let mut todo: Vec<_> = flow.entry.into_iter().collect();
    let mut live = BTreeSet::new();
    while let Some(i) = todo.pop() {
        if live.insert(i) {
            todo.extend(&flow.blocks[i].successors);
        }
    }
    for (i, b) in flow.blocks.iter().enumerate() {
        if !live.contains(&i) {
            out.push(issue(
                file,
                b.line,
                "unreachable_candidate",
                format!(
                    "{}: CFG 未找到入口到该块的路径，复核跳转和异常边",
                    flow.function
                ),
            ));
            continue;
        }
        if let [next] = b.successors.as_slice() {
            let after = &flow.blocks[*next];
            for var in &b.defines {
                if i != *next && after.defines.contains(var) && !after.uses.contains(var) {
                    out.push(issue(
                        file,
                        b.line,
                        "overwritten_assignment",
                        format!("{var} 在第 {} 行再次赋值，复核别名与副作用", after.line),
                    ));
                }
            }
        }
    }
}

pub fn analyze(facts: &Facts, policy: &Policy) -> Vec<Finding> {
    let mut out = Vec::new();
    let mut edges = BTreeSet::new();
    for r in facts.refers.iter().filter(|r| r.resolved) {
        if !edges.insert((&r.from_module, &r.to_module)) {
            continue;
        }
        for [a, b] in &policy.forbidden {
            if inside(&r.from_module, a) && inside(&r.to_module, b) {
                let mut f=issue(&r.from_module,1,"forbidden_dependency",format!("{} → {} 违反 {a} → {b} 禁止依赖约束；经允许的模块边界访问，避免新增反向依赖",r.from_module,r.to_module));
                f.severity = Severity::Medium;
                f.confidence = Confidence::High;
                out.push(f);
                break;
            }
        }
    }
    for m in &facts.modules {
        if policy.max_fan_out.is_some_and(|limit| m.fan_out > limit) {
            out.push(issue(
                &m.id,
                1,
                "fan_out_budget",
                format!(
                    "扇出 {} 超过预算 {}，按共同变化的职责划分；优先减少跨模块访问",
                    m.fan_out,
                    policy.max_fan_out.unwrap()
                ),
            ));
        }
    }
    let mut calls = BTreeMap::new();
    let mut incoming = BTreeMap::new();
    for c in &facts.calls {
        calls.entry(&c.caller).or_insert_with(Vec::new).push(c);
        if let Some(t) = &c.target {
            incoming
                .entry(t)
                .or_insert_with(BTreeSet::new)
                .insert(&c.caller);
        }
    }
    let flows: BTreeMap<_, _> = facts.flows.iter().map(|f| (&f.function, f)).collect();
    for f in &facts.funcs {
        let id = format!("{}:{}:{}", f.file, f.start, f.qualified);
        let Some(flow) = flows.get(&id) else {
            continue;
        };
        local(flow, &f.file, &mut out);
        if f.is_public
            || f.in_trait_impl
            || f.in_test_module
            || f.branches != 0
            || f.code_lines > 5
            || policy.boundaries.iter().any(|p| inside(&f.file, p))
        {
            continue;
        }
        let Some([call]) = calls.get(&id).map(Vec::as_slice) else {
            continue;
        };
        if call.target.as_ref().is_some_and(|t| t != &id)
            && incoming.get(&id).is_some_and(|sites| sites.len() == 1)
            && call.argc == Some(f.params as usize)
            && flow.blocks.len() == 1
            && flow.blocks[0].returned_args.as_ref().is_some_and(|args| {
                args.iter().map(String::as_str).eq(f
                    .parameters
                    .iter()
                    .map(|p| p.split(':').next().unwrap_or_default()))
            })
            && flow.blocks[0].kind.starts_with("return")
            && !f.token_bag.iter().any(|s| {
                matches!(
                    s.as_str(),
                    "LIT" | "+" | "-" | "*" | "/" | "=" | "?" | "!" | "await"
                )
            })
        {
            out.push(issue(&f.file,f.start,"single_use_forwarder",format!("{} 仅发现一个已解析调用方，参数原序转发，单句返回 {} 的结果。若没有隔离变化、转换协议或稳定接口的作用，考虑内联；保留必要扩展点",f.qualified,call.name)));
        }
    }
    out
}
