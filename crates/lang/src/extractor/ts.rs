//! TypeScript 的 AST → facts 翻译（只用 `LANGUAGE_TYPESCRIPT`，不涉及 TSX）。
//!
//! node kind 与字段名对照 `tree-sitter-typescript 0.23.2` 的
//! `typescript/src/node-types.json`：
//! `function_declaration{name,parameters,body}`、`function_signature{name,parameters}`、
//! `method_definition{name,parameters,body}`、`method_signature{name,parameters}`、
//! `class_declaration`/`abstract_class_declaration`/`interface_declaration`/
//! `type_alias_declaration`/`enum_declaration`、`import_statement{source}`。
//!
//! 与 JS 同口径：不抓 `arrow_function`（匿名）；`interface_body` 的 `method_signature` 与
//! `property_signature` 分别计入类型的 methods/fields，`class_body` 的成员则是
//! `method_definition`/`public_field_definition` 等，两套 kind 名不同，逐个列出。

use code_analy_core::facts::{Func, Type};
use tree_sitter::{Node, Tree};

use super::{collect_tokens_with, count_params, score_complexity, text, walk, FileFacts};

/// 计入函数的节点。
const FUNC_KINDS: &[&str] = &[
    "function_declaration",
    "function_signature",
    "generator_function_declaration",
    "method_definition",
    "method_signature",
    "abstract_method_signature",
];

/// 计入类型的节点。
const TYPE_KINDS: &[&str] = &[
    "class_declaration",
    "abstract_class_declaration",
    "interface_declaration",
    "type_alias_declaration",
    "enum_declaration",
];

/// 类型体内算方法的成员节点。
const MEMBER_FUNC_KINDS: &[&str] = &[
    "method_definition",
    "method_signature",
    "abstract_method_signature",
    "call_signature",
];

/// 类型体内算字段的成员节点。
const MEMBER_FIELD_KINDS: &[&str] = &[
    "field_definition",
    "public_field_definition",
    "property_signature",
];

/// 成员访问节点：`this.x` / `obj.x` 都是 `member_expression`，接收者在 `object` 字段。
const FIELD_KINDS: &[&str] = &["member_expression"];

/// 计入分支数的节点。
const BRANCH_KINDS: &[&str] = &[
    "if_statement",
    "for_statement",
    "for_in_statement",
    "while_statement",
    "do_statement",
    "switch_case",
    "switch_default",
    "catch_clause",
    "ternary_expression",
];

/// 计入嵌套深度的节点（认知复杂度）。
const NESTING_KINDS: &[&str] = &[
    "if_statement",
    "for_statement",
    "for_in_statement",
    "while_statement",
    "do_statement",
    "switch_statement",
    "ternary_expression",
    "arrow_function",
];

/// TS 在 `LITERAL_KINDS` 之外的字面量 kind。
const EXTRA_LITERAL_KINDS: &[&str] = &[
    "number",
    "string",
    "template_string",
    "regex",
    "true",
    "false",
    "null",
    "undefined",
];

/// TS 的注释节点叫 `comment`，另有 `html_comment` 与 `hash_bang_line` 两种边角形态。
const EXTRA_COMMENT_KINDS: &[&str] = &["comment", "html_comment", "hash_bang_line"];

/// 解析一个 TypeScript 文件并抽出事实。`module_id` 由调用方按路径算出。
pub fn extract(module_id: &str, src: &str, tree: &Tree) -> FileFacts {
    let mut facts = FileFacts {
        refers: super::refers_from_imports(crate::symbols::ts::imports(module_id, src, tree)),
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

    // 只有「访问了形参上的字段」才算他人数据，局部变量的 `item.x` 不算。
    let param_receivers = super::collect_param_names(node, src, "parameters");
    let (self_field_access, other_field_access) = body
        .map(|body| super::count_field_access(body, src, FIELD_KINDS, "object", &param_receivers))
        .unwrap_or((0, 0));

    Func {
        file: module_id.to_string(),
        name,
        start: node.start_position().row + 1,
        end: node.end_position().row + 1,
        params: count_params(node, "parameters", &[]),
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
            let kind = child.kind();
            if MEMBER_FUNC_KINDS.contains(&kind) {
                methods += 1;
            } else if MEMBER_FIELD_KINDS.contains(&kind) {
                fields += 1;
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

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"
import { readFile as read } from "fs";
import * as path from "./utils/path";

interface Point {
  x: number;
  y: number;
  move(dx: number): void;
}

class Counter implements Point {
  count: number = 0;
  x: number = 0;
  y: number = 0;

  constructor(step: number) {
    this.count = step;
  }

  move(dx: number): void {
    // comments must not leak into the token stream
    if (dx > 0) {
      this.count += dx;
    }
  }
}

function add(a: number, b: number): number {
  return a + b;
}

function noop(): void {}
"#;

    fn parse_sample() -> FileFacts {
        let mut parser = tree_sitter::Parser::new();
        parser
            .set_language(&tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into())
            .expect("typescript grammar");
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
        let func = |name: &str| -> &Func {
            facts
                .funcs
                .iter()
                .find(|f| f.name == name)
                .unwrap_or_else(|| panic!("missing {name}: {:?}", facts.funcs))
        };

        // 接口方法签名、构造函数、类方法与顶层函数都在清单里，匿名箭头函数不在。
        assert_eq!(facts.funcs.len(), 5, "{:?}", facts.funcs);
        assert_eq!(func("add").params, 2);
        assert_eq!(func("constructor").params, 1);
        assert_eq!(func("noop").params, 0);

        let point = facts
            .tys
            .iter()
            .find(|ty| ty.name == "Point")
            .expect("Point");
        assert_eq!(point.fields, 2);
        assert_eq!(point.methods, 1);

        let counter = facts
            .tys
            .iter()
            .find(|ty| ty.name == "Counter")
            .expect("Counter");
        assert_eq!(counter.fields, 3);
        assert_eq!(counter.methods, 2);
    }

    #[test]
    fn imports_become_refers_and_if_counts_as_a_branch() {
        let facts = parse_sample();
        let pairs: Vec<(&str, &str)> = facts
            .refers
            .iter()
            .map(|r| (r.to_module.as_str(), r.name.as_str()))
            .collect();
        assert!(pairs.contains(&("fs", "readFile")), "{pairs:?}");
        assert!(pairs.contains(&("./utils/path", "*")), "{pairs:?}");
        assert!(facts.refers.iter().all(|r| r.from_module == "demo"));

        // 接口的 `move` 只有签名（没有 body），取最后一个是类里的实现。
        let moved = facts
            .funcs
            .iter()
            .rev()
            .find(|f| f.name == "move")
            .expect("move");
        assert_eq!(moved.branches, 1);
        assert_eq!(moved.cog_complexity, 1);
        assert!(moved.token_bag.iter().any(|t| t == "LIT"));
        // 注释（`comment`）不进 token 流。
        assert!(!moved.token_bag.iter().any(|t| t == "comment"));
    }

    #[test]
    fn parameter_field_access_and_test_path_are_detected() {
        const SRC: &str = r#"
interface Box {
  value: number;
}

function read(obj: Box): number {
  return obj.value;
}

function localOnly(): number {
  const item: Box = { value: 1 };
  return item.value;
}
"#;
        let mut parser = tree_sitter::Parser::new();
        parser
            .set_language(&tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into())
            .expect("typescript grammar");
        let tree = parser.parse(SRC, None).expect("parse");
        let facts = extract("tests/demo", SRC, &tree);
        let by_name = |name: &str| -> &Func {
            facts
                .funcs
                .iter()
                .find(|f| f.name == name)
                .unwrap_or_else(|| panic!("missing {name}: {:?}", facts.funcs))
        };

        // `obj` 是形参：`obj.value` 算访问他人数据。
        assert!(
            by_name("read").other_field_access >= 1,
            "{:?}",
            by_name("read")
        );
        assert_eq!(by_name("read").self_field_access, 0);
        // `item` 是局部变量，不算访问他人数据。
        assert_eq!(by_name("localOnly").other_field_access, 0);
        // `tests/` 路径让整份文件的函数都进测试口径。
        assert!(by_name("read").in_test_module);
    }
}
