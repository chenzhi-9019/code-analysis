//! Go 的导入边与定义索引。
//!
//! 对照 `tree-sitter-go 0.25.0` 的 `node-types.json`：`import_spec{name,path}`，分组导入
//! `import ( ... )` 只是套了层 `import_spec_list`，遍历照样命中每个 `import_spec`。
//!
//! 路径口径刻意保守：`import "example.com/x/y"` 的目标模块取**末段** `y`（Go 的包标识就是路径末段，
//! 而 `Def.module` 是文件级模块 id，`core::symbols::resolve` 用 basename 把两边接起来）；
//! 引号（双引号/反引号）与别名分别处理，解析不出来就跳过，不猜。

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
    let name = match alias.map(str::trim) {
        Some(alias) if !alias.is_empty() => alias.to_string(),
        _ => last.to_string(),
    };
    Some(ImportEdge {
        from_module: module_id.to_string(),
        to_module: last.to_string(),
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
        assert_eq!(strings.name, "strings2");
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
