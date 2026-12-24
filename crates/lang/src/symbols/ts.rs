//! ES 模块按说明符记录路径和别名。
use code_analy_core::symbols::Def;
use tree_sitter::{Node, Tree};

/// 认作定义名的节点 kind。
const DEF_NAME_KINDS: &[&str] = &[
    "identifier",
    "property_identifier",
    "private_property_identifier",
    "type_identifier",
];

pub use super::js::imports;

/// 抽出本文件定义的名字（函数、方法、类、接口、类型别名、枚举、模块级绑定）。
pub fn defs(module_id: &str, src: &str, tree: &Tree) -> Vec<Def> {
    let mut defs = Vec::new();
    for_each_node(tree.root_node(), &mut |node| {
        let named = match node.kind() {
            "function_declaration"
            | "function_signature"
            | "generator_function_declaration"
            | "method_definition"
            | "method_signature"
            | "abstract_method_signature"
            | "class_declaration"
            | "abstract_class_declaration"
            | "interface_declaration"
            | "type_alias_declaration"
            | "enum_declaration" => node.child_by_field_name("name"),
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
import { readFile as read } from "fs";
import type { Config } from "./config.ts";
import * as path from "./utils/path";

interface Point {
  x: number;
  move(dx: number): void;
}

type Id = string;

enum Color {
  Red,
  Green,
}

function add(a: number, b: number): number {
  return a + b;
}

const VERSION = "1.0.0";
"#;

    fn parse() -> tree_sitter::Tree {
        let mut parser = Parser::new();
        parser
            .set_language(&tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into())
            .expect("typescript grammar");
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

        assert!(pairs.contains(&("fs", "readFile")), "{pairs:?}");
        assert!(pairs.contains(&("./config.ts", "Config")), "{pairs:?}");
        assert!(pairs.contains(&("./utils/path", "*")), "{pairs:?}");
        assert!(edges.iter().all(|e| e.from_module == "src/app"));
    }

    #[test]
    fn defs_cover_declarations_and_module_bindings() {
        let tree = parse();
        let names: Vec<String> = defs("src/app", SAMPLE, &tree)
            .into_iter()
            .map(|d| d.name)
            .collect();
        assert!(names.contains(&"add".to_string()), "{names:?}");
        assert!(names.contains(&"Point".to_string()), "{names:?}");
        assert!(names.contains(&"Id".to_string()), "{names:?}");
        assert!(names.contains(&"Color".to_string()), "{names:?}");
        assert!(names.contains(&"VERSION".to_string()), "{names:?}");
    }
}
