//! Python 的 AST → facts 翻译。
//!
//! node kind 与字段名对照 `tree-sitter-python 0.25.0` 的 `src/node-types.json`：
//! `function_definition{name,parameters,body}`、`class_definition{name,body}`、
//! `parameters` 的 named children（`identifier`/`default_parameter`/`typed_parameter`/
//! `typed_default_parameter`/`list_splat_pattern`/`dictionary_splat_pattern`，外加两个分隔符
//! `positional_separator` 与 `keyword_separator`）、`import_statement{name}`、
//! `import_from_statement{module_name,name}`。
//!
//! `decorated_definition` 只是外壳（字段 `definition`），遍历会落到里面的
//! `function_definition` / `class_definition`，不需要单独处理。
//! Python 没有 `self_parameter` 这种节点，`self`/`cls` 是普通参数，因此照实计入 `params`。

use code_analy_core::facts::{Func, Type};
use tree_sitter::{Node, Tree};

use super::{collect_tokens_with, count_params, score_complexity, text, walk, FileFacts};

/// 计入函数的节点。
const FUNC_KINDS: &[&str] = &["function_definition"];

/// 计入类型的节点。
const TYPE_KINDS: &[&str] = &["class_definition"];

/// 数参数时不算的节点：`/` 与裸 `*` 只是分隔符。
const PARAM_SEPARATORS: &[&str] = &["positional_separator", "keyword_separator"];

/// 成员访问节点：`self.x` / `other.x` 都是 `attribute`，接收者在 `object` 字段。
const FIELD_KINDS: &[&str] = &["attribute"];

/// 计入分支数的节点。
const BRANCH_KINDS: &[&str] = &[
    "if_statement",
    "elif_clause",
    "for_statement",
    "while_statement",
    "match_statement",
    "case_clause",
    "except_clause",
    "conditional_expression",
    "boolean_operator",
];

/// 计入嵌套深度的节点（认知复杂度）。
const NESTING_KINDS: &[&str] = &[
    "if_statement",
    "for_statement",
    "while_statement",
    "match_statement",
    "lambda",
];

/// Python 在 `LITERAL_KINDS` 之外的字面量 kind。
const EXTRA_LITERAL_KINDS: &[&str] = &[
    "string",
    "integer",
    "float",
    "true",
    "false",
    "none",
    "ellipsis",
    "concatenated_string",
];

/// Python 的注释节点叫 `comment`，不在 Rust 口径的 `COMMENT_KINDS` 里。
const EXTRA_COMMENT_KINDS: &[&str] = &["comment"];

/// 解析一个 Python 文件并抽出事实。`module_id` 由调用方按路径算出。
pub fn extract(module_id: &str, src: &str, tree: &Tree) -> FileFacts {
    let mut facts = FileFacts {
        refers: super::refers_from_imports(crate::symbols::python::imports(module_id, src, tree)),
        ..FileFacts::default()
    };

    walk(tree.root_node(), &mut |node| match node.kind() {
        kind if FUNC_KINDS.contains(&kind) => facts.funcs.push(func_from(node, module_id, src)),
        kind if TYPE_KINDS.contains(&kind) => facts.tys.push(type_from(node, module_id, src)),
        _ => {}
    });

    facts
}

fn func_from(node: Node<'_>, module_id: &str, src: &str) -> Func {
    let name = node
        .child_by_field_name("name")
        .map(|n| text(n, src).to_string())
        .unwrap_or_else(|| "<anon>".to_string());

    let body = node.child_by_field_name("body");
    let mut bag: Vec<&str> = Vec::new();
    let mut branches = 0u32;
    let mut cog = 0u32;
    if let Some(body) = body {
        collect_tokens_with(body, EXTRA_LITERAL_KINDS, EXTRA_COMMENT_KINDS, &mut bag);
        score_complexity(
            body,
            src,
            0,
            BRANCH_KINDS,
            NESTING_KINDS,
            &mut branches,
            &mut cog,
        );
    }

    // 只有「访问了形参上的字段」才算他人数据；Python 的 `self` 也是普通参数。
    let param_receivers = super::collect_param_names(node, src, "parameters");
    let (self_field_access, other_field_access) = body
        .map(|body| super::count_field_access(body, src, FIELD_KINDS, "object", &param_receivers))
        .unwrap_or((0, 0));
    // Python 的测试惯例是路径 + 函数名前缀（`test_*`），两条都算。
    let in_test_module = super::is_test_path(module_id) || name.starts_with("test_");

    Func {
        file: module_id.to_string(),
        name,
        start: node.start_position().row + 1,
        end: node.end_position().row + 1,
        params: count_params(node, "parameters", PARAM_SEPARATORS),
        branches,
        cog_complexity: cog,
        tokens: bag.len() as u32,
        token_bag: bag.into_iter().map(|t| t.to_string()).collect(),
        in_test_module,
        self_field_access,
        other_field_access,
        ..Default::default()
    }
}

fn type_from(node: Node<'_>, module_id: &str, src: &str) -> Type {
    let name = node
        .child_by_field_name("name")
        .map(|n| text(n, src).to_string())
        .unwrap_or_else(|| "<anon>".to_string());

    let mut methods = 0u32;
    let mut fields = 0u32;
    if let Some(body) = node.child_by_field_name("body") {
        for i in 0..body.named_child_count() as u32 {
            let Some(child) = body.named_child(i) else {
                continue;
            };
            match child.kind() {
                "function_definition" => methods += 1,
                "decorated_definition" => {
                    // `@property def area(self)` 这类装饰器方法。
                    if child
                        .child_by_field_name("definition")
                        .map(|definition| definition.kind())
                        == Some("function_definition")
                    {
                        methods += 1;
                    }
                }
                // 类字段是 `X = 0` 这样的赋值语句：左值是标识符才数（docstring 等不算）。
                "expression_statement" if is_class_assignment(child) => fields += 1,
                _ => {}
            }
        }
    }

    Type {
        file: module_id.to_string(),
        name,
        start: node.start_position().row + 1,
        end: node.end_position().row + 1,
        methods,
        fields,
    }
}

fn is_class_assignment(statement: Node<'_>) -> bool {
    let Some(assignment) = statement.named_child(0) else {
        return false;
    };
    if assignment.kind() != "assignment" {
        return false;
    }
    assignment
        .child_by_field_name("left")
        .map(|left| left.kind() == "identifier")
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"
import os
from collections import OrderedDict


class Point:
    """一个点。"""

    X = 0

    def __init__(self, x, y):
        self.x = x
        self.y = y

    def move(self, dx=0, *, dy=0):
        if dx > 0:
            self.x += dx
        return self.x


def add(a, b):
    # comments must not leak into the token stream
    return a + b
"#;

    fn parse_sample() -> FileFacts {
        let mut parser = tree_sitter::Parser::new();
        parser
            .set_language(&tree_sitter_python::LANGUAGE.into())
            .expect("python grammar");
        let tree = parser.parse(SAMPLE, None).expect("parse");
        assert!(
            !tree.root_node().has_error(),
            "sample must be syntactically valid"
        );
        extract("demo", SAMPLE, &tree)
    }

    #[test]
    fn extracts_functions_and_type_with_parameter_counts() {
        let facts = parse_sample();
        let names: Vec<&str> = facts.funcs.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, vec!["__init__", "move", "add"]);

        assert_eq!(facts.funcs[0].params, 3);
        // `dx=0` 与 `dy=0` 两个参数，裸 `*` 只是分隔符。
        assert_eq!(facts.funcs[1].params, 3);
        assert_eq!(facts.funcs[2].params, 2);

        let point = facts
            .tys
            .iter()
            .find(|ty| ty.name == "Point")
            .expect("Point");
        assert_eq!(point.fields, 1);
        assert_eq!(point.methods, 2);
    }

    #[test]
    fn imports_become_refers_and_if_counts_as_a_branch() {
        let facts = parse_sample();
        let targets: Vec<&str> = facts.refers.iter().map(|r| r.to_module.as_str()).collect();
        assert!(targets.contains(&"os"), "{targets:?}");
        assert!(targets.contains(&"collections"), "{targets:?}");
        assert!(facts.refers.iter().all(|r| r.from_module == "demo"));
        assert!(facts.refers.iter().all(|r| !r.resolved));

        let moved = facts.funcs.iter().find(|f| f.name == "move").expect("move");
        assert_eq!(moved.branches, 1);
        assert_eq!(moved.cog_complexity, 1);
        assert!(moved.token_bag.iter().any(|t| t == "LIT"));
        // 注释（`comment`）不进 token 流。
        assert!(!moved.token_bag.iter().any(|t| t == "comment"));
    }

    #[test]
    fn parameter_field_access_and_test_name_are_detected() {
        const SRC: &str = r#"
class Box:
    def __init__(self, other):
        self.x = other.x

    def peek(self, other):
        return other.x


def test_peek():
    return 1
"#;
        let mut parser = tree_sitter::Parser::new();
        parser
            .set_language(&tree_sitter_python::LANGUAGE.into())
            .expect("python grammar");
        let tree = parser.parse(SRC, None).expect("parse");
        // 路径不是测试路径，只靠函数名前缀判定。
        let facts = extract("demo", SRC, &tree);
        let by_name = |name: &str| -> &Func {
            facts
                .funcs
                .iter()
                .find(|f| f.name == name)
                .unwrap_or_else(|| panic!("missing {name}: {:?}", facts.funcs))
        };

        // `self.x` 算自身字段，`other.x`（形参）算他人字段。
        assert_eq!(by_name("__init__").self_field_access, 1);
        assert!(
            by_name("__init__").other_field_access >= 1,
            "{:?}",
            by_name("__init__")
        );
        assert!(
            by_name("peek").other_field_access >= 1,
            "{:?}",
            by_name("peek")
        );
        // `test_` 前缀进测试口径，普通函数不进。
        assert!(
            by_name("test_peek").in_test_module,
            "test_ 前缀应判定为测试代码"
        );
        assert!(!by_name("peek").in_test_module);
    }
}
