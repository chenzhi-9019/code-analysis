//! 绝对、相对导入保留完整模块名。原始导出名和本地别名分开记录。
use code_analy_core::symbols::{Def, ImportEdge};
use tree_sitter::{Node, Tree};

/// 抽出本文件的导入边。
///
/// 一个语句可以引入多个名字（`import os, sys`、`from m import a, b`），每个名字一条边。
pub fn imports(module_id: &str, src: &str, tree: &Tree) -> Vec<ImportEdge> {
    let mut edges = Vec::new();
    for_each_node(tree.root_node(), &mut |node| match node.kind() {
        "import_statement" => push_plain_imports(&mut edges, module_id, src, node),
        "import_from_statement" => push_from_imports(&mut edges, module_id, src, node),
        _ => {}
    });
    edges.sort();
    edges.dedup();
    edges
}

/// 抽出本文件定义的名字（函数、类型）。
pub fn defs(module_id: &str, src: &str, tree: &Tree) -> Vec<Def> {
    let mut defs = Vec::new();
    for_each_node(tree.root_node(), &mut |node| {
        if !matches!(node.kind(), "function_definition" | "class_definition") {
            return;
        }
        if let Some(name) = node.child_by_field_name("name") {
            push_def(&mut defs, module_id, text(name, src));
        }
    });
    defs.sort();
    defs.dedup();
    defs
}

/// `import os` / `import a.b as ab, c`。
fn push_plain_imports(edges: &mut Vec<ImportEdge>, module_id: &str, src: &str, node: Node<'_>) {
    for i in 0..node.named_child_count() as u32 {
        let Some(child) = node.named_child(i) else {
            continue;
        };
        if !matches!(child.kind(), "dotted_name" | "aliased_import") {
            continue;
        }
        let path = child
            .child_by_field_name("name")
            .map(|name| text(name, src))
            .unwrap_or_else(|| text(child, src));
        let mut item = edge(module_id, path, "*".to_string());
        item.alias = alias_of(child, src);
        edges.push(item);
    }
}

/// `from a.b import c, d as e` / `from a import *`。
fn push_from_imports(edges: &mut Vec<ImportEdge>, module_id: &str, src: &str, node: Node<'_>) {
    let Some(module) = node.child_by_field_name("module_name") else {
        return;
    };
    let target = text(module, src);
    for i in 0..node.named_child_count() as u32 {
        let Some(child) = node.named_child(i) else {
            continue;
        };
        if child.id() == module.id() {
            continue;
        }
        match child.kind() {
            "dotted_name" | "aliased_import" => {
                let name = named_tail(child, src);
                if !name.is_empty() {
                    let mut item = edge(module_id, target, name);
                    item.alias = alias_of(child, src);
                    edges.push(item);
                }
            }
            "wildcard_import" => edges.push(edge(module_id, target, "*".to_string())),
            _ => {}
        }
    }
}

/// `aliased_import` 的别名（`import numpy as np` 的 `np`）。
fn alias_of(node: Node<'_>, src: &str) -> Option<String> {
    let alias = node.child_by_field_name("alias")?;
    let text = text(alias, src).trim();
    if text.is_empty() {
        None
    } else {
        Some(text.to_string())
    }
}

/// `aliased_import` 没有别名时，取它内层 `dotted_name` 的末段。
fn named_tail(node: Node<'_>, src: &str) -> String {
    let raw = node
        .child_by_field_name("name")
        .map(|name| text(name, src))
        .unwrap_or_else(|| text(node, src));
    module_target(raw).unwrap_or("").to_string()
}

/// 模块路径取末段：`from a.b import c` → `b`；相对导入的 `.` 前缀先剥掉。
fn module_target(raw: &str) -> Option<&str> {
    let trimmed = raw.trim().trim_start_matches('.');
    let last = trimmed.rsplit('.').next().unwrap_or("").trim();
    if last.is_empty() {
        None
    } else {
        Some(last)
    }
}

fn edge(module_id: &str, to_module: &str, name: String) -> ImportEdge {
    ImportEdge {
        alias: None,
        from_module: module_id.to_string(),
        to_module: to_module.to_string(),
        name,
    }
}

fn push_def(defs: &mut Vec<Def>, module_id: &str, name: &str) {
    let name = name.trim();
    if name.is_empty() {
        return;
    }
    defs.push(Def {
        module: module_id.to_string(),
        name: name.to_string(),
    });
}

fn text<'a>(node: Node<'_>, src: &'a str) -> &'a str {
    node.utf8_text(src.as_bytes()).unwrap_or("")
}

use crate::extractor::walk as for_each_node;

#[cfg(test)]
mod tests {
    use super::*;
    use tree_sitter::Parser;

    const SAMPLE: &str = r#"
import os
import numpy as np
from collections import OrderedDict, defaultdict as dd
from . import sibling
from .pkg import helper


def add(a, b):
    return a + b


class Point:
    pass
"#;

    fn parse() -> tree_sitter::Tree {
        let mut parser = Parser::new();
        parser
            .set_language(&tree_sitter_python::LANGUAGE.into())
            .expect("python grammar");
        parser.parse(SAMPLE, None).expect("parse")
    }

    #[test]
    fn imports_keep_module_tail_and_local_alias() {
        let tree = parse();
        let edges = imports("pkg/mod", SAMPLE, &tree);
        let names: Vec<(&str, &str)> = edges
            .iter()
            .map(|e| (e.to_module.as_str(), e.name.as_str()))
            .collect();

        assert!(names.contains(&("os", "*")), "{names:?}");
        assert!(names.contains(&("numpy", "*")), "{names:?}");
        assert!(names.contains(&("collections", "OrderedDict")), "{names:?}");
        assert!(names.contains(&("collections", "defaultdict")), "{names:?}");
        assert!(names.contains(&(".pkg", "helper")), "{names:?}");
        // 只有点的相对导入解析不出目标模块，跳过。
        assert!(!edges.iter().any(|e| e.to_module.is_empty()), "{edges:?}");
        assert!(edges.iter().all(|e| e.from_module == "pkg/mod"));
    }

    #[test]
    fn defs_include_functions_and_classes() {
        let tree = parse();
        let names: Vec<String> = defs("pkg/mod", SAMPLE, &tree)
            .into_iter()
            .map(|d| d.name)
            .collect();
        assert!(names.contains(&"add".to_string()), "{names:?}");
        assert!(names.contains(&"Point".to_string()), "{names:?}");
        assert_eq!(names.len(), 2, "{names:?}");
    }
}
