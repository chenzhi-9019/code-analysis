//! Java 的导入边与定义索引。
//!
//! 对照 `tree-sitter-java 0.23.5` 的 `node-types.json`：`import_declaration` **没有字段**，
//! 子节点是 `scoped_identifier` / `identifier` 加可选的 `asterisk`，所以按文本解析：
//! `import java.util.List;` → 目标模块 `java.util`、名字 `List`；
//! `import java.util.*;` → 目标模块 `java.util`、名字 `*`；
//! `import static java.lang.Math.PI;` 同样剥掉 `static` 后处理。
//!
//! Java 的目标模块是包名（与文件级 `module_id` 不同构），`core::symbols::resolve` 会把它
//! 判成未解析——这是刻意的「宁缺勿错」，不假装包名等于文件名。

use code_analy_core::symbols::{Def, ImportEdge};
use tree_sitter::{Node, Tree};

/// 抽出本文件的导入边。
pub fn imports(module_id: &str, src: &str, tree: &Tree) -> Vec<ImportEdge> {
    let mut edges = Vec::new();
    for_each_node(tree.root_node(), &mut |node| {
        if node.kind() != "import_declaration" {
            return;
        }
        if let Some(edge) = parse_import(module_id, text(node, src)) {
            edges.push(edge);
        }
    });
    edges.sort();
    edges.dedup();
    edges
}

/// 抽出本文件定义的名字（类型、方法、构造器）。
pub fn defs(module_id: &str, src: &str, tree: &Tree) -> Vec<Def> {
    let mut defs = Vec::new();
    for_each_node(tree.root_node(), &mut |node| match node.kind() {
        "class_declaration"
        | "interface_declaration"
        | "enum_declaration"
        | "record_declaration"
        | "annotation_type_declaration"
        | "method_declaration"
        | "constructor_declaration"
        | "compact_constructor_declaration" => {
            if let Some(name) = node.child_by_field_name("name") {
                push_def(&mut defs, module_id, text(name, src));
            }
        }
        _ => {}
    });
    defs.sort();
    defs.dedup();
    defs
}

/// `import [static] a.b.C;` → (`a.b`, `C`)；`import a.b.*;` → (`a.b`, `*`)。
fn parse_import(module_id: &str, raw: &str) -> Option<ImportEdge> {
    let path = raw.trim().strip_prefix("import").unwrap_or(raw).trim();
    let path = path.strip_prefix("static").unwrap_or(path).trim();
    let path = path.trim_end_matches(';').trim();
    if path.is_empty() {
        return None;
    }

    let (module, name) = match path.rsplit_once('.') {
        Some((module, name)) => (module, name),
        None => return None,
    };
    let name = name.trim();
    let module = module.trim();
    if name.is_empty() || module.is_empty() {
        return None;
    }
    Some(ImportEdge {
        from_module: module_id.to_string(),
        to_module: module.to_string(),
        name: name.to_string(),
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
package com.example;

import java.util.List;
import java.util.*;
import static java.lang.Math.PI;

public class Counter {
    private int count;

    public Counter(int start) {
        this.count = start;
    }

    public int value() {
        return count;
    }
}

interface Shape {
    double area();
}
"#;

    fn parse() -> tree_sitter::Tree {
        let mut parser = Parser::new();
        parser
            .set_language(&tree_sitter_java::LANGUAGE.into())
            .expect("java grammar");
        parser.parse(SAMPLE, None).expect("parse")
    }

    #[test]
    fn import_declarations_split_package_and_name() {
        let tree = parse();
        let edges = imports("src/Counter", SAMPLE, &tree);
        let pairs: Vec<(&str, &str)> = edges
            .iter()
            .map(|e| (e.to_module.as_str(), e.name.as_str()))
            .collect();

        assert!(pairs.contains(&("java.util", "List")), "{pairs:?}");
        assert!(pairs.contains(&("java.util", "*")), "{pairs:?}");
        assert!(pairs.contains(&("java.lang.Math", "PI")), "{pairs:?}");
        assert!(edges.iter().all(|e| e.from_module == "src/Counter"));
    }

    #[test]
    fn defs_cover_types_methods_and_constructors() {
        let tree = parse();
        let names: Vec<String> = defs("src/Counter", SAMPLE, &tree)
            .into_iter()
            .map(|d| d.name)
            .collect();
        assert!(names.contains(&"Counter".to_string()), "{names:?}");
        assert!(names.contains(&"value".to_string()), "{names:?}");
        assert!(names.contains(&"Shape".to_string()), "{names:?}");
        assert!(names.contains(&"area".to_string()), "{names:?}");
    }
}
