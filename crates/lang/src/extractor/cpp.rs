//! C++ 的 AST → facts 翻译。
//!
//! node kind 与字段名对照 `tree-sitter-cpp 0.23.4` 的 `src/node-types.json`：
//! 与 C 同形的 `function_definition{type,declarator,body}` 与 `preproc_include{path}`；
//! 类型侧多出 `class_specifier{name,body}` 与 `namespace_definition{name,body}`；
//! 类体是 `field_declaration_list`，成员可能是 `field_declaration`（字段/方法声明）、
//! `declaration`（构造函数声明）或 `function_definition`（内联实现），模板成员外层套
//! `template_declaration`。`namespace_definition` 在 `FileFacts` 里没有对应的桶，
//! 落成 `fields = 0`、`methods = 直接成员函数数` 的 `Type`，让命名空间进入类型视图。

use code_analy_core::facts::{Func, Type};
use tree_sitter::{Node, Tree};

use super::{collect_tokens_with, score_complexity, text, walk, FileFacts};

/// 成员访问节点：`p->x`、`s.x`、`this->x` 都是 `field_expression`，接收者在 `argument` 字段。
const FIELD_KINDS: &[&str] = &["field_expression"];

/// 计入分支数的节点。
const BRANCH_KINDS: &[&str] = &[
    "if_statement",
    "for_statement",
    "for_range_loop",
    "while_statement",
    "do_statement",
    "case_statement",
    "conditional_expression",
    "catch_clause",
];

/// 计入嵌套深度的节点（认知复杂度）。
const NESTING_KINDS: &[&str] = &[
    "if_statement",
    "for_statement",
    "for_range_loop",
    "while_statement",
    "do_statement",
    "switch_statement",
    "conditional_expression",
    "lambda_expression",
];

/// C++ 在 `LITERAL_KINDS` 之外的字面量 kind。
const EXTRA_LITERAL_KINDS: &[&str] = &[
    "number_literal",
    "string_literal",
    "raw_string_literal",
    "char_literal",
    "concatenated_string",
    "true",
    "false",
    "null",
];

/// C++ 的注释节点叫 `comment`，不在 Rust 口径的 `COMMENT_KINDS` 里。
const EXTRA_COMMENT_KINDS: &[&str] = &["comment"];

/// 解析一个 C++ 文件并抽出事实。`module_id` 由调用方按路径算出。
pub fn extract(module_id: &str, src: &str, tree: &Tree) -> FileFacts {
    let mut facts = FileFacts {
        refers: super::refers_from_imports(crate::symbols::cpp::imports(module_id, src, tree)),
        ..FileFacts::default()
    };

    walk(tree.root_node(), &mut |node| match node.kind() {
        "function_definition" => facts.funcs.push(func_from(node, module_id, src)),
        "struct_specifier" | "class_specifier" => {
            if let Some(ty) = type_from(node, module_id, src) {
                facts.tys.push(ty);
            }
        }
        "namespace_definition" => {
            if let Some(ty) = namespace_from(node, module_id, src) {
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
        if child.kind() == "compound_statement" || text(child, src).trim() == "void" {
            continue;
        }
        count += 1;
    }
    count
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
        // `operator+`、`~Foo` 这类声明符没有标识符子节点，退回原文。
        text(node, src).trim().to_string()
    } else {
        last.to_string()
    }
}

fn type_from(node: Node<'_>, module_id: &str, src: &str) -> Option<Type> {
    // 匿名 struct/class（`typedef struct {...} X;`）没有身份，跳过。
    let name = node.child_by_field_name("name")?;
    // 只有带 `body` 的才是定义：前置声明 `class Foo;` 与使用处的引用都不进类型清单。
    let body = node.child_by_field_name("body")?;
    let mut fields = 0u32;
    let mut methods = 0u32;
    count_members(body, &mut fields, &mut methods);

    Some(Type {
        file: module_id.to_string(),
        name: text(name, src).to_string(),
        start: node.start_position().row + 1,
        end: node.end_position().row + 1,
        methods,
        fields,
    })
}

/// 类体成员：字段/方法/构造函数声明都在 `field_declaration` 或 `declaration` 上，
/// 内联实现是 `function_definition`，模板成员外面套着 `template_declaration`。
fn count_members(body: Node<'_>, fields: &mut u32, methods: &mut u32) {
    for i in 0..body.named_child_count() as u32 {
        let Some(child) = body.named_child(i) else {
            continue;
        };
        match child.kind() {
            "function_definition" => *methods += 1,
            "field_declaration" | "declaration" => {
                if has_member_function(child) {
                    *methods += 1;
                } else {
                    *fields += 1;
                }
            }
            "template_declaration" => count_members(child, fields, methods),
            _ => {}
        }
    }
}

/// `int area(void) const;` 是方法，`void (*cb)(int);` 是函数指针字段：
/// 只有最内层声明符是名字（不是 `pointer_declarator`/`parenthesized_declarator`）才算方法。
fn has_member_function(node: Node<'_>) -> bool {
    let Some(declarator) = node.child_by_field_name("declarator") else {
        return false;
    };
    let Some(signature) = function_declarator_of(declarator) else {
        return false;
    };
    matches!(
        signature
            .child_by_field_name("declarator")
            .map(|d| d.kind()),
        Some(
            "identifier"
                | "field_identifier"
                | "qualified_identifier"
                | "destructor_name"
                | "operator_name"
                | "template_function"
        )
    )
}

fn namespace_from(node: Node<'_>, module_id: &str, src: &str) -> Option<Type> {
    let name = node.child_by_field_name("name")?;
    let mut methods = 0u32;
    if let Some(body) = node.child_by_field_name("body") {
        for i in 0..body.named_child_count() as u32 {
            if body.named_child(i).map(|child| child.kind()) == Some("function_definition") {
                methods += 1;
            }
        }
    }

    Some(Type {
        file: module_id.to_string(),
        name: text(name, src).to_string(),
        start: node.start_position().row + 1,
        end: node.end_position().row + 1,
        methods,
        fields: 0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"
#include <vector>
#include "shape.h"

namespace geo {

class Shape {
public:
    Shape(int sides) : sides_(sides) {}

    int sides() const {
        return sides_;
    }

    template <typename U>
    U cast() const {
        return U{};
    }

private:
    int sides_;
};

struct Point {
    double x;
    double y;
};

int area(const Shape& s) {
    // comments must not leak into the token stream
    if (s.sides() > 2) {
        return s.sides();
    }
    return 0;
}

}  // namespace geo
"#;

    fn parse_sample() -> FileFacts {
        let mut parser = tree_sitter::Parser::new();
        parser
            .set_language(&tree_sitter_cpp::LANGUAGE.into())
            .expect("cpp grammar");
        let tree = parser.parse(SAMPLE, None).expect("parse");
        assert!(
            !tree.root_node().has_error(),
            "sample must be syntactically valid"
        );
        extract("demo", SAMPLE, &tree)
    }

    #[test]
    fn extracts_functions_and_types_with_parameter_counts() {
        let facts = parse_sample();
        let names: Vec<&str> = facts.funcs.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, vec!["Shape", "sides", "cast", "area"]);

        assert_eq!(facts.funcs[0].params, 1);
        assert_eq!(facts.funcs[1].params, 0);
        assert_eq!(facts.funcs[2].params, 0);
        assert_eq!(facts.funcs[3].params, 1);

        let shape = facts
            .tys
            .iter()
            .find(|ty| ty.name == "Shape")
            .expect("Shape");
        assert_eq!(shape.fields, 1);
        // 构造函数、`sides`、以及模板成员 `cast`（外面套着 template_declaration）。
        assert_eq!(shape.methods, 3);

        let point = facts
            .tys
            .iter()
            .find(|ty| ty.name == "Point")
            .expect("Point");
        assert_eq!(point.fields, 2);

        // 命名空间落成 fields=0 的 Type，便于命名空间进入类型视图。
        let geo = facts.tys.iter().find(|ty| ty.name == "geo").expect("geo");
        assert_eq!(geo.fields, 0);
        assert_eq!(geo.methods, 1);
        // Shape、Point、geo 三个；没有 body 的前置声明/使用处引用不算类型。
        assert_eq!(facts.tys.len(), 3, "{:?}", facts.tys);
    }

    #[test]
    fn include_directives_become_refers_and_if_counts_as_a_branch() {
        let facts = parse_sample();
        let targets: Vec<&str> = facts.refers.iter().map(|r| r.to_module.as_str()).collect();
        assert!(targets.contains(&"vector"), "{targets:?}");
        assert!(targets.contains(&"shape.h"), "{targets:?}");
        assert!(facts.refers.iter().all(|r| r.from_module == "demo"));

        let area = facts.funcs.iter().find(|f| f.name == "area").expect("area");
        assert_eq!(area.branches, 1);
        assert_eq!(area.cog_complexity, 1);
        assert!(area.token_bag.iter().any(|t| t == "ID"));
        // 注释（`comment`）不进 token 流。
        assert!(!area.token_bag.iter().any(|t| t == "comment"));
    }

    #[test]
    fn parameter_field_access_and_test_path_are_detected() {
        const SRC: &str = r#"
struct Point {
    double x;
    double y;
};

double area(const Point& p) {
    return p.x * p.y;
}

double local_only() {
    Point q{};
    return q.x;
}
"#;
        let mut parser = tree_sitter::Parser::new();
        parser
            .set_language(&tree_sitter_cpp::LANGUAGE.into())
            .expect("cpp grammar");
        let tree = parser.parse(SRC, None).expect("parse");
        let facts = extract("tests/demo", SRC, &tree);
        let by_name = |name: &str| -> &Func {
            facts
                .funcs
                .iter()
                .find(|f| f.name == name)
                .unwrap_or_else(|| panic!("missing {name}: {:?}", facts.funcs))
        };

        // `p` 是形参：`p.x`/`p.y` 算访问他人数据。
        assert!(
            by_name("area").other_field_access >= 1,
            "{:?}",
            by_name("area")
        );
        assert_eq!(by_name("area").self_field_access, 0);
        // `q` 是局部变量，不算访问他人数据。
        assert_eq!(by_name("local_only").other_field_access, 0);
        // `tests/` 路径让整份文件的函数都进测试口径。
        assert!(by_name("area").in_test_module);
    }
}
