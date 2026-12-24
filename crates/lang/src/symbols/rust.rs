//! Rust use 路径、嵌套分组和重命名。
use code_analy_core::symbols::{Def, ImportEdge};
use tree_sitter::Tree;

/// 抽出本文件的导入边。
pub fn imports(module_id: &str, src: &str, tree: &Tree) -> Vec<ImportEdge> {
    let mut edges = Vec::new();
    for_each_node(tree.root_node(), &mut |node| {
        if node.kind() != "use_declaration" {
            return;
        }
        let Some(argument) = node.child_by_field_name("argument") else {
            return;
        };
        let raw = argument.utf8_text(src.as_bytes()).unwrap_or("");
        expand(module_id, raw, "", &mut edges);
    });
    edges.sort();
    edges.dedup();
    edges
}

/// 抽出本文件定义的名字（函数、类型、模块）。
pub fn defs(module_id: &str, src: &str, tree: &Tree) -> Vec<Def> {
    let mut defs = Vec::new();
    for_each_node(tree.root_node(), &mut |node| {
        let is_def = matches!(
            node.kind(),
            "function_item"
                | "function_signature_item"
                | "struct_item"
                | "enum_item"
                | "union_item"
                | "trait_item"
                | "type_item"
                | "const_item"
                | "static_item"
                | "mod_item",
        );
        if !is_def {
            return;
        }
        if let Some(name) = node.child_by_field_name("name") {
            let text = name.utf8_text(src.as_bytes()).unwrap_or("");
            if !text.is_empty() {
                defs.push(Def {
                    module: module_id.to_string(),
                    name: text.to_string(),
                });
            }
        }
    });
    defs.sort();
    defs.dedup();
    defs
}

fn expand(module: &str, raw: &str, prefix: &str, edges: &mut Vec<ImportEdge>) {
    let raw = raw.trim();
    if let Some((parent, items)) = raw.split_once('{') {
        let Some(items) = items.strip_suffix('}') else {
            return;
        };
        let prefix = format!("{prefix}{}", parent.trim());
        let (mut depth, mut start) = (0, 0);
        for (i, c) in items.char_indices() {
            match c {
                '{' => depth += 1,
                '}' => depth -= 1,
                ',' if depth == 0 => {
                    expand(module, &items[start..i], &prefix, edges);
                    start = i + 1;
                }
                _ => (),
            }
        }
        expand(module, &items[start..], &prefix, edges);
        return;
    }
    if raw.is_empty() {
        return;
    }
    let (symbol, alias) = raw
        .split_once(" as ")
        .map_or((raw, None), |(sym, a)| (sym, Some(a.trim().to_owned())));
    let path = format!("{prefix}{symbol}").replace(' ', "");
    let (target, name) = path.rsplit_once("::").unwrap_or((&path, "*"));
    edges.push(ImportEdge {
        from_module: module.into(),
        to_module: target.replace("::", "/"),
        name: name.into(),
        alias,
    });
}

use crate::extractor::walk as for_each_node;

#[cfg(test)]
mod tests {
    use super::*;
    use tree_sitter::Parser;

    const SAMPLE: &str = r#"
use crate::geometry::Point2;
use std::collections::HashMap;

pub struct Circle {
    center: Point2,
}

pub fn area(c: &Circle) -> f64 {
    let _ = HashMap::new();
    3.14 * c.center.0
}

mod inner {
    pub fn helper() {}
}
"#;

    fn parse() -> tree_sitter::Tree {
        let mut parser = Parser::new();
        parser
            .set_language(&tree_sitter_rust::LANGUAGE.into())
            .expect("grammar");
        parser.parse(SAMPLE, None).expect("parse")
    }

    #[test]
    fn imports_keep_nested_paths() {
        let tree = parse();
        let edges = imports("src/circle", SAMPLE, &tree);
        let geometry = edges
            .iter()
            .find(|e| e.to_module == "crate/geometry")
            .expect("geometry import");
        assert_eq!(geometry.name, "Point2");
        assert_eq!(geometry.from_module, "src/circle");

        let collections = edges
            .iter()
            .find(|e| e.to_module == "std/collections")
            .expect("std import");
        assert_eq!(collections.name, "HashMap");
    }

    #[test]
    fn defs_include_functions_types_and_modules() {
        let tree = parse();
        let names: Vec<String> = defs("src/circle", SAMPLE, &tree)
            .into_iter()
            .map(|d| d.name)
            .collect();
        assert!(names.contains(&"Circle".to_string()));
        assert!(names.contains(&"area".to_string()));
        assert!(names.contains(&"inner".to_string()));
        assert!(names.contains(&"helper".to_string()));
    }

    #[test]
    fn resolve_marks_cross_file_import_as_resolved() {
        use code_analy_core::facts::{Facts, Refer};
        use code_analy_core::symbols::resolve;

        let tree = parse();
        let mut facts = Facts {
            refers: vec![Refer {
                alias: None,
                status: String::new(),
                from_module: "src/circle".to_string(),
                to_module: "geometry".to_string(),
                name: "Point2".to_string(),
                resolved: false,
            }],
            ..Default::default()
        };
        // 评审项 S2 之后：import 不再算证据，必须存在同名 Def 才 resolved。
        let stats = resolve(&mut facts, &imports("src/circle", SAMPLE, &tree), &[]);
        assert_eq!(stats.resolved, 0);
        assert_eq!(stats.unresolved, 1);
        assert!(!facts.refers[0].resolved);

        // 给目标模块一个同名定义后即可解析。
        let defs = vec![Def {
            module: "geometry".to_string(),
            name: "Point2".to_string(),
        }];
        let stats = resolve(&mut facts, &[], &defs);
        assert_eq!(stats.resolved, 1);
        assert!(facts.refers[0].resolved);
    }
}
