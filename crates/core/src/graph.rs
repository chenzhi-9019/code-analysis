//! 依赖图与架构缺陷：SCC、不稳定度、hub 与神组件。
//!
//! 图只由 `Refer.resolved == true` 的边构成；`Facts.modules` 可能为空（extractor 只落
//! funcs/refers），因此节点集合按「modules → funcs.file → 已解析引用两端」逐级回退推导。
//! 阈值一律取本仓库内分位数（`metrics::percentile`），不写死常数。

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use petgraph::algo::tarjan_scc;
use petgraph::graph::{DiGraph, NodeIndex};

use crate::facts::{Facts, Module};
use crate::metrics::percentile;
use crate::report::{Confidence, Evidence, Finding, Location, Severity};

/// 环路径最多展示的节点数（不含闭环回到起点的那一个）。
const MAX_CYCLE_NODES: usize = 6;

/// 循环依赖：SCC 大小 ≥ 2，或单节点自环。
pub const CYCLIC_DEPENDENCY: &str = "cyclic_dependency";
/// 不稳定依赖：依赖方向背离稳定性，即 `I(to) > I(from)`（δ = 0，严格大于）。
pub const UNSTABLE_DEPENDENCY: &str = "unstable_dependency";
/// hub：`fan_in + fan_out` 高于仓库 P95 的模块。
pub const HUB_LIKE: &str = "hub_like";
/// 神组件：模块 LOC 高于仓库 P95 的模块。
pub const GOD_COMPONENT: &str = "god_component";

/// 依赖图与架构缺陷的检出入口。
///
/// 只读入口，也检查单节点自环。
pub fn detect(facts: &Facts, settings: &crate::settings::Settings) -> Vec<Finding> {
    let graph = DepGraph::build(facts, settings);
    evaluate_graph(&graph)
}
pub fn analyze(facts: &mut Facts, settings: &crate::settings::Settings) -> Vec<Finding> {
    let graph = DepGraph::build(facts, settings);
    let result = evaluate_graph(&graph);
    facts.modules = graph.modules;
    result
}
fn evaluate_graph(graph: &DepGraph) -> Vec<Finding> {
    let mut findings = Vec::new();
    findings.extend(graph.cyclic_findings());
    findings.extend(graph.unstable_findings());
    findings.extend(graph.hub_findings());
    findings.extend(graph.god_findings());
    findings.sort_by(|a, b| a.sort_key().cmp(&b.sort_key()));
    findings
}

/// 由 facts 重新统计出来的依赖图。
///
/// `fan_in`/`fan_out`/`loc` 一律按边与函数重算：`Facts.modules` 里的同名字段可能为空或过期。
struct DepGraph {
    /// 按 id 升序排列的模块节点。
    modules: Vec<Module>,
    /// 去重后的有向边，按 `(from, to)` 升序。
    edges: Vec<(String, String)>,
    /// 本次生效的分位数（由 `--sensitivity` 插值，s=0.5 时是 90）。
    percentile_value: f64,
    /// 本次灵敏度，仅用于 evidence 交代来源。
    sensitivity: f64,
}

impl DepGraph {
    fn build(facts: &Facts, settings: &crate::settings::Settings) -> Self {
        // 节点集合：优先相信声明过的模块；extractor 未落 modules 时逐级回退推导。
        let mut ids: BTreeSet<String> = facts
            .modules
            .iter()
            .map(|module| module.id.clone())
            .filter(|id| !id.is_empty())
            .collect();
        if ids.is_empty() {
            ids.extend(
                facts
                    .funcs
                    .iter()
                    .map(|func| func.file.clone())
                    .filter(|id| !id.is_empty()),
            );
            for refer in &facts.refers {
                if !refer.resolved {
                    continue;
                }
                if !refer.from_module.is_empty() {
                    ids.insert(refer.from_module.clone());
                }
                // 目标模块只在「没有任何节点以它为 basename」时才作为独立节点加入；
                // 否则会把 `use crate::beta` 的 `beta` 与文件 `src/beta` 当成两个节点。
                let already_represented = ids
                    .iter()
                    .any(|id| basename(id) == refer.to_module.as_str());
                if !refer.to_module.is_empty() && !already_represented {
                    ids.insert(refer.to_module.clone());
                }
            }
        }

        // 只有 resolved 的边、且两端都能落到已知节点才进入图。
        //
        // 现实里 `use crate::alpha::Foo` 抽出来的 `to_module` 是 `alpha`，而模块 id 是
        // 文件路径 `rust/src/alpha`，两者对不上。这里做一次**保守**回退：只有 basename
        // 唯一匹配某个节点时才认这条边，避免同名模块把图连错。
        let mut edges: BTreeSet<(String, String)> = BTreeSet::new();
        for refer in &facts.refers {
            if !refer.resolved || refer.from_module.is_empty() || refer.to_module.is_empty() {
                continue;
            }
            let Some(from) = resolve_node(&ids, &refer.from_module) else {
                continue;
            };
            let Some(to) = resolve_node(&ids, &refer.to_module) else {
                continue;
            };
            if from == to && refer.from_module != refer.to_module {
                // 两个不同名字落到同一节点：不是跨模块边。
                continue;
            }
            edges.insert((from.to_string(), to.to_string()));
        }

        let mut fan_in: BTreeMap<&str, u32> = BTreeMap::new();
        let mut fan_out: BTreeMap<&str, u32> = BTreeMap::new();
        for (from, to) in &edges {
            *fan_out.entry(from.as_str()).or_default() += 1;
            *fan_in.entry(to.as_str()).or_default() += 1;
        }

        let mut loc: BTreeMap<&str, u32> = BTreeMap::new();
        for func in &facts.funcs {
            if !ids.contains(&func.file) {
                continue;
            }
            let slot = loc.entry(func.file.as_str()).or_insert(0);
            *slot = slot.saturating_add(func.loc());
        }

        let modules = ids
            .iter()
            .map(|id| Module {
                id: id.clone(),
                // 父模块与架构缺陷判定无关。
                parent: id.rsplit_once('/').map(|(p, _)| p.to_string()),
                loc: loc.get(id.as_str()).copied().unwrap_or(0),
                fan_in: fan_in.get(id.as_str()).copied().unwrap_or(0),
                fan_out: fan_out.get(id.as_str()).copied().unwrap_or(0),
            })
            .collect();

        Self {
            modules,
            edges: edges.into_iter().collect(),
            percentile_value: settings.effective("architecture"),
            sensitivity: settings.sensitivity(),
        }
    }

    /// 模块 id → 下标；`modules` 按 id 升序，二分即可。
    fn index_of(&self, id: &str) -> Option<usize> {
        self.modules
            .binary_search_by(|module| module.id.as_str().cmp(id))
            .ok()
    }

    fn adjacency(&self) -> BTreeMap<&str, BTreeSet<&str>> {
        let mut adjacency: BTreeMap<&str, BTreeSet<&str>> = self
            .modules
            .iter()
            .map(|module| (module.id.as_str(), BTreeSet::new()))
            .collect();
        for (from, to) in &self.edges {
            adjacency
                .entry(from.as_str())
                .or_default()
                .insert(to.as_str());
        }
        adjacency
    }

    /// SCC 大小 ≥ 2 的每个强连通分量报一条；大小 1 的自环单独报。
    fn cyclic_findings(&self) -> Vec<Finding> {
        let adjacency = self.adjacency();
        let mut graph: DiGraph<&str, ()> = DiGraph::new();
        let mut indices: BTreeMap<&str, NodeIndex> = BTreeMap::new();
        for module in &self.modules {
            indices.insert(module.id.as_str(), graph.add_node(module.id.as_str()));
        }
        for (from, to) in &self.edges {
            if let (Some(&from_index), Some(&to_index)) =
                (indices.get(from.as_str()), indices.get(to.as_str()))
            {
                graph.add_edge(from_index, to_index, ());
            }
        }

        let mut findings = Vec::new();
        for mut component in tarjan_scc(&graph) {
            component.sort_by_key(|index| graph[*index]);
            if component.len() >= 2 {
                let start = graph[component[0]];
                let members: BTreeSet<&str> = component.iter().map(|index| graph[*index]).collect();
                // SCC 内每个节点都在某个环上，最短环必然存在；兜底只防构造上的万无一失。
                let path = shortest_cycle(start, &members, &adjacency)
                    .unwrap_or_else(|| members.iter().copied().collect());
                findings.push(cycle_finding(path[0], &render_cycle(&path)));
            } else {
                let node = graph[component[0]];
                let self_loop = adjacency
                    .get(node)
                    .is_some_and(|successors| successors.contains(node));
                if self_loop {
                    findings.push(cycle_finding(node, &format!("{node} -> {node}")));
                }
            }
        }
        findings
    }

    /// 每条 `from -> to`：`I(to) > I(from)` 命中（稳定者依赖了更不稳定者，违背 SDP）；
    /// 同一 from 只保留最严重的一条。
    fn unstable_findings(&self) -> Vec<Finding> {
        let mut worst: BTreeMap<usize, usize> = BTreeMap::new();
        for (from, to) in &self.edges {
            let (Some(from_index), Some(to_index)) = (self.index_of(from), self.index_of(to))
            else {
                continue;
            };
            let from_module = &self.modules[from_index];
            let to_module = &self.modules[to_index];
            // SDP：稳定者（I 小）不该依赖不稳定者（I 大），因此命中条件是 I(to) > I(from)。
            if !instability_greater(to_module, from_module) {
                continue;
            }
            // 同一 from 只留一条：to 越不稳定（I 越大），这条依赖越过界。
            let replace = match worst.get(&from_index).copied() {
                Some(current) => instability_greater(to_module, &self.modules[current]),
                None => true,
            };
            if replace {
                worst.insert(from_index, to_index);
            }
        }

        worst
            .into_iter()
            .map(|(from_index, to_index)| {
                let from = &self.modules[from_index];
                let to = &self.modules[to_index];
                Finding {
                    rule_id: UNSTABLE_DEPENDENCY.to_string(),
                    severity: Severity::Medium,
                    confidence: Confidence::Medium,
                    loc: module_location(&from.id),
                    evidence: Evidence {
                        detail: format!(
                            "{} (I={:.2}) -> {} (I={:.2})",
                            from.id,
                            from.instability(),
                            to.id,
                            to.instability()
                        ),
                        threshold: None,
                    },
                }
            })
            .collect()
    }

    /// `total = fan_in + fan_out` 严格高于仓库 P95 的模块。
    fn hub_findings(&self) -> Vec<Finding> {
        let totals: Vec<f64> = self
            .modules
            .iter()
            .map(|module| total_degree(module) as f64)
            .collect();
        let threshold = percentile(&totals, self.percentile_value);

        self.modules
            .iter()
            .filter_map(|module| {
                let total = total_degree(module);
                if (total as f64) <= threshold {
                    return None;
                }
                Some(Finding {
                    rule_id: HUB_LIKE.to_string(),
                    severity: Severity::Medium,
                    confidence: Confidence::Medium,
                    loc: module_location(&module.id),
                    evidence: Evidence {
                        detail: format!(
                            "fan_in={} fan_out={} total={} > threshold {}",
                            module.fan_in,
                            module.fan_out,
                            total,
                            fmt_num(threshold)
                        ),
                        threshold: Some(format!(
                            "p{:.0} of fan_in+fan_out = {}（本仓库，sensitivity={:.2}）",
                            self.percentile_value,
                            fmt_num(threshold),
                            self.sensitivity
                        )),
                    },
                })
            })
            .collect()
    }

    /// 模块 LOC（该模块下所有 `Func::loc()` 之和）严格高于当前档位分位数的模块。
    fn god_findings(&self) -> Vec<Finding> {
        let locs: Vec<f64> = self
            .modules
            .iter()
            .map(|module| module.loc as f64)
            .collect();
        let threshold = percentile(&locs, self.percentile_value);

        self.modules
            .iter()
            .filter_map(|module| {
                if (module.loc as f64) <= threshold {
                    return None;
                }
                Some(Finding {
                    rule_id: GOD_COMPONENT.to_string(),
                    severity: Severity::Medium,
                    confidence: Confidence::Low,
                    loc: module_location(&module.id),
                    evidence: Evidence {
                        detail: format!(
                            "module loc={} > threshold {}",
                            module.loc,
                            fmt_num(threshold)
                        ),
                        threshold: Some(format!(
                            "p{:.0} of module loc = {}（本仓库，sensitivity={:.2}）",
                            self.percentile_value,
                            fmt_num(threshold),
                            self.sensitivity
                        )),
                    },
                })
            })
            .collect()
    }
}

/// 模块级 finding 没有精确行号，位置统一记在模块首行。
fn module_location(module_id: &str) -> Location {
    Location {
        file: module_id.to_string(),
        start: 1,
        end: 1,
    }
}

fn cycle_finding(module_id: &str, detail: &str) -> Finding {
    Finding {
        rule_id: CYCLIC_DEPENDENCY.to_string(),
        severity: Severity::High,
        confidence: Confidence::High,
        loc: module_location(module_id),
        evidence: Evidence {
            detail: detail.to_string(),
            threshold: None,
        },
    }
}

/// 环路径的稳定渲染：最多 `MAX_CYCLE_NODES` 个节点，超出时截断并标注总节点数。
fn render_cycle(path: &[&str]) -> String {
    if path.len() <= MAX_CYCLE_NODES {
        format!("{} -> {}", path.join(" -> "), path[0])
    } else {
        format!(
            "{} -> …（共 {} 个节点）",
            path[..MAX_CYCLE_NODES].join(" -> "),
            path.len()
        )
    }
}

/// 在 SCC 内找一条经过 `start` 的最短环（不含重复的起点）。
///
/// 对 `start` 的每个后继做一次 BFS 回 `start`，取最短者；邻接表是 `BTreeSet`，结果确定。
fn shortest_cycle<'a>(
    start: &'a str,
    members: &BTreeSet<&'a str>,
    adjacency: &BTreeMap<&'a str, BTreeSet<&'a str>>,
) -> Option<Vec<&'a str>> {
    let mut best: Option<Vec<&'a str>> = None;
    for &first in adjacency.get(start)? {
        if first == start || !members.contains(first) {
            continue;
        }

        let mut parent: BTreeMap<&'a str, &'a str> = BTreeMap::new();
        let mut seen: BTreeSet<&'a str> = BTreeSet::from([first]);
        let mut queue: VecDeque<&'a str> = VecDeque::from([first]);
        let mut before_start: Option<&'a str> = None;

        'search: while let Some(current) = queue.pop_front() {
            for &next in adjacency.get(current).into_iter().flatten() {
                if !members.contains(next) {
                    continue;
                }
                if next == start {
                    before_start = Some(current);
                    break 'search;
                }
                if seen.insert(next) {
                    parent.insert(next, current);
                    queue.push_back(next);
                }
            }
        }

        let Some(last) = before_start else {
            continue;
        };
        let mut middle = vec![last];
        let mut cursor = last;
        while let Some(&previous) = parent.get(cursor) {
            middle.push(previous);
            cursor = previous;
        }
        middle.reverse();

        let mut cycle = Vec::with_capacity(middle.len() + 1);
        cycle.push(start);
        cycle.extend(middle);
        if best
            .as_ref()
            .is_none_or(|current| cycle.len() < current.len())
        {
            best = Some(cycle);
        }
    }
    best
}

fn total_degree(module: &Module) -> u64 {
    module.fan_in as u64 + module.fan_out as u64
}

/// 把引用里的模块名落到已知节点：先精确匹配，再按 basename 唯一匹配。
fn resolve_node<'a>(ids: &'a BTreeSet<String>, target: &str) -> Option<&'a str> {
    if let Some(id) = ids.get(target) {
        return Some(id.as_str());
    }
    let mut hits = ids.iter().filter(|id| basename(id) == target);
    match (hits.next(), hits.next()) {
        (Some(hit), None) => Some(hit.as_str()),
        _ => None,
    }
}

fn basename(id: &str) -> &str {
    id.rsplit('/').next().unwrap_or(id)
}

/// `I(left) > I(right)`，用整数交叉相乘比较，避免 `f64` 在等值边界上的噪声。
///
/// `I = Ce/(Ca+Ce)`，分母为 0 时按 0 处理。
fn instability_greater(left: &Module, right: &Module) -> bool {
    let left_total = total_degree(left);
    let right_total = total_degree(right);
    match (left_total, right_total) {
        (0, _) => false,
        (_, 0) => left.fan_out > 0,
        _ => (left.fan_out as u64) * right_total > (right.fan_out as u64) * left_total,
    }
}

/// 分位数阈值的人读渲染：整数不带小数点，非整数保留两位。
fn fmt_num(value: f64) -> String {
    if value.fract().abs() < f64::EPSILON {
        format!("{}", value.trunc() as i64)
    } else {
        format!("{value:.2}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::facts::{Facts, Func, Module, Refer};
    use crate::report::{Confidence, Severity};
    use crate::settings::Settings;

    fn module(id: &str) -> Module {
        Module {
            id: id.to_string(),
            ..Default::default()
        }
    }

    fn refer(from: &str, to: &str) -> Refer {
        Refer {
            alias: None,
            status: String::new(),
            from_module: from.to_string(),
            to_module: to.to_string(),
            name: format!("{from}::{to}"),
            resolved: true,
        }
    }

    fn func(file: &str, start: usize, end: usize) -> Func {
        Func {
            file: file.to_string(),
            start,
            end,
            ..Default::default()
        }
    }

    fn mk_facts(modules: Vec<Module>, refers: Vec<Refer>) -> Facts {
        Facts {
            modules,
            refers,
            ..Default::default()
        }
    }

    fn by_rule<'a>(findings: &'a [Finding], rule_id: &str) -> Vec<&'a Finding> {
        findings
            .iter()
            .filter(|finding| finding.rule_id == rule_id)
            .collect()
    }

    #[test]
    fn empty_facts_produce_no_findings() {
        assert!(detect(&Facts::default(), &Settings::new(0.5, &Facts::default())).is_empty());
    }

    #[test]
    fn mutual_dependency_is_reported_as_a_cycle() {
        // 模块声明顺序故意颠倒，检出顺序必须由图（id 升序）决定。
        let facts = mk_facts(
            vec![module("b"), module("a")],
            vec![refer("a", "b"), refer("b", "a")],
        );

        let findings = detect(&facts, &Settings::new(0.5, &facts));
        let cycles = by_rule(&findings, CYCLIC_DEPENDENCY);

        assert_eq!(cycles.len(), 1);
        assert_eq!(cycles[0].loc.file, "a");
        assert_eq!(cycles[0].evidence.detail, "a -> b -> a");
        assert_eq!(cycles[0].severity, Severity::High);
        assert_eq!(cycles[0].confidence, Confidence::High);
    }

    #[test]
    fn acyclic_chain_has_no_cyclic_finding() {
        let facts = mk_facts(
            vec![module("a"), module("b"), module("c")],
            vec![refer("a", "b"), refer("b", "c")],
        );

        let findings = detect(&facts, &Settings::new(0.5, &facts));
        assert!(by_rule(&findings, CYCLIC_DEPENDENCY).is_empty());
    }

    #[test]
    fn self_loop_on_a_declared_module_is_reported() {
        let facts = mk_facts(vec![module("a"), module("b")], vec![refer("a", "a")]);

        let findings = detect(&facts, &Settings::new(0.5, &facts));
        let cycles = by_rule(&findings, CYCLIC_DEPENDENCY);

        assert_eq!(cycles.len(), 1);
        assert_eq!(cycles[0].loc.file, "a");
        assert_eq!(cycles[0].evidence.detail, "a -> a");
    }

    #[test]
    fn three_node_cycle_renders_the_whole_path() {
        let facts = mk_facts(
            vec![module("a"), module("b"), module("c")],
            vec![refer("a", "b"), refer("b", "c"), refer("c", "a")],
        );

        let findings = detect(&facts, &Settings::new(0.5, &facts));
        let cycles = by_rule(&findings, CYCLIC_DEPENDENCY);

        assert_eq!(cycles.len(), 1);
        assert_eq!(cycles[0].evidence.detail, "a -> b -> c -> a");
    }

    #[test]
    fn long_cycle_is_truncated_to_six_nodes() {
        let ids: Vec<String> = (0..7).map(|i| format!("n{i}")).collect();
        let modules: Vec<Module> = ids.iter().map(|id| module(id)).collect();
        let refers: Vec<Refer> = (0..7).map(|i| refer(&ids[i], &ids[(i + 1) % 7])).collect();

        let facts = mk_facts(modules, refers);
        let findings = detect(&facts, &Settings::new(0.5, &facts));
        let cycles = by_rule(&findings, CYCLIC_DEPENDENCY);

        assert_eq!(cycles.len(), 1);
        assert_eq!(cycles[0].loc.file, "n0");
        assert_eq!(
            cycles[0].evidence.detail,
            "n0 -> n1 -> n2 -> n3 -> n4 -> n5 -> …（共 7 个节点）"
        );
    }

    #[test]
    fn stable_module_depending_on_unstable_module_is_flagged() {
        // a: Ca=2(c,d), Ce=1 -> I=0.33；b: Ca=1(a), Ce=3(e,f,g) -> I=0.75。
        let facts = mk_facts(
            vec![
                module("a"),
                module("b"),
                module("c"),
                module("d"),
                module("e"),
                module("f"),
                module("g"),
            ],
            vec![
                refer("c", "a"),
                refer("d", "a"),
                refer("a", "b"),
                refer("b", "e"),
                refer("b", "f"),
                refer("b", "g"),
            ],
        );

        let findings = detect(&facts, &Settings::new(0.5, &facts));
        let unstable = by_rule(&findings, UNSTABLE_DEPENDENCY);

        assert_eq!(unstable.len(), 1);
        assert_eq!(unstable[0].loc.file, "a");
        assert!(
            unstable[0].evidence.detail.contains("I=0.33"),
            "detail 应带 from 侧 I 值: {}",
            unstable[0].evidence.detail
        );
        assert!(
            unstable[0].evidence.detail.contains("I=0.75"),
            "detail 应带 to 侧 I 值: {}",
            unstable[0].evidence.detail
        );
        assert_eq!(unstable[0].severity, Severity::Medium);
        assert_eq!(unstable[0].confidence, Confidence::Medium);
    }

    #[test]
    fn dependency_on_a_more_stable_module_is_not_flagged() {
        // a: Ca=0, Ce=2 -> I=1.00（最不稳）；b: Ca=2, Ce=0 -> I=0.00（最稳）；c: Ca=1, Ce=1 -> 0.50。
        // 三条边都指向更稳定的模块，符合 SDP，不应报警。
        let facts = mk_facts(
            vec![module("a"), module("b"), module("c")],
            vec![refer("a", "b"), refer("a", "c"), refer("c", "b")],
        );

        let findings = detect(&facts, &Settings::new(0.5, &facts));
        assert!(
            by_rule(&findings, UNSTABLE_DEPENDENCY).is_empty(),
            "依赖更稳定的模块不构成 unstable dependency"
        );
    }

    #[test]
    fn only_the_worst_edge_per_module_is_reported() {
        // a: I=0.50；b: Ca=1, Ce=3 -> 0.75；c: Ca=1, Ce=2 -> 0.67。两者都越过界，只报更严重的 b。
        let facts = mk_facts(
            vec![
                module("a"),
                module("b"),
                module("c"),
                module("x"),
                module("y"),
                module("p"),
                module("q"),
                module("r"),
                module("s"),
                module("t"),
            ],
            vec![
                refer("x", "a"),
                refer("y", "a"),
                refer("a", "b"),
                refer("a", "c"),
                refer("b", "p"),
                refer("b", "q"),
                refer("b", "r"),
                refer("c", "s"),
                refer("c", "t"),
            ],
        );

        let findings = detect(&facts, &Settings::new(0.5, &facts));
        let unstable = by_rule(&findings, UNSTABLE_DEPENDENCY);

        assert_eq!(unstable.len(), 1, "同一 from 只应报一条");
        assert_eq!(unstable[0].loc.file, "a");
        assert!(
            unstable[0].evidence.detail.contains("-> b"),
            "应报最严重的那条（目标是 b）: {}",
            unstable[0].evidence.detail
        );
    }

    #[test]
    fn hub_above_p95_is_reported_with_counts_and_threshold() {
        let mut modules = vec![module("hub")];
        let mut refers = Vec::new();
        for i in 0..19 {
            let leaf = format!("leaf{i:02}");
            modules.push(module(&leaf));
            refers.push(refer(&leaf, "hub"));
        }

        let facts = mk_facts(modules, refers);
        let findings = detect(&facts, &Settings::new(0.5, &facts));
        let hubs = by_rule(&findings, HUB_LIKE);

        assert_eq!(hubs.len(), 1, "只有 hub 高于 P95，叶子不应刷屏");
        assert_eq!(hubs[0].loc.file, "hub");
        assert!(hubs[0].evidence.detail.contains("fan_in=19"));
        assert!(hubs[0].evidence.detail.contains("fan_out=0"));
        assert_eq!(
            hubs[0].evidence.threshold.as_deref(),
            Some("p90 of fan_in+fan_out = 1（本仓库，sensitivity=0.50）")
        );
        assert_eq!(hubs[0].severity, Severity::Medium);
        assert_eq!(hubs[0].confidence, Confidence::Medium);
    }

    #[test]
    fn god_component_above_p95_loc_is_reported() {
        // 19 个模块各 10 行，1 个模块 100 行：P95 落在 10。
        let mut modules = Vec::new();
        let mut funcs = Vec::new();
        for i in 0..19 {
            let id = format!("m{i:02}");
            modules.push(module(&id));
            funcs.push(func(&id, 1, 10));
        }
        modules.push(module("fat"));
        funcs.push(func("fat", 1, 100));

        let facts = Facts {
            modules,
            funcs,
            ..Default::default()
        };
        let findings = detect(&facts, &Settings::new(0.5, &facts));
        let gods = by_rule(&findings, GOD_COMPONENT);

        assert_eq!(gods.len(), 1);
        assert_eq!(gods[0].loc.file, "fat");
        assert!(gods[0].evidence.detail.contains("loc=100"));
        assert_eq!(
            gods[0].evidence.threshold.as_deref(),
            Some("p90 of module loc = 10（本仓库，sensitivity=0.50）")
        );
        assert_eq!(gods[0].severity, Severity::Medium);
        assert_eq!(gods[0].confidence, Confidence::Low);
    }

    #[test]
    fn nodes_are_derived_from_funcs_and_refers_without_modules() {
        let facts = Facts {
            funcs: vec![func("a", 1, 5), func("b", 1, 5)],
            refers: vec![refer("a", "b"), refer("b", "a")],
            ..Default::default()
        };

        let findings = detect(&facts, &Settings::new(0.5, &facts));
        let cycles = by_rule(&findings, CYCLIC_DEPENDENCY);

        assert_eq!(cycles.len(), 1);
        assert_eq!(cycles[0].loc.file, "a");
        assert_eq!(cycles[0].evidence.detail, "a -> b -> a");
    }

    #[test]
    fn edges_to_unknown_modules_are_ignored() {
        let facts = mk_facts(vec![module("a"), module("b")], vec![refer("a", "ghost")]);

        assert!(detect(&facts, &Settings::new(0.5, &facts)).is_empty());
    }

    #[test]
    fn single_declared_self_loop_is_detected() {
        let facts = mk_facts(vec![module("a")], vec![refer("a", "a")]);
        assert_eq!(detect(&facts, &Settings::new(0.5, &facts)).len(), 1);
    }

    #[test]
    fn short_use_targets_resolve_to_file_path_modules() {
        // 真实仓库里 `use crate::beta` 抽出 to_module=beta，模块 id 是文件路径。
        let facts = Facts {
            funcs: vec![func("src/alpha", 1, 10), func("src/beta", 1, 10)],
            refers: vec![refer("src/alpha", "beta"), refer("src/beta", "alpha")],
            ..Default::default()
        };

        let findings = detect(&facts, &Settings::new(0.5, &facts));
        let cycles = by_rule(&findings, CYCLIC_DEPENDENCY);
        assert_eq!(cycles.len(), 1, "basename 唯一匹配应能把 a↔b 连成环");
        assert_eq!(cycles[0].loc.file, "src/alpha");
    }

    #[test]
    fn findings_are_sorted_by_location_then_rule() {
        // 环落在 m/n；不稳定边是 b -> a（I(a)=0.67 > I(b)=0.33），落在 b。
        let facts = mk_facts(
            vec![
                module("a"),
                module("b"),
                module("m"),
                module("n"),
                module("x"),
                module("y"),
            ],
            vec![
                refer("m", "n"),
                refer("n", "m"),
                refer("x", "b"),
                refer("y", "b"),
                refer("b", "a"),
                refer("a", "m"),
                refer("a", "n"),
            ],
        );

        let findings = detect(&facts, &Settings::new(0.5, &facts));
        let keys: Vec<_> = findings.iter().map(|finding| finding.sort_key()).collect();
        let mut sorted = keys.clone();
        sorted.sort();

        assert_eq!(keys, sorted);
        assert!(findings
            .iter()
            .any(|finding| finding.loc.file == "m" && finding.rule_id == CYCLIC_DEPENDENCY));
        assert!(findings
            .iter()
            .any(|finding| finding.loc.file == "b" && finding.rule_id == UNSTABLE_DEPENDENCY));
    }
}
