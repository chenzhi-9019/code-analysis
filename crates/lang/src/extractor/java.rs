//! Java 的 AST → facts 翻译。
//!
//! node kind 与字段名对照 `tree-sitter-java 0.23.5` 的 `src/node-types.json`：
//! `method_declaration{name,parameters,body}`、`constructor_declaration{name,parameters,body}`、
//! `compact_constructor_declaration{name,body}`、`class_declaration{name,body}`、
//! `interface_declaration`/`enum_declaration`/`record_declaration{name,body}`、
//! `formal_parameters`（`receiver_parameter` 不算参数）、`field_declaration{declarator}`、
//! `switch_label`（旧式 `case ...:` 与新式 `case ... ->` 都由它承载）。
//!
//! 枚举的方法声明被 `enum_body_declarations` 又包了一层，`members_of` 会往里走一层。

use code_analy_core::facts::{Func, Type};
use tree_sitter::{Node, Tree};

use super::{collect_tokens_with, count_params, score_complexity, text, walk, FileFacts};

/// 计入函数的节点。
const FUNC_KINDS: &[&str] = &[
    "method_declaration",
    "constructor_declaration",
    "compact_constructor_declaration",
];

/// 计入类型的节点。
const TYPE_KINDS: &[&str] = &[
    "class_declaration",
    "interface_declaration",
    "enum_declaration",
    "record_declaration",
];

/// 数参数时跳过的节点：Lambda 的接收参数不是方法形参。
const PARAM_SKIP: &[&str] = &["receiver_parameter"];

/// 成员访问节点：`this.count` / `other.count` 都是 `field_access`，接收者在 `object` 字段。
const FIELD_KINDS: &[&str] = &["field_access"];

/// 计入分支数的节点。
const BRANCH_KINDS: &[&str] = &[
    "if_statement",
    "for_statement",
    "enhanced_for_statement",
    "while_statement",
    "do_statement",
    "switch_label",
    "catch_clause",
    "ternary_expression",
];

/// 计入嵌套深度的节点（认知复杂度）。
const NESTING_KINDS: &[&str] = &[
    "if_statement",
    "for_statement",
    "enhanced_for_statement",
    "while_statement",
    "do_statement",
    "switch_expression",
    "ternary_expression",
    "lambda_expression",
];

/// Java 在 `LITERAL_KINDS` 之外的字面量 kind。
const EXTRA_LITERAL_KINDS: &[&str] = &[
    "decimal_integer_literal",
    "hex_integer_literal",
    "octal_integer_literal",
    "binary_integer_literal",
    "decimal_floating_point_literal",
    "hex_floating_point_literal",
    "string_literal",
    "character_literal",
    "true",
    "false",
    "null_literal",
];

/// Java 的注释是 `line_comment`/`block_comment`，已在 `COMMENT_KINDS` 里，无需补充。
const EXTRA_COMMENT_KINDS: &[&str] = &[];

/// 解析一个 Java 文件并抽出事实。`module_id` 由调用方按路径算出。
pub fn extract(module_id: &str, src: &str, tree: &Tree) -> FileFacts {
    let mut facts = FileFacts {
        refers: super::refers_from_imports(crate::symbols::java::imports(module_id, src, tree)),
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

    // 只有「访问了形参上的字段」才算他人数据，局部变量的 `c.count` 不算。
    let param_receivers = super::collect_param_names(node, src, "parameters");
    let (self_field_access, other_field_access) = body
        .map(|body| super::count_field_access(body, src, FIELD_KINDS, "object", &param_receivers))
        .unwrap_or((0, 0));
    // JUnit 的测试方法靠 `@Test` 标注，路径之外的第二个判据。
    let in_test_module = super::is_test_path(module_id) || has_test_annotation(node, src);

    Func {
        file: module_id.to_string(),
        name,
        start: node.start_position().row + 1,
        end: node.end_position().row + 1,
        params: count_params(node, "parameters", PARAM_SKIP),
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

/// 方法/构造器上是否带 `@Test`。
///
/// `modifiers` 是 `method_declaration` 的匿名子节点（不是字段），不带参数的注解是
/// `marker_annotation`、带参数的（`@Test(timeout = 1)`）是 `annotation`，名字都在 `name` 上。
fn has_test_annotation(node: Node<'_>, src: &str) -> bool {
    for i in 0..node.child_count() {
        let Some(child) = node.child(i) else {
            continue;
        };
        if !matches!(
            child.kind(),
            "modifiers" | "marker_annotation" | "annotation"
        ) {
            continue;
        }
        let mut found = false;
        walk(child, &mut |current| {
            if !matches!(current.kind(), "marker_annotation" | "annotation") {
                return;
            }
            let name = current
                .child_by_field_name("name")
                .map(|name| text(name, src))
                .unwrap_or("");
            if name.rsplit('.').next() == Some("Test") {
                found = true;
            }
        });
        if found {
            return true;
        }
    }
    false
}

fn type_from(node: Node<'_>, module_id: &str, src: &str) -> Type {
    let name = node
        .child_by_field_name("name")
        .map(|n| text(n, src).to_string())
        .unwrap_or_else(|| "<anon>".to_string());

    let mut fields = 0u32;
    let mut methods = 0u32;
    if let Some(body) = node.child_by_field_name("body") {
        members_of(body, &mut fields, &mut methods);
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

fn members_of(body: Node<'_>, fields: &mut u32, methods: &mut u32) {
    for i in 0..body.named_child_count() as u32 {
        let Some(child) = body.named_child(i) else {
            continue;
        };
        let kind = child.kind();
        match kind {
            // 枚举的成员声明被包在 enum_body_declarations 里。
            "enum_body_declarations" => members_of(child, fields, methods),
            "field_declaration" | "constant_declaration" => *fields += declarators_of(child),
            _ if FUNC_KINDS.contains(&kind) => *methods += 1,
            _ => {}
        }
    }
}

/// `int a, b;` 是一条 `field_declaration` 两个字段；没有 declarator 时按一个算。
fn declarators_of(node: Node<'_>) -> u32 {
    let declarators = (0..node.named_child_count() as u32)
        .filter_map(|i| node.named_child(i))
        .filter(|child| child.kind() == "variable_declarator")
        .count() as u32;
    declarators.max(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"
package com.example;

import java.util.List;
import static java.lang.Math.PI;

public class Counter implements Runnable {
    private int count;
    private int limit;

    public Counter(int start, int stop) {
        this.count = start;
        this.limit = stop;
    }

    @Override
    public void run() {
        // comments must not leak into the token stream
        if (count < limit) {
            count += 1;
        }
    }

    public String describe() {
        List<String> names = new java.util.ArrayList<>();
        return "counter";
    }

    public int weight(int base) {
        switch (base) {
            case 1:
                return 1;
            case 2:
                return 2;
            default:
                return 0;
        }
    }
}

interface Shape {
    double area();
}
"#;

    fn parse_sample() -> FileFacts {
        let mut parser = tree_sitter::Parser::new();
        parser
            .set_language(&tree_sitter_java::LANGUAGE.into())
            .expect("java grammar");
        let tree = parser.parse(SAMPLE, None).expect("parse");
        assert!(
            !tree.root_node().has_error(),
            "sample must be syntactically valid"
        );
        extract("demo", SAMPLE, &tree)
    }

    #[test]
    fn extracts_methods_and_class_with_parameter_counts() {
        let facts = parse_sample();
        let names: Vec<&str> = facts.funcs.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, vec!["Counter", "run", "describe", "weight", "area"]);

        assert_eq!(facts.funcs[0].params, 2);
        assert_eq!(facts.funcs[1].params, 0);
        assert_eq!(facts.funcs[2].params, 0);

        // `switch` 的每个 label（含 default）记一个分支。
        assert_eq!(facts.funcs[3].branches, 3);
        assert_eq!(facts.funcs[3].cog_complexity, 1);

        let counter = facts
            .tys
            .iter()
            .find(|ty| ty.name == "Counter")
            .expect("Counter");
        assert_eq!(counter.fields, 2);
        assert_eq!(counter.methods, 4);

        let shape = facts
            .tys
            .iter()
            .find(|ty| ty.name == "Shape")
            .expect("Shape");
        assert_eq!(shape.methods, 1);
    }

    #[test]
    fn import_declarations_become_refers_and_if_counts_as_a_branch() {
        let facts = parse_sample();
        let pairs: Vec<(&str, &str)> = facts
            .refers
            .iter()
            .map(|r| (r.to_module.as_str(), r.name.as_str()))
            .collect();
        assert!(pairs.contains(&("java.util", "List")), "{pairs:?}");
        assert!(pairs.contains(&("java.lang.Math", "PI")), "{pairs:?}");
        assert!(facts.refers.iter().all(|r| r.from_module == "demo"));

        let run = facts.funcs.iter().find(|f| f.name == "run").expect("run");
        assert_eq!(run.branches, 1);
        assert_eq!(run.cog_complexity, 1);
        assert!(run.token_bag.iter().any(|t| t == "ID"));
        // 注释（`line_comment`）不进 token 流。
        assert!(!run.token_bag.iter().any(|t| t.contains("comment")));
    }

    #[test]
    fn parameter_field_access_and_test_annotation_are_detected() {
        const SRC: &str = r#"
class Counter {
    private int count;

    @Test
    public void visited(Counter other) {
        int value = other.count;
    }

    public void localOnly(Counter other) {
        Counter copy = other;
        int value = copy.count;
    }
}
"#;
        let mut parser = tree_sitter::Parser::new();
        parser
            .set_language(&tree_sitter_java::LANGUAGE.into())
            .expect("java grammar");
        let tree = parser.parse(SRC, None).expect("parse");
        // 路径不是测试路径，`in_test_module` 只能靠 `@Test` 判定。
        let facts = extract("demo", SRC, &tree);
        let by_name = |name: &str| -> &Func {
            facts
                .funcs
                .iter()
                .find(|f| f.name == name)
                .unwrap_or_else(|| panic!("missing {name}: {:?}", facts.funcs))
        };

        // `other` 是形参：`other.count` 算访问他人数据。
        assert!(
            by_name("visited").other_field_access >= 1,
            "{:?}",
            by_name("visited")
        );
        assert_eq!(by_name("visited").self_field_access, 0);
        // `copy` 是局部变量，不算访问他人数据。
        assert_eq!(by_name("localOnly").other_field_access, 0);
        // `@Test` 注解进测试口径，没注解的不进。
        assert!(by_name("visited").in_test_module, "@Test 应判定为测试代码");
        assert!(!by_name("localOnly").in_test_module);
    }
}
