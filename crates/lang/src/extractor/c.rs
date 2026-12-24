//! C 的 AST → facts 翻译。
//!
//! node kind 与字段名对照 `tree-sitter-c 0.24.2` 的 `src/node-types.json`：
//! `function_definition{type,declarator,body}`（函数名与形参都在 `declarator` 里，
//! 声明符可能是 `function_declarator` / `pointer_declarator` / `parenthesized_declarator` 的组合，
//! 所以先沿链找到 `function_declarator`）、`struct_specifier{name,body}`、
//! `field_declaration_list > field_declaration`、`preproc_include{path}`、
//! `binary_expression{operator}`（`&&`/`||` 计分支）。
//!
//! 参数口径：数 `parameter_list` 的 named children；`int f(void)` 的 `void` 表示没有参数，
//! K&R 风格的参数声明（`compound_statement`）不算形参。

use code_analy_core::facts::{Func, Type};
use tree_sitter::{Node, Tree};

use super::{collect_tokens_with, score_complexity, text, walk, FileFacts};

/// 成员访问节点：`p->x` 与 `s.x` 都是 `field_expression`，接收者在 `argument` 字段。
const FIELD_KINDS: &[&str] = &["field_expression"];

/// 计入分支数的节点。
const BRANCH_KINDS: &[&str] = &[
    "if_statement",
    "for_statement",
    "while_statement",
    "do_statement",
    "case_statement",
    "conditional_expression",
];

/// 计入嵌套深度的节点（认知复杂度）。
const NESTING_KINDS: &[&str] = &[
    "if_statement",
    "for_statement",
    "while_statement",
    "do_statement",
    "switch_statement",
    "conditional_expression",
];

/// C 在 `LITERAL_KINDS` 之外的字面量 kind。
const EXTRA_LITERAL_KINDS: &[&str] = &[
    "number_literal",
    "string_literal",
    "char_literal",
    "concatenated_string",
    "true",
    "false",
    "null",
];

/// C 的注释节点叫 `comment`，不在 Rust 口径的 `COMMENT_KINDS` 里。
const EXTRA_COMMENT_KINDS: &[&str] = &["comment"];

/// 解析一个 C 文件并抽出事实。`module_id` 由调用方按路径算出。
pub fn extract(module_id: &str, src: &str, tree: &Tree) -> FileFacts {
    let mut facts = FileFacts {
        refers: super::refers_from_imports(crate::symbols::c::imports(module_id, src, tree)),
        ..FileFacts::default()
    };

    walk(tree.root_node(), &mut |node| match node.kind() {
        "function_definition" => facts.funcs.push(func_from(node, module_id, src)),
        "struct_specifier" => {
            if let Some(ty) = type_from(node, module_id, src) {
                facts.tys.push(ty);
            }
        }
        _ => {}
    });

    facts
}

fn func_from(node: Node<'_>, module_id: &str, src: &str) -> Func {
    let declarator = node.child_by_field_name("declarator");
    let name = declarator
        .map(|declarator| declarator_name(declarator, src))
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

    // 只有「访问了形参上的字段」才算他人数据，局部变量的 `q.x` 不算。
    let param_receivers = declarator
        .and_then(function_declarator_of)
        .map(|signature| super::collect_param_names(signature, src, "parameters"))
        .unwrap_or_default();
    let (self_field_access, other_field_access) = body
        .map(|body| super::count_field_access(body, src, FIELD_KINDS, "argument", &param_receivers))
        .unwrap_or((0, 0));

    Func {
        file: module_id.to_string(),
        name,
        start: node.start_position().row + 1,
        end: node.end_position().row + 1,
        params: declarator
            .map(|declarator| params_of(declarator, src))
            .unwrap_or(0),
        branches,
        cog_complexity: cog,
        tokens: bag.len() as u32,
        token_bag: bag.into_iter().map(|t| t.to_string()).collect(),
        in_test_module: super::is_test_path(module_id),
        self_field_access,
        other_field_access,
        ..Default::default()
    }
}

fn params_of(declarator: Node<'_>, src: &str) -> u32 {
    let Some(signature) = function_declarator_of(declarator) else {
        return 0;
    };
    let Some(list) = signature.child_by_field_name("parameters") else {
        return 0;
    };
    let mut count = 0;
    for i in 0..list.named_child_count() as u32 {
        let Some(child) = list.named_child(i) else {
            continue;
        };
        // `int f(void)` 表示零个参数；K&R 风格的参数声明不是形参。
        if child.kind() == "compound_statement" || text(child, src).trim() == "void" {
            continue;
        }
        count += 1;
    }
    count
}

/// 沿声明符链下降，找到带 `parameters` 的 `function_declarator`。
///
/// C 的声明符可以套多层（`*f()`、`(*f)()`、`f()[3]`），每层都只往子节点走，必然终止。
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
        // `operator+`、`~Foo` 这类声明符没有标识符子节点，退回原文。
        text(node, src).trim().to_string()
    } else {
        last.to_string()
    }
}

fn type_from(node: Node<'_>, module_id: &str, src: &str) -> Option<Type> {
    // 匿名 struct（`typedef struct {...} Point;`）没有身份，跳过。
    let name = node.child_by_field_name("name")?;
    // 只有带 `body` 的才是定义：`struct point *p;` 这类引用也会解析成 struct_specifier。
    let body = node.child_by_field_name("body")?;
    let mut fields = 0u32;
    for i in 0..body.named_child_count() as u32 {
        let Some(child) = body.named_child(i) else {
            continue;
        };
        if child.kind() == "field_declaration" {
            fields += 1;
        }
    }

    Some(Type {
        file: module_id.to_string(),
        name: text(name, src).to_string(),
        start: node.start_position().row + 1,
        end: node.end_position().row + 1,
        methods: 0,
        fields,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"
#include <stdio.h>
#include "util.h"

struct point {
    int x;
    int y;
};

static int add(int a, int b) {
    return a + b;
}

int move(struct point *p, int dx) {
    /* comments must not leak into the token stream */
    if (dx > 0) {
        p->x += dx;
    }
    return p->x;
}

int no_args(void) {
    printf("hi\n");
    return 0;
}
"#;

    fn parse_sample() -> FileFacts {
        let mut parser = tree_sitter::Parser::new();
        parser
            .set_language(&tree_sitter_c::LANGUAGE.into())
            .expect("c grammar");
        let tree = parser.parse(SAMPLE, None).expect("parse");
        assert!(
            !tree.root_node().has_error(),
            "sample must be syntactically valid"
        );
        extract("demo", SAMPLE, &tree)
    }

    #[test]
    fn extracts_functions_and_struct_with_parameter_counts() {
        let facts = parse_sample();
        let names: Vec<&str> = facts.funcs.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, vec!["add", "move", "no_args"]);

        assert_eq!(facts.funcs[0].params, 2);
        assert_eq!(facts.funcs[1].params, 2);
        // `(void)` 是零个参数。
        assert_eq!(facts.funcs[2].params, 0);

        let point = facts
            .tys
            .iter()
            .find(|ty| ty.name == "point")
            .expect("point");
        assert_eq!(point.fields, 2);
        assert_eq!(point.methods, 0);
        // `int move(struct point *p, ...)` 里的 struct 引用不算第二个类型。
        assert_eq!(facts.tys.len(), 1, "{:?}", facts.tys);
    }

    #[test]
    fn include_directives_become_refers_and_if_counts_as_a_branch() {
        let facts = parse_sample();
        let targets: Vec<&str> = facts.refers.iter().map(|r| r.to_module.as_str()).collect();
        assert!(targets.contains(&"stdio.h"), "{targets:?}");
        assert!(targets.contains(&"util.h"), "{targets:?}");
        assert!(facts.refers.iter().all(|r| r.from_module == "demo"));

        let moved = facts.funcs.iter().find(|f| f.name == "move").expect("move");
        assert_eq!(moved.branches, 1);
        assert_eq!(moved.cog_complexity, 1);
        assert!(moved.token_bag.iter().any(|t| t == "ID"));
        assert!(moved.token_bag.iter().any(|t| t == "LIT"));
        // 注释（`comment`）不进 token 流。
        assert!(!moved.token_bag.iter().any(|t| t == "comment"));
    }

    #[test]
    fn parameter_field_access_and_test_path_are_detected() {
        const SRC: &str = r#"
struct point {
    int x;
    int y;
};

int move(struct point *p) {
    return p->x + p->y;
}

int local_only(void) {
    struct point q;
    return q.x;
}
"#;
        let mut parser = tree_sitter::Parser::new();
        parser
            .set_language(&tree_sitter_c::LANGUAGE.into())
            .expect("c grammar");
        let tree = parser.parse(SRC, None).expect("parse");
        let facts = extract("tests/demo", SRC, &tree);
        let by_name = |name: &str| -> &Func {
            facts
                .funcs
                .iter()
                .find(|f| f.name == name)
                .unwrap_or_else(|| panic!("missing {name}: {:?}", facts.funcs))
        };

        // `p` 是形参：`p->x`/`p->y` 算访问他人数据。
        assert!(
            by_name("move").other_field_access >= 1,
            "{:?}",
            by_name("move")
        );
        assert_eq!(by_name("move").self_field_access, 0);
        // `q` 是局部变量，不算访问他人数据。
        assert_eq!(by_name("local_only").other_field_access, 0);
        // `tests/` 路径让整份文件的函数都进测试口径。
        assert!(by_name("move").in_test_module);
        assert!(by_name("local_only").in_test_module);
    }
}
