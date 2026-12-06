//! Rust 的导入边与定义索引。
//!
//! 路径处理刻意保守：只认 `use` 的第一段作为目标模块，其余段当名字。
//! Rust 2018 的 `crate::`/`super::`/`self::` 前缀被剥掉；re-export（`pub use`）按普通导入处理。

use code_analy_core::symbols::{Def, ImportEdge};
use tree_sitter::{Node, Tree};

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
        if let Some(edge) = parse_use(module_id, raw) {
            edges.push(edge);
        }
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

fn parse_use(module_id: &str, raw: &str) -> Option<ImportEdge> {
    let trimmed = raw
        .trim()
        .trim_start_matches("use ")
        .trim_end_matches(';')
        .trim();
    let trimmed = trimmed
        .trim_start_matches("crate::")
        .trim_start_matches("self::")
        .trim_start_matches("super::");
    let parts: Vec<&str> = trimmed.split("::").filter(|p| !p.is_empty()).collect();
    let first = *parts.first()?;
    // `use foo;` 引入的是模块本身，名字退化为模块名。
    let last = *parts.last()?;
    Some(ImportEdge {
        from_module: module_id.to_string(),
        to_module: first.to_string(),
        name: last.to_string(),
    })
}

fn for_each_node<'t>(root: Node<'t>, f: &mut dyn FnMut(Node<'t>)) {
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        f(node);
        for i in (0..node.child_count()).rev() {
            if let Some(child) = node.child(i) {
                stack.push(child);
            }
        }
    }
}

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
    fn imports_keep_first_segment_as_target_module() {
        let tree = parse();
        let edges = imports("src/circle", SAMPLE, &tree);
        let geometry = edges
            .iter()
            .find(|e| e.to_module == "geometry")
            .expect("geometry import");
        assert_eq!(geometry.name, "Point2");
        assert_eq!(geometry.from_module, "src/circle");

        let collections = edges
            .iter()
            .find(|e| e.to_module == "std")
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
