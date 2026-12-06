//! JavaScript 的导入边与定义索引。
//!
//! 对照 `tree-sitter-javascript 0.25.0` 的 `node-types.json`：
//! `import_statement{source}` 的 `source` 是 `string`；导入的绑定名在
//! `import_clause` 里——默认导入是裸 `identifier`、`namespace_import`（`* as ns`）、
//! `named_imports > import_specifier{name,alias}`；`import "m"` 没有绑定名。
//!
//! 路径口径：取说明符的**末段**并去掉脚本扩展名（`"./utils/path.js"` → `path`），
//! 这样能对上 `module_id_of` 产出的无扩展名文件级 id；打包别名（`@scope/pkg`）只留 `pkg`，
//! 属于已知的近似。CommonJS 的 `require()` 不在这里处理（调用表达式不是 import 语句）。

use code_analy_core::symbols::{Def, ImportEdge};
use tree_sitter::{Node, Tree};

/// 认作定义名的节点 kind。
const DEF_NAME_KINDS: &[&str] = &[
    "identifier",
    "property_identifier",
    "private_property_identifier",
];

/// 抽出本文件的导入边。
pub fn imports(module_id: &str, src: &str, tree: &Tree) -> Vec<ImportEdge> {
    let mut edges = Vec::new();
    for_each_node(tree.root_node(), &mut |node| {
        if node.kind() != "import_statement" {
            return;
        }
        let Some(source) = node.child_by_field_name("source") else {
            return;
        };
        let Some(target) = specifier_target(text(source, src)) else {
            return;
        };

        let mut names = Vec::new();
        collect_import_names(node, src, &mut names);
        if names.is_empty() {
            // `import "m"` 只求副作用，没有绑定名：名字退化为模块段。
            names.push(target.to_string());
        }
        for name in names {
            edges.push(ImportEdge {
                from_module: module_id.to_string(),
                to_module: target.to_string(),
                name,
            });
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

fn collect_import_names(node: Node<'_>, src: &str, out: &mut Vec<String>) {
    for i in 0..node.named_child_count() as u32 {
        let Some(clause) = node.named_child(i) else {
            continue;
        };
        if clause.kind() != "import_clause" {
            continue;
        }
        for j in 0..clause.named_child_count() as u32 {
            let Some(part) = clause.named_child(j) else {
                continue;
            };
            match part.kind() {
                // 默认导入：`import React from "react"`。
                "identifier" => push_name(out, text(part, src)),
                // 命名空间导入：`import * as path from "..."`。
                "namespace_import" => {
                    if let Some(alias) = part.named_child(0) {
                        push_name(out, text(alias, src));
                    }
                }
                "named_imports" => {
                    for k in 0..part.named_child_count() as u32 {
                        let Some(specifier) = part.named_child(k) else {
                            continue;
                        };
                        if specifier.kind() != "import_specifier" {
                            continue;
                        }
                        let local = specifier
                            .child_by_field_name("alias")
                            .or_else(|| specifier.child_by_field_name("name"));
                        if let Some(local) = local {
                            push_name(out, text(local, src));
                        }
                    }
                }
                _ => {}
            }
        }
    }
}

/// 说明符 → 目标模块：去引号、取末段、去脚本扩展名。
fn specifier_target(raw: &str) -> Option<&str> {
    let specifier = raw
        .trim()
        .trim_matches(|c| c == '"' || c == '\'' || c == '`');
    let last = specifier.rsplit('/').next().unwrap_or("").trim();
    let last = strip_script_extension(last);
    if last.is_empty() || last == "." || last == ".." {
        None
    } else {
        Some(last)
    }
}

fn strip_script_extension(name: &str) -> &str {
    const EXTENSIONS: &[&str] = &[".js", ".jsx", ".ts", ".tsx", ".mjs", ".cjs", ".mts", ".cts"];
    for extension in EXTENSIONS {
        if let Some(stem) = name.strip_suffix(extension) {
            return stem;
        }
    }
    name
}

/// 模块级绑定：`variable_declarator → (export_statement?) → program`。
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

fn push_name(out: &mut Vec<String>, raw: &str) {
    let name = raw
        .trim()
        .trim_matches(|c| c == '"' || c == '\'' || c == '`');
    if !name.is_empty() {
        out.push(name.to_string());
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

        assert!(pairs.contains(&("react", "React")), "{pairs:?}");
        assert!(pairs.contains(&("react", "use")), "{pairs:?}");
        assert!(pairs.contains(&("react", "useEffect")), "{pairs:?}");
        // 相对路径取末段并去掉 `.js`。
        assert!(pairs.contains(&("path", "path")), "{pairs:?}");
        assert!(pairs.contains(&("side-effect", "side-effect")), "{pairs:?}");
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
