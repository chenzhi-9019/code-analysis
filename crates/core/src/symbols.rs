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
    #[serde(default)]
    pub alias: Option<String>,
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

use crate::facts::{Func, Lang, Refer};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

#[derive(Default)]
pub struct Includes {
    pub quote: Vec<String>,
    pub common: Vec<String>,
    pub system: Vec<String>,
}
#[derive(Default)]
pub struct SearchPaths {
    pub includes: BTreeMap<String, Includes>,
    pub rust_packages: BTreeMap<String, BTreeSet<String>>,
    pub rust_dependencies: BTreeMap<String, BTreeSet<String>>,
}

pub fn resolve(facts: &mut Facts, imports: &[ImportEdge], defs: &[Def]) -> ResolveStats {
    resolve_with(facts, imports, defs, &SearchPaths::default())
}
/// 文件路径始终相对扫描根。这里仅匹配已解析清单，不从 include 路径读取其他源文件。
pub fn join(base: &str, target: &str) -> String {
    let mut parts = vec![];
    for part in base.split('/').chain(target.split('/')) {
        match part {
            "" | "." => (),
            ".." => {
                if parts.pop().is_none() {
                    return "../".to_owned() + target;
                }
            }
            s => parts.push(s),
        }
    }
    parts.join("/")
}
pub(crate) fn family(file: &str) -> Option<Lang> {
    match crate::scan::lang_for_path(Path::new(file)) {
        Some(Lang::C) => Some(Lang::Cpp),
        Some(Lang::Js) => Some(Lang::Ts),
        l => l,
    }
}
fn dir(p: &str) -> &str {
    p.rsplit_once('/').map_or("", |v| v.0)
}
fn leaf(p: &str) -> &str {
    p.rsplit('/').next().unwrap_or(p)
}
fn stem(p: &str) -> &str {
    p.rsplit_once('.')
        .filter(|(_, suffix)| !suffix.contains('/'))
        .map_or(p, |v| v.0)
}

#[derive(Default)]
struct Index<'a> {
    paths: BTreeSet<&'a str>,
    keys: BTreeMap<(Option<Lang>, String), BTreeSet<&'a str>>,
    definitions: BTreeSet<(&'a str, &'a str)>,
}
impl<'a> Index<'a> {
    fn insert(&mut self, path: &'a str) {
        if !self.paths.insert(path) {
            return;
        }
        let lang = family(path);
        let mut keys = vec![stem(path)];
        match lang {
            Some(Lang::Go) => keys.push(dir(path)),
            Some(Lang::Rust) if leaf(path) == "mod.rs" => keys.push(dir(path)),
            Some(Lang::Python) if leaf(path) == "__init__.py" => keys.push(dir(path)),
            Some(Lang::Ts) if leaf(stem(path)) == "index" => keys.push(dir(path)),
            _ => (),
        }
        for key in keys {
            for pos in std::iter::once(0).chain(key.match_indices('/').map(|(pos, _)| pos + 1)) {
                self.keys
                    .entry((lang, key[pos..].into()))
                    .or_default()
                    .insert(path);
            }
        }
    }
    fn target(&self, r: &Refer, search: &SearchPaths) -> Result<&'a str, &'static str> {
        let lang = family(&r.from_module);
        let t = r.to_module.as_str();
        let from = dir(&r.from_module);
        let mut target = t.to_owned();
        let name = r.name.rsplit("::").next().unwrap_or(&r.name);
        if lang == Some(Lang::Cpp) {
            if !r.name.starts_with(['<', '"']) {
                return Err("unsupported");
            }
            if t.starts_with('/') || t.as_bytes().get(1) == Some(&b':') {
                return Err("out_of_scope");
            }
            if !r.name.starts_with('<') {
                if let Some(id) = self.paths.get(join(from, t).as_str()) {
                    return Ok(*id);
                }
            }
            if let Some(dirs) = search.includes.get(&r.from_module) {
                let quote = dirs.quote.iter().filter(|_| !r.name.starts_with('<'));
                for root in quote.chain(&dirs.common).chain(&dirs.system) {
                    if let Some(id) = self.paths.get(join(root, t).as_str()) {
                        return Ok(*id);
                    }
                }
            }
            return Err(if r.name.starts_with('<') {
                "external"
            } else if join(from, t).starts_with("../") {
                "out_of_scope"
            } else {
                "not_found"
            });
        }
        match lang {
            Some(Lang::Python) => {
                let depth = t.chars().take_while(|c| *c == '.').count();
                target = t[depth..].replace('.', "/");
                if depth > 0 {
                    if target.is_empty() {
                        target = name.to_string();
                    }
                    target = join(from, &("../".repeat(depth - 1) + &target));
                }
            }
            Some(Lang::Go) => {
                // Go 导入路径通常在工作区相对路径前带有模块名。
                if !self.keys.contains_key(&(lang, t.into())) {
                    for (pos, _) in t.match_indices('/') {
                        let suffix = &t[pos + 1..];
                        if self.keys.contains_key(&(lang, suffix.into())) {
                            target = suffix.into();
                            break;
                        }
                    }
                }
            }
            Some(Lang::Java) => target = format!("{}/{}", t.replace('.', "/"), name),
            Some(Lang::Ts) => {
                if !t.starts_with('.') {
                    return Err("external");
                }
                target = join(from, t);
                if let Some(id) = self.paths.get(target.as_str()) {
                    return Ok(*id);
                }
                if family(&target).is_some() {
                    target = stem(&target).to_string();
                }
            }
            Some(Lang::Rust) => {
                let (head, rest) = t.split_once('/').unwrap_or((t, ""));
                if matches!(head, "std" | "alloc" | "core") {
                    return Err("external");
                }
                if head == "super" && rest.is_empty() && name == "*" {
                    return Err("wildcard");
                }
                if head == "self" && rest.is_empty() {
                    return Err("local");
                }
                if let Some(roots) = search.rust_packages.get(head) {
                    if roots.len() != 1 {
                        return Err("ambiguous");
                    }
                    let root = roots.first().unwrap();
                    target = join(root, if rest.is_empty() { "lib" } else { rest });
                } else if matches!(head, "crate" | "super" | "self") {
                    let base = if head == "crate" {
                        let mut root = from;
                        while !root.is_empty() && leaf(root) != "src" {
                            root = dir(root)
                        }
                        if root.is_empty() {
                            from
                        } else {
                            root
                        }
                    } else {
                        from
                    };
                    target = join(base, if rest.is_empty() { "mod" } else { rest });
                    if rest.is_empty() && !self.keys.contains_key(&(lang, target.clone())) {
                        target = join(base, "lib");
                    }
                } else {
                    let mut scope = from;
                    loop {
                        if let Some(deps) = search.rust_dependencies.get(scope) {
                            if deps.contains(head) {
                                return Err("external");
                            }
                            break;
                        }
                        if scope.is_empty() {
                            break;
                        }
                        scope = dir(scope);
                    }
                }
            }
            _ => (),
        }
        if target.starts_with("../") {
            return Err("out_of_scope");
        }
        let options = self.keys.get(&(lang, target.clone())).ok_or("not_found")?;
        let id = if options.len() == 1 {
            *options.first().unwrap()
        } else {
            let mut paths = options
                .iter()
                .copied()
                .filter(|p| stem(p) == target || stem(p) == join(from, &target));
            match (paths.next(), paths.next()) {
                (Some(one), None) => one,
                _ => return Err("ambiguous"),
            }
        };
        if (lang.is_none() || lang == Some(Lang::Rust))
            && !matches!(name, "*" | "self")
            && !self.definitions.contains(&(id, name))
        {
            return Err("unknown_symbol");
        }
        Ok(id)
    }
}

pub fn resolve_with(
    facts: &mut Facts,
    _imports: &[ImportEdge],
    defs: &[Def],
    search: &SearchPaths,
) -> ResolveStats {
    let mut index = Index::default();
    for m in &facts.modules {
        index.insert(&m.id)
    }
    for d in defs {
        index.insert(&d.module);
        index.definitions.insert((&d.module, &d.name));
    }
    let mut stats = ResolveStats::default();
    for r in &mut facts.refers {
        if r.resolved && index.paths.contains(r.to_module.as_str()) {
            r.status = "resolved".into();
            stats.resolved += 1;
            continue;
        }
        match index.target(r, search) {
            Ok(id) => {
                r.to_module = id.into();
                r.resolved = true;
                r.status = "resolved".into();
                stats.resolved += 1;
            }
            Err(reason) => {
                r.resolved = false;
                r.status = reason.into();
                stats.unresolved += 1;
            }
        }
    }
    link_calls(facts);
    stats
}
/// 只给唯一候选连边。相同名字的重载无法消歧时保留调用点。
fn link_calls(facts: &mut Facts) {
    let mut defs: BTreeMap<_, Vec<&Func>> = BTreeMap::new();
    for f in &facts.funcs {
        defs.entry((family(&f.file), f.name.as_str()))
            .or_default()
            .push(f);
    }
    let mut callers = BTreeMap::new();
    for f in &facts.funcs {
        callers
            .entry(format!("{}:{}", f.file, f.start))
            .and_modify(|s| *s = None)
            .or_insert(Some(&f.qualified));
    }
    let mut bindings = BTreeMap::new();
    let mut deps = BTreeSet::new();
    for r in facts.refers.iter().filter(|r| r.resolved) {
        deps.insert((r.from_module.as_str(), r.to_module.as_str()));
        if let Some(alias) = &r.alias {
            bindings
                .entry((r.from_module.as_str(), alias.as_str()))
                .and_modify(|b| *b = None)
                .or_insert(Some((r.name.as_str(), r.to_module.as_str())));
        }
    }
    for c in &mut facts.calls {
        if let Some(Some(name)) = callers.get(&c.caller) {
            c.caller.push(':');
            c.caller.push_str(name);
        }
        if c.line == 0 {
            continue;
        }
        let binding = if c.receiver.is_empty() {
            bindings.get(&(c.file.as_str(), c.name.as_str()))
        } else {
            None
        };
        if matches!(binding, Some(None)) {
            continue;
        }
        let explicit = binding.copied().flatten();
        let name = explicit.map_or(c.name.as_str(), |v| v.0);
        let Some(all) = defs.get(&(family(&c.file), name)) else {
            continue;
        };
        let mut best = 0;
        let mut winner = None;
        for f in all {
            if explicit.is_some_and(|(_, module)| f.file != module) {
                continue;
            }
            let arity = f.params as usize;
            let shape = c
                .argc
                .is_some_and(|n| n == arity || (!c.receiver.is_empty() && n + 1 == arity));
            let rank = if f.file == c.file {
                6
            } else if deps.contains(&(c.file.as_str(), f.file.as_str())) {
                4
            } else {
                2
            };
            let score = rank + usize::from(shape);
            if score > best {
                best = score;
                winner = Some(*f)
            } else if score == best {
                winner = None
            }
        }
        c.target = winner.map(|f| format!("{}:{}:{}", f.file, f.start, f.qualified));
    }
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
            alias: None,
            status: String::new(),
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
            alias: None,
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
            alias: None,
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
