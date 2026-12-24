//! ES 模块按说明符记录路径和别名。
use code_analy_core::symbols::{Def, ImportEdge};
use tree_sitter::{Node, Tree};

/// 认作定义名的节点 kind。
const DEF_NAME_KINDS: &[&str] = &[
    "identifier",
    "property_identifier",
    "private_property_identifier",
];

/// ES 模块保留相对路径和原始导出名，按导入项记录重命名。
pub fn imports(module_id: &str, src: &str, tree: &Tree) -> Vec<ImportEdge> {
    let mut edges = Vec::new();
    for_each_node(tree.root_node(), &mut |n| {
        if n.kind() != "import_statement" {
            return;
        }
        let Some(source) = n.child_by_field_name("source") else {
            return;
        };
        let target = text(source, src).trim_matches(['"', '\'']);
        let mut push = |name: &str, alias: Option<&str>| {
            edges.push(ImportEdge {
                from_module: module_id.into(),
                to_module: target.into(),
                name: name.into(),
                alias: alias.map(str::to_owned),
            })
        };
        let Some(clause) = n.named_child(0).filter(|v| v.kind() == "import_clause") else {
            push("*", None);
            return;
        };
        for i in 0..clause.named_child_count() as u32 {
            let Some(item) = clause.named_child(i) else {
                continue;
            };
            match item.kind() {
                "identifier" => push("default", Some(text(item, src))),
                "namespace_import" => push("*", item.named_child(0).map(|v| text(v, src))),
                "named_imports" => {
                    for k in 0..item.named_child_count() as u32 {
                        let Some(spec) = item.named_child(k) else {
                            continue;
                        };
                        if let Some(name) = spec.child_by_field_name("name") {
                            push(
                                text(name, src),
                                spec.child_by_field_name("alias").map(|a| text(a, src)),
                            );
                        }
                    }
                }
                _ => (),
            }
        }
    });
    edges.sort();
    edges.dedup();
    edges
}

/// 抽出本文件定义的名字（函数、方法、类、模块级 `const`/`let`/`var` 绑定）。
pub fn defs(module_id: &str, src: &str, tree: &Tree) -> Vec<Def> {
    let mut defs = Vec::new();
    for_each_node(tree.root_node(), &mut |node| {
        let named = match node.kind() {
            "function_declaration"
            | "generator_function_declaration"
            | "class_declaration"
            | "method_definition" => node.child_by_field_name("name"),
            // 局部变量不进定义索引：只收模块级绑定。
            "variable_declarator" if is_module_level(node) => node.child_by_field_name("name"),
            _ => None,
        };
        let Some(named) = named else {
            return;
        };
        if !DEF_NAME_KINDS.contains(&named.kind()) {
            return;
        }
        push_def(&mut defs, module_id, text(named, src));
    });
    defs.sort();
    defs.dedup();
    defs
}

fn is_module_level(node: Node<'_>) -> bool {
    let mut current = node.parent();
    for _ in 0..4 {
        let Some(parent) = current else {
            return false;
        };
        match parent.kind() {
            "program" => return true,
            "lexical_declaration" | "variable_declaration" | "export_statement" => {
                current = parent.parent();
            }
            _ => return false,
        }
    }
    false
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
import React from "react";
import { useState as use, useEffect } from "react";
import * as path from "./utils/path.js";
import "./side-effect";

function add(a, b) {
  return a + b;
}

class Counter {
  increment(step) {
    return step;
  }
}

const helper = (x) => x * 2;
export { helper };
"#;

    fn parse() -> tree_sitter::Tree {
        let mut parser = Parser::new();
        parser
            .set_language(&tree_sitter_javascript::LANGUAGE.into())
            .expect("javascript grammar");
        parser.parse(SAMPLE, None).expect("parse")
    }

    #[test]
    fn imports_keep_binding_names_and_module_segment() {
        let tree = parse();
        let edges = imports("src/app", SAMPLE, &tree);
        let pairs: Vec<(&str, &str)> = edges
            .iter()
            .map(|e| (e.to_module.as_str(), e.name.as_str()))
            .collect();

        assert!(pairs.contains(&("react", "default")), "{pairs:?}");
        assert!(pairs.contains(&("react", "useState")), "{pairs:?}");
        assert!(pairs.contains(&("react", "useEffect")), "{pairs:?}");
        // 相对路径取末段并去掉 `.js`。
        assert!(pairs.contains(&("./utils/path.js", "*")), "{pairs:?}");
        assert!(pairs.contains(&("./side-effect", "*")), "{pairs:?}");
        assert!(edges.iter().all(|e| e.from_module == "src/app"));
    }

    #[test]
    fn defs_cover_functions_methods_classes_and_module_bindings() {
        let tree = parse();
        let names: Vec<String> = defs("src/app", SAMPLE, &tree)
            .into_iter()
            .map(|d| d.name)
            .collect();
        assert!(names.contains(&"add".to_string()), "{names:?}");
        assert!(names.contains(&"Counter".to_string()), "{names:?}");
        assert!(names.contains(&"increment".to_string()), "{names:?}");
        assert!(names.contains(&"helper".to_string()), "{names:?}");
    }
}
