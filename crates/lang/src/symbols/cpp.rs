//! C++ 的导入边与定义索引。
//!
//! 对照 `tree-sitter-cpp 0.23.4` 的 `node-types.json`：`preproc_include{path}` 与 C 同形；
//! 定义侧多出 `class_specifier{name}`、`struct_specifier{name}`、`namespace_definition{name}`，
//! 以及 `template_declaration` 里包着的 `function_definition`/`class_specifier`（遍历会落到内层）。
//!
//! 头文件名口径与 C 一致（末段 + 去扩展名）；`#include_next` 与宏拼出来的 include 跳过。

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

/// 抽出本文件定义的名字（函数、函数原型、类/结构体、命名空间、typedef）。
pub fn defs(module_id: &str, src: &str, tree: &Tree) -> Vec<Def> {
    let mut defs = Vec::new();
    for_each_node(tree.root_node(), &mut |node| {
        match node.kind() {
            "function_definition" => {
                if let Some(declarator) = node.child_by_field_name("declarator") {
                    push_def(&mut defs, module_id, &declarator_name(declarator, src));
                }
            }
            "struct_specifier" | "class_specifier" | "namespace_definition" => {
                // 前置声明与使用处的引用没有 body，不是定义。
                if node.child_by_field_name("body").is_none() {
                    return;
                }
                if let Some(name) = node.child_by_field_name("name") {
                    push_def(&mut defs, module_id, text(name, src));
                }
            }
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

/// `#include <vector>` / `#include "shape.h"` → `vector` / `shape`。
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
    const EXTENSIONS: &[&str] = &[
        ".h", ".hh", ".hpp", ".hxx", ".inc", ".inl", ".ipp", ".tpp", ".txx",
    ];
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
#include <memory>
#include "shape.hpp"

namespace geo {

class Shape {
public:
    virtual int sides() const;
};

struct Point {
    double x;
};

int area(const Shape& s);

}  // namespace geo

int geo::area(const Shape& s) {
    return s.sides();
}
"#;

    fn parse() -> tree_sitter::Tree {
        let mut parser = Parser::new();
        parser
            .set_language(&tree_sitter_cpp::LANGUAGE.into())
            .expect("cpp grammar");
        parser.parse(SAMPLE, None).expect("parse")
    }

    #[test]
    fn include_directives_map_to_header_module_ids() {
        let tree = parse();
        let edges = imports("src/geo", SAMPLE, &tree);
        let targets: Vec<&str> = edges.iter().map(|e| e.to_module.as_str()).collect();
        assert!(targets.contains(&"memory"), "{targets:?}");
        assert!(targets.contains(&"shape"), "{targets:?}");
        assert!(edges.iter().all(|e| e.from_module == "src/geo"));
    }

    #[test]
    fn defs_cover_namespaces_classes_functions_and_prototypes() {
        let tree = parse();
        let names: Vec<String> = defs("src/geo", SAMPLE, &tree)
            .into_iter()
            .map(|d| d.name)
            .collect();
        assert!(names.contains(&"geo".to_string()), "{names:?}");
        assert!(names.contains(&"Shape".to_string()), "{names:?}");
        assert!(names.contains(&"Point".to_string()), "{names:?}");
        assert!(names.contains(&"area".to_string()), "{names:?}");
    }
}
