//! Go 的 AST → facts 翻译。
//!
//! node kind 与字段名对照 `tree-sitter-go 0.25.0` 的 `src/node-types.json`：
//! `function_declaration{name,parameters,body}`、`method_declaration{receiver,name,parameters,body}`、
//! `type_declaration`（自身无 `name`，名字在子节点 `type_spec{name,type}` / `type_alias{name,type}` 上）、
//! `import_spec{name,path}`、`struct_type > field_declaration_list > field_declaration`、
//! `interface_type > method_elem`。
//!
//! 参数口径：Go 的 `parameter_declaration` 是 `commaSep(field('name', identifier))`，
//! `func f(a, b int)` 只有一个参数节点却声明了两个名字，所以按名字数算；接收者是独立字段，
//! 天然不会混进 `parameters`。

use code_analy_core::facts::{Func, Type};
use tree_sitter::{Node, Tree};

use super::{collect_tokens_with, score_complexity, text, walk, FileFacts};

/// 计入函数的节点。
const FUNC_KINDS: &[&str] = &["function_declaration", "method_declaration"];

/// 类型声明节点：`type_declaration` 本身没有名字，由 `type_from_decl` 展开到子节点。
const TYPE_DECL: &str = "type_declaration";

/// 成员访问节点：`p.X` 是 `selector_expression`，接收者在 `operand` 字段。
const FIELD_KINDS: &[&str] = &["selector_expression"];

/// 计入分支数的节点。
const BRANCH_KINDS: &[&str] = &[
    "if_statement",
    "for_statement",
    "expression_switch_statement",
    "type_switch_statement",
    "select_statement",
    "expression_case",
    "type_case",
    "communication_case",
];

/// 计入嵌套深度的节点（认知复杂度）。
const NESTING_KINDS: &[&str] = &[
    "if_statement",
    "for_statement",
    "expression_switch_statement",
    "type_switch_statement",
    "select_statement",
    "func_literal",
];

/// Go 在 `LITERAL_KINDS` 之外的字面量 kind。
const EXTRA_LITERAL_KINDS: &[&str] = &[
    "int_literal",
    "float_literal",
    "imaginary_literal",
    "rune_literal",
    "interpreted_string_literal",
    "raw_string_literal",
    "true",
    "false",
    "nil",
];

/// Go 的注释节点叫 `comment`，不在 Rust 口径的 `COMMENT_KINDS` 里。
const EXTRA_COMMENT_KINDS: &[&str] = &["comment"];

/// 解析一个 Go 文件并抽出事实。`module_id` 由调用方按路径算出。
pub fn extract(module_id: &str, src: &str, tree: &Tree) -> FileFacts {
    let mut facts = FileFacts {
        refers: super::refers_from_imports(crate::symbols::go::imports(module_id, src, tree)),
        ..FileFacts::default()
    };

    walk(tree.root_node(), &mut |node| match node.kind() {
        kind if FUNC_KINDS.contains(&kind) => facts.funcs.push(func_from(node, module_id, src)),
        TYPE_DECL => type_from_decl(node, module_id, src, &mut facts.tys),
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

    // 只有「访问了形参上的字段」才算他人数据，局部变量的 `v.X` 不算。
    let param_receivers = super::collect_param_names(node, src, "parameters");
    let (self_field_access, other_field_access) = body
        .map(|body| super::count_field_access(body, src, FIELD_KINDS, "operand", &param_receivers))
        .unwrap_or((0, 0));

    Func {
        file: module_id.to_string(),
        name,
        start: node.start_position().row + 1,
        end: node.end_position().row + 1,
        params: params_of(node),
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

fn params_of(node: Node<'_>) -> u32 {
    let Some(list) = node.child_by_field_name("parameters") else {
        return 0;
    };
    let mut count = 0;
    for i in 0..list.named_child_count() as u32 {
        let Some(child) = list.named_child(i) else {
            continue;
        };
        match child.kind() {
            // `func f(a, b int)`：一个参数节点声明多个名字。
            "parameter_declaration" => {
                let names = (0..child.child_count())
                    .filter_map(|j| child.child(j))
                    .filter(|name| name.kind() == "identifier")
                    .count() as u32;
                // 只有类型没有名字（`func f(int)`）时按一个参数算。
                count += names.max(1);
            }
            "variadic_parameter_declaration" => count += 1,
            _ => {}
        }
    }
    count
}

/// 一个 `type_declaration` 可能裹着多个 `type_spec`（`type ( A int; B string )`），逐个落地。
fn type_from_decl(node: Node<'_>, module_id: &str, src: &str, out: &mut Vec<Type>) {
    for i in 0..node.named_child_count() as u32 {
        let Some(spec) = node.named_child(i) else {
            continue;
        };
        if !matches!(spec.kind(), "type_spec" | "type_alias") {
            continue;
        }
        if let Some(name) = spec.child_by_field_name("name") {
            let (fields, methods) = spec
                .child_by_field_name("type")
                .map(members_of)
                .unwrap_or((0, 0));
            out.push(Type {
                file: module_id.to_string(),
                name: text(name, src).to_string(),
                start: spec.start_position().row + 1,
                end: spec.end_position().row + 1,
                methods,
                fields,
            });
        }
    }
}

/// `type Foo struct{...}` 数字段；`type I interface{...}` 数方法；别名/函数类型给 0。
fn members_of(ty: Node<'_>) -> (u32, u32) {
    let mut fields = 0;
    let mut methods = 0;
    for i in 0..ty.named_child_count() as u32 {
        let Some(child) = ty.named_child(i) else {
            continue;
        };
        match child.kind() {
            "field_declaration_list" => {
                fields += (0..child.named_child_count() as u32)
                    .filter_map(|j| child.named_child(j))
                    .filter(|field| field.kind() == "field_declaration")
                    .count() as u32;
            }
            "method_elem" => methods += 1,
            _ => {}
        }
    }
    (fields, methods)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"
package demo

import (
	"fmt"
	"strings"
)

func Add(a, b int) int {
	return a + b
}

func (p *Point) Move(dx, dy int) {
	if dx > 0 {
		p.X += dx
	}
}

type Point struct {
	X int
	Y int
}

func main() {
	// comments must not leak into the token stream
	fmt.Println(strings.TrimSpace(" x "))
}
"#;

    fn parse_sample() -> FileFacts {
        let mut parser = tree_sitter::Parser::new();
        parser
            .set_language(&tree_sitter_go::LANGUAGE.into())
            .expect("go grammar");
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
        assert_eq!(names, vec!["Add", "Move", "main"]);

        // `Add(a, b int)` 是一个参数节点、两个名字。
        assert_eq!(facts.funcs[0].params, 2);
        // 接收者不算参数。
        assert_eq!(facts.funcs[1].params, 2);
        assert_eq!(facts.funcs[2].params, 0);
        // 注释（`comment`）不进 token 流。
        assert!(!facts.funcs[2]
            .token_bag
            .iter()
            .any(|token| token == "comment"));

        let point = facts
            .tys
            .iter()
            .find(|ty| ty.name == "Point")
            .expect("Point");
        assert_eq!(point.fields, 2);
        assert_eq!(point.methods, 0);
        assert_eq!(point.start, 19);
    }

    #[test]
    fn import_specs_become_refers_and_if_counts_as_a_branch() {
        let facts = parse_sample();
        let targets: Vec<&str> = facts.refers.iter().map(|r| r.to_module.as_str()).collect();
        assert!(targets.contains(&"fmt"), "{targets:?}");
        assert!(targets.contains(&"strings"), "{targets:?}");
        assert!(facts.refers.iter().all(|r| r.from_module == "demo"));
        assert!(facts.refers.iter().all(|r| !r.resolved));

        let moved = facts.funcs.iter().find(|f| f.name == "Move").expect("Move");
        assert_eq!(moved.branches, 1);
        assert_eq!(moved.cog_complexity, 1);
        assert!(moved.token_bag.iter().any(|t| t == "ID"));
    }

    #[test]
    fn parameter_field_access_and_test_path_are_detected() {
        const SRC: &str = r#"
package demo

type Point struct {
	X int
	Y int
}

func Move(p Point) int {
	return p.X + p.Y
}

func localOnly() int {
	var v Point
	return v.X
}
"#;
        let mut parser = tree_sitter::Parser::new();
        parser
            .set_language(&tree_sitter_go::LANGUAGE.into())
            .expect("go grammar");
        let tree = parser.parse(SRC, None).expect("parse");
        let facts = extract("tests/demo", SRC, &tree);
        let by_name = |name: &str| -> &Func {
            facts
                .funcs
                .iter()
                .find(|f| f.name == name)
                .unwrap_or_else(|| panic!("missing {name}: {:?}", facts.funcs))
        };

        // `p` 是形参：`p.X`/`p.Y` 算访问他人数据。
        assert!(
            by_name("Move").other_field_access >= 1,
            "{:?}",
            by_name("Move")
        );
        assert_eq!(by_name("Move").self_field_access, 0);
        // `v` 是局部变量，不算访问他人数据。
        assert_eq!(by_name("localOnly").other_field_access, 0);
        // `tests/` 路径让整份文件的函数都进测试口径。
        assert!(by_name("Move").in_test_module);
    }
}
