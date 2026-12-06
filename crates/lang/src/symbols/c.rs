//! C 的导入边与定义索引。
//!
//! 对照 `tree-sitter-c 0.24.2` 的 `node-types.json`：`preproc_include{path}`，`path` 是
//! `string_literal`（`#include "util.h"`）或 `system_lib_string`（`#include <stdio.h>`）。
//!
//! 头文件名 → 目标模块：去引号/尖括号、取路径末段、去掉头文件扩展名
//! （`"../src/util.h"` → `util`），这样能对上 `module_id_of` 产出的无扩展名模块 id。
//! `#include_next`、宏拼出来的 include（`path` 是 `call_expression`/`identifier`）解析不出
//! 具体头文件，直接跳过。

use code_analy_core::symbols::{Def, ImportEdge};
use tree_sitter::{Node, Tree};

/// 抽出本文件的导入边（每个 `#include` 一条）。
pub fn imports(module_id: &str, src: &str, tree: &Tree) -> Vec<ImportEdge> {
    let mut edges = Vec::new();
    for_each_node(tree.root_node(), &mut |node| {
        if node.kind() != "preproc_include" {
            return;
        }
        let Some(path) = node.child_by_field_name("path") else {
            return;
        };
        let Some(target) = include_target(text(path, src)) else {
            return;
        };
        edges.push(ImportEdge {
            from_module: module_id.to_string(),
            name: target.clone(),
            to_module: target,
        });
    });
    edges.sort();
    edges.dedup();
    edges
}

/// 抽出本文件定义的名字（函数、函数原型、结构体、typedef）。
pub fn defs(module_id: &str, src: &str, tree: &Tree) -> Vec<Def> {
    let mut defs = Vec::new();
    for_each_node(tree.root_node(), &mut |node| {
        match node.kind() {
            "function_definition" => {
                if let Some(declarator) = node.child_by_field_name("declarator") {
                    push_def(&mut defs, module_id, &declarator_name(declarator, src));
                }
            }
            "struct_specifier" => {
                // 只有带 body 的才是定义：`struct point *p;` 只是引用。
                if node.child_by_field_name("body").is_none() {
                    return;
                }
                if let Some(name) = node.child_by_field_name("name") {
                    push_def(&mut defs, module_id, text(name, src));
                }
            }
            // `typedef struct {...} Point;` 的名字在 type_definition 上。
            "type_definition" => {
                if let Some(declarator) = node.child_by_field_name("declarator") {
                    push_def(&mut defs, module_id, &declarator_name(declarator, src));
                }
            }
            // 头文件里的函数原型只在顶层收，函数体内的局部声明不算定义索引。
            "declaration" if is_translation_unit_level(node) => {
                let Some(declarator) = node.child_by_field_name("declarator") else {
                    return;
                };
                if function_declarator_of(declarator).is_some() {
                    push_def(&mut defs, module_id, &declarator_name(declarator, src));
                }
            }
            _ => {}
        }
    });
    defs.sort();
    defs.dedup();
    defs
}

/// `#include "util.h"` / `#include <stdio.h>` → `util` / `stdio`。
fn include_target(raw: &str) -> Option<String> {
    let trimmed = raw
        .trim()
        .trim_matches(|c| c == '"' || c == '<' || c == '>' || c == '\'')
        .trim();
    let last = trimmed.rsplit(&['/', '\\'][..]).next().unwrap_or("").trim();
    let stem = strip_header_extension(last);
    if stem.is_empty() {
        None
    } else {
        Some(stem.to_string())
    }
}

fn strip_header_extension(name: &str) -> &str {
    const EXTENSIONS: &[&str] = &[".h", ".hh", ".hpp", ".hxx", ".inc", ".inl", ".ipp"];
    for extension in EXTENSIONS {
        if let Some(stem) = name.strip_suffix(extension) {
            return stem;
        }
    }
    name
}

/// 沿声明符链下降，找到带 `parameters` 的 `function_declarator`。
fn function_declarator_of(node: Node<'_>) -> Option<Node<'_>> {
    if node.kind() == "function_declarator" {
        return Some(node);
    }
    let next = node
        .child_by_field_name("declarator")
        .or_else(|| node.named_child(0))?;
    function_declarator_of(next)
}

/// 声明符链里最内层的名字：`*foo(...)` → `foo`，`ns::bar(...)` → `bar`。
fn declarator_name(node: Node<'_>, src: &str) -> String {
    let mut last = "";
    let mut stack = vec![node];
    while let Some(current) = stack.pop() {
        match current.kind() {
            // 形参列表里的标识符不是函数名。
            "parameter_list" => continue,
            "identifier" | "field_identifier" | "type_identifier" => {
                last = text(current, src);
            }
            _ => {
                for i in (0..current.named_child_count() as u32).rev() {
                    if let Some(child) = current.named_child(i) {
                        stack.push(child);
                    }
                }
            }
        }
    }
    if last.is_empty() {
        text(node, src).trim().to_string()
    } else {
        last.to_string()
    }
}

/// 顶层声明：父链只经过 translation_unit / linkage_specification。
fn is_translation_unit_level(node: Node<'_>) -> bool {
    let mut current = node.parent();
    for _ in 0..3 {
        let Some(parent) = current else {
            return false;
        };
        match parent.kind() {
            "translation_unit" => return true,
            "linkage_specification" | "declaration_list" => current = parent.parent(),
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
#include <stdio.h>
#include "../src/util.h"

typedef struct {
    int x;
    int y;
} Point;

int add(int a, int b);

static int internal(int a) {
    return a + 1;
}

int main(void) {
    return add(1, 2);
}
"#;

    fn parse() -> tree_sitter::Tree {
        let mut parser = Parser::new();
        parser
            .set_language(&tree_sitter_c::LANGUAGE.into())
            .expect("c grammar");
        parser.parse(SAMPLE, None).expect("parse")
    }

    #[test]
    fn include_directives_map_to_header_module_ids() {
        let tree = parse();
        let edges = imports("src/main", SAMPLE, &tree);
        let targets: Vec<&str> = edges.iter().map(|e| e.to_module.as_str()).collect();
        assert!(targets.contains(&"stdio"), "{targets:?}");
        // 相对路径取末段并去掉 `.h`。
        assert!(targets.contains(&"util"), "{targets:?}");
        assert!(edges.iter().all(|e| e.from_module == "src/main"));
    }

    #[test]
    fn defs_cover_functions_prototypes_and_typedefs() {
        let tree = parse();
        let names: Vec<String> = defs("src/main", SAMPLE, &tree)
            .into_iter()
            .map(|d| d.name)
            .collect();
        assert!(names.contains(&"add".to_string()), "{names:?}");
        assert!(names.contains(&"internal".to_string()), "{names:?}");
        assert!(names.contains(&"main".to_string()), "{names:?}");
        assert!(names.contains(&"Point".to_string()), "{names:?}");
    }
}
