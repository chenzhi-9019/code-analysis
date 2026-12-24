//! 保留完整的 Go 包路径与绑定名。
use code_analy_core::symbols::{Def, ImportEdge};
use tree_sitter::{Node, Tree};

/// 抽出本文件的导入边。
pub fn imports(module_id: &str, src: &str, tree: &Tree) -> Vec<ImportEdge> {
    let mut edges = Vec::new();
    for_each_node(tree.root_node(), &mut |node| {
        if node.kind() != "import_spec" {
            return;
        }
        let Some(path) = node.child_by_field_name("path") else {
            return;
        };
        let alias = node
            .child_by_field_name("name")
            .map(|name| name.utf8_text(src.as_bytes()).unwrap_or(""));
        if let Some(edge) = parse_import(module_id, alias, text(path, src)) {
            edges.push(edge);
        }
    });
    edges.sort();
    edges.dedup();
    edges
}

/// 抽出本文件定义的名字（函数、方法、类型）。
pub fn defs(module_id: &str, src: &str, tree: &Tree) -> Vec<Def> {
    let mut defs = Vec::new();
    for_each_node(tree.root_node(), &mut |node| {
        let is_def = matches!(
            node.kind(),
            "function_declaration" | "method_declaration" | "type_spec" | "type_alias",
        );
        if !is_def {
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

fn parse_import(module_id: &str, alias: Option<&str>, raw: &str) -> Option<ImportEdge> {
    let path = raw
        .trim()
        .trim_matches(|c| c == '"' || c == '`' || c == '\'')
        .trim();
    let last = path.rsplit('/').next().unwrap_or("").trim();
    if last.is_empty() {
        return None;
    }
    let name = last.to_owned();
    Some(ImportEdge {
        alias: alias
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned),
        from_module: module_id.to_string(),
        to_module: path.to_string(),
        name,
    })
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
package demo

import (
	"fmt"
	strings2 "strings"
)

func Add(a, b int) int {
	return a + b
}

type Point struct {
	X int
	Y int
}
"#;

    fn parse() -> tree_sitter::Tree {
        let mut parser = Parser::new();
        parser
            .set_language(&tree_sitter_go::LANGUAGE.into())
            .expect("go grammar");
        parser.parse(SAMPLE, None).expect("parse")
    }

    #[test]
    fn imports_target_the_package_segment_and_keep_aliases() {
        let tree = parse();
        let edges = imports("pkg/demo", SAMPLE, &tree);
        assert_eq!(edges.len(), 2, "{edges:?}");

        let fmt = edges.iter().find(|e| e.to_module == "fmt").expect("fmt");
        assert_eq!(fmt.from_module, "pkg/demo");
        assert_eq!(fmt.name, "fmt");

        let strings = edges
            .iter()
            .find(|e| e.to_module == "strings")
            .expect("strings");
        assert_eq!(strings.name, "strings");
        assert_eq!(strings.alias.as_deref(), Some("strings2"));
    }

    #[test]
    fn defs_include_functions_methods_and_types() {
        let tree = parse();
        let names: Vec<String> = defs("pkg/demo", SAMPLE, &tree)
            .into_iter()
            .map(|d| d.name)
            .collect();
        assert!(names.contains(&"Add".to_string()), "{names:?}");
        assert!(names.contains(&"Point".to_string()), "{names:?}");
        assert_eq!(names.len(), 2, "{names:?}");
    }
}
