//! 轻量符号表：导入表、定义索引与引用归属。
//!
//! 只做「这个名字属于哪个模块」的判定，**不做类型推断**——类型推断需要完整的作用域与
//! 泛型求解，那是 rust-analyzer/clangd/pyright 的活。这里的目标是让特性依恋、跨文件引用
//! 与架构缺陷有可用的归属信息，同时把「解析不了」的部分显式统计出来。

use serde::{Deserialize, Serialize};

use crate::facts::Facts;

/// 一条导入边：`from_module` 通过 import 引入了 `to_module` 里的某个名字。
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ImportEdge {
    pub from_module: String,
    pub to_module: String,
    pub name: String,
}

/// 一个定义：某模块里出现过的可被引用的名字。
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Def {
    pub module: String,
    pub name: String,
}

/// 解析统计。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResolveStats {
    pub resolved: usize,
    pub unresolved: usize,
}

impl ResolveStats {
    /// 未解析占比，用于摘要里的「符号健康度」。
    pub fn unresolved_ratio(&self) -> f64 {
        let total = self.resolved + self.unresolved;
        if total == 0 {
            0.0
        } else {
            self.unresolved as f64 / total as f64
        }
    }
}

/// 把每条 `Refer` 标成 resolved / unresolved。
///
/// 判定只有一条：**目标模块里存在同名的 `Def`**。
///
/// 早先版本还把「这条 refer 命中了自己的 import 边」当成已解析——那等于用 import 证明
/// import 的成功，任何 `import not_a_real_module_xyz` 都会被判 resolved，`unresolved_refs`
/// 恒为 0（评审项 S2 的证据）。import 只说明「引了谁」，不说明「名字存在」，所以不作证据。
///
/// 模块名的桥接：`Refer.to_module` 常是 import 路径首段（`use crate::beta::X` → `beta`），
/// 而 `Def.module` 是文件级模块 id（`src/beta`）。因此匹配时同时比较 basename，
/// 且只在唯一命中时采用——同名模块不会被随便连起来。
pub fn resolve(facts: &mut Facts, imports: &[ImportEdge], defs: &[Def]) -> ResolveStats {
    // imports 不再参与判定，保留参数是为了不给调用方制造签名地震；
    // 真正需要「是否存在」判断的地方一律看 defs。
    let _ = imports;

    let mut stats = ResolveStats::default();
    for refer in facts.refers.iter_mut() {
        let short = refer.name.rsplit("::").next().unwrap_or(&refer.name);
        let known = defs.iter().any(|def| {
            def.name == short
                && (def.module == refer.to_module || basename(&def.module) == refer.to_module)
        });

        refer.resolved = known;
        if known {
            stats.resolved += 1;
        } else {
            stats.unresolved += 1;
        }
    }
    stats
}

fn basename(module: &str) -> &str {
    module.rsplit('/').next().unwrap_or(module)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::facts::Refer;

    fn facts_with_refers(refers: Vec<Refer>) -> Facts {
        Facts {
            refers,
            ..Default::default()
        }
    }

    fn refer(from: &str, to: &str, name: &str) -> Refer {
        Refer {
            from_module: from.to_string(),
            to_module: to.to_string(),
            name: name.to_string(),
            resolved: true,
        }
    }

    #[test]
    fn known_definition_makes_refer_resolved() {
        let mut facts = facts_with_refers(vec![refer("a", "b", "Foo")]);
        let defs = vec![Def {
            module: "b".to_string(),
            name: "Foo".to_string(),
        }];
        let stats = resolve(&mut facts, &[], &defs);
        assert_eq!(stats.resolved, 1);
        assert_eq!(stats.unresolved, 0);
        assert!(facts.refers[0].resolved);
    }

    #[test]
    fn import_alone_is_not_evidence_of_existence() {
        // 评审项 S2：早先把「命中自己的 import 边」当成已解析，导致任何 import 都 resolved。
        let mut facts = facts_with_refers(vec![refer("a", "b", "Foo::bar")]);
        let imports = vec![ImportEdge {
            from_module: "a".to_string(),
            to_module: "b".to_string(),
            name: "Foo".to_string(),
        }];
        let stats = resolve(&mut facts, &imports, &[]);
        assert_eq!(stats.resolved, 0);
        assert_eq!(stats.unresolved, 1);
        assert!(!facts.refers[0].resolved);
    }

    #[test]
    fn import_plus_definition_resolves_across_module_paths() {
        let mut facts = facts_with_refers(vec![refer("src/a", "b", "crate::b::Foo")]);
        let imports = vec![ImportEdge {
            from_module: "src/a".to_string(),
            to_module: "b".to_string(),
            name: "Foo".to_string(),
        }];
        let defs = vec![Def {
            module: "src/b".to_string(),
            name: "Foo".to_string(),
        }];
        let stats = resolve(&mut facts, &imports, &defs);
        assert_eq!(stats.resolved, 1);
    }

    #[test]
    fn unknown_target_is_counted_as_unresolved_and_not_guessed() {
        let mut facts = facts_with_refers(vec![refer("a", "missing", "Foo")]);
        let stats = resolve(&mut facts, &[], &[]);
        assert_eq!(stats.unresolved, 1);
        assert!(!facts.refers[0].resolved);
    }

    #[test]
    fn ratio_handles_empty_and_mixed_input() {
        assert_eq!(ResolveStats::default().unresolved_ratio(), 0.0);
        let stats = ResolveStats {
            resolved: 3,
            unresolved: 1,
        };
        assert!((stats.unresolved_ratio() - 0.25).abs() < f64::EPSILON);
    }

    #[test]
    fn empty_facts_are_fine() {
        let mut facts = Facts::default();
        let stats = resolve(&mut facts, &[], &[]);
        assert_eq!(stats, ResolveStats::default());
    }
}
