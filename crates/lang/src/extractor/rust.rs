//! Rust 的 AST → facts 翻译。
//!
//! node kind 与字段名对照 `tree-sitter-rust 0.24.2` 的 `node-types.json`：
//! `function_item{name,parameters,body,return_type,type_parameters}`、
//! `impl_item{type,trait,body}`、`struct_item{name,body}`、`use_declaration{argument}`、
//! `call_expression{function,arguments}`、`field_expression{value,field}`。

use code_analy_core::facts::{Func, Refer, Type};
use tree_sitter::{Node, Tree};

use super::{normalize_leaf, FileFacts, LeafToken};

/// 成员访问节点（用于特性依恋的字段级判据）。
const FIELD_KINDS: &[&str] = &["field_expression"];

/// 计入分支数的节点。
const BRANCH_KINDS: &[&str] = &[
    "if_expression",
    "match_arm",
    "loop_expression",
    "while_expression",
    "for_expression",
    "try_expression",
];

/// 计入嵌套深度的节点（认知复杂度）。
const NESTING_KINDS: &[&str] = &[
    "if_expression",
    "match_expression",
    "loop_expression",
    "while_expression",
    "for_expression",
    "closure_expression",
];

/// 解析一个 Rust 文件并抽出事实。`module_id` 由调用方按路径算出。
///
/// 遍历带上下文：`in_trait_impl` 用于 `unused_abstraction` 的 trait 实现豁免，
/// `in_test` 用于测试模块豁免（`#[cfg(test)]` 覆盖的 item 及其子树）。
pub fn extract(module_id: &str, src: &str, tree: &Tree) -> FileFacts {
    let mut facts = FileFacts::default();
    visit(tree.root_node(), Ctx::default(), module_id, src, &mut facts);
    facts
}

#[derive(Debug, Clone, Copy, Default)]
struct Ctx {
    in_trait_impl: bool,
    in_test: bool,
}

fn is_item_list(kind: &str) -> bool {
    matches!(kind, "source_file" | "declaration_list")
}

fn visit(node: Node<'_>, ctx: Ctx, module_id: &str, src: &str, facts: &mut FileFacts) {
    match node.kind() {
        "function_item" | "function_signature_item" => {
            facts.funcs.push(func_from(node, module_id, src, ctx))
        }
        "struct_item" | "enum_item" | "union_item" | "trait_item" => {
            facts.tys.push(type_from(node, module_id, src))
        }
        "use_declaration" => {
            if let Some(refer) = refer_from(node, module_id, src) {
                facts.refers.push(refer);
            }
        }
        _ => {}
    }

    let item_list = is_item_list(node.kind());
    let mut pending_test = false;
    for i in 0..node.child_count() {
        let Some(child) = node.child(i) else {
            continue;
        };
        let mut child_ctx = ctx;
        if item_list {
            match child.kind() {
                // `#[cfg(test)]` 修饰的是**下一个 item**，属性本身不是 item。
                "attribute_item" => {
                    if text(child, src).contains("test") {
                        pending_test = true;
                    }
                    continue;
                }
                "inner_attribute_item"
                | "visibility_modifier"
                | "line_comment"
                | "block_comment" => continue,
                _ => {
                    child_ctx.in_test = ctx.in_test || pending_test;
                    pending_test = false;
                }
            }
        }
        // `impl_item` 可能直接挂在 `source_file` 下（item 列表分支已处理过属性），
        // 因此 trait 实现的判定要独立于「父节点是不是 item 列表」。
        if child.kind() == "impl_item" {
            let is_trait_impl = child.child_by_field_name("trait").is_some();
            child_ctx.in_trait_impl = ctx.in_trait_impl || is_trait_impl;
        }
        visit(child, child_ctx, module_id, src, facts);
    }
}

fn text<'a>(node: Node<'_>, src: &'a str) -> &'a str {
    node.utf8_text(src.as_bytes()).unwrap_or("")
}

fn func_from(node: Node<'_>, module_id: &str, src: &str, ctx: Ctx) -> Func {
    let name = node
        .child_by_field_name("name")
        .map(|n| text(n, src).to_string())
        .unwrap_or_else(|| "<anon>".to_string());

    let body = node.child_by_field_name("body");
    let param_receivers = super::collect_param_names(node, src, "parameters");
    let (self_field_access, other_field_access) = body
        .map(|body| super::count_field_access(body, src, FIELD_KINDS, "value", &param_receivers))
        .unwrap_or((0, 0));
    let mut bag: Vec<&str> = Vec::new();
    let mut branches = 0u32;
    let mut cog = 0u32;
    if let Some(body) = body {
        collect_tokens(body, &mut bag);
        score(body, 0, src, &mut branches, &mut cog);
    }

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
        in_trait_impl: ctx.in_trait_impl,
        is_public: has_visibility(node),
        in_test_module: ctx.in_test,
        self_field_access,
        other_field_access,
    }
}

/// `pub`/`pub(crate)` 等可见性修饰符在语法树里是 `visibility_modifier` 子节点。
fn has_visibility(node: Node<'_>) -> bool {
    (0..node.child_count())
        .filter_map(|i| node.child(i))
        .any(|child| child.kind() == "visibility_modifier")
}

fn params_of(node: Node<'_>) -> u32 {
    let Some(params) = node.child_by_field_name("parameters") else {
        return 0;
    };
    let mut count = 0;
    for i in 0..params.named_child_count() as u32 {
        if let Some(child) = params.named_child(i) {
            if child.kind() != "self_parameter" {
                count += 1;
            }
        }
    }
    count
}

fn type_from(node: Node<'_>, module_id: &str, src: &str) -> Type {
    let name = node
        .child_by_field_name("name")
        .map(|n| text(n, src).to_string())
        .unwrap_or_else(|| "<anon>".to_string());

    let mut fields = 0u32;
    let mut methods = 0u32;
    for i in 0..node.named_child_count() as u32 {
        let Some(child) = node.named_child(i) else {
            continue;
        };
        match child.kind() {
            "field_declaration_list" => {
                for j in 0..child.named_child_count() as u32 {
                    if let Some(f) = child.named_child(j) {
                        if f.kind() == "field_declaration" {
                            fields += 1;
                        }
                    }
                }
            }
            "declaration_list" => {
                for j in 0..child.named_child_count() as u32 {
                    if let Some(m) = child.named_child(j) {
                        if m.kind() == "function_item" || m.kind() == "function_signature_item" {
                            methods += 1;
                        }
                    }
                }
            }
            _ => {}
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

fn refer_from(node: Node<'_>, module_id: &str, src: &str) -> Option<Refer> {
    let argument = node.child_by_field_name("argument")?;
    let raw = text(argument, src);
    let target = raw
        .trim_start_matches("use ")
        .trim_start_matches("crate::")
        .trim_start_matches("self::")
        .trim_start_matches("super::")
        .split("::")
        .next()
        .unwrap_or("")
        .trim()
        .to_string();
    if target.is_empty() {
        return None;
    }
    Some(Refer {
        from_module: module_id.to_string(),
        to_module: target,
        name: raw.to_string(),
        resolved: true,
    })
}

fn collect_tokens<'t>(node: Node<'t>, out: &mut Vec<&'t str>) {
    let mut cursor = node.walk();
    'outer: loop {
        let current = cursor.node();
        let mut descend = true;
        match normalize_leaf(current.kind()) {
            // 字面量的内部（`"` + `string_content`）没有信息量，整棵子树压成一个 LIT。
            LeafToken::Lit => {
                out.push("LIT");
                descend = false;
            }
            LeafToken::Drop => descend = false,
            LeafToken::Id => {
                if current.child_count() == 0 {
                    out.push("ID");
                }
            }
            LeafToken::Keep(kind) => {
                if current.child_count() == 0 {
                    out.push(kind);
                }
            }
        }
        if descend && cursor.goto_first_child() {
            continue;
        }
        loop {
            if cursor.goto_next_sibling() {
                continue 'outer;
            }
            if !cursor.goto_parent() {
                return;
            }
        }
    }
}

fn score(node: Node<'_>, depth: u32, src: &str, branches: &mut u32, cog: &mut u32) {
    for i in 0..node.named_child_count() as u32 {
        let Some(child) = node.named_child(i) else {
            continue;
        };
        let kind = child.kind();
        let is_branch = BRANCH_KINDS.contains(&kind) || is_boolean_op(child, src);
        let nests = NESTING_KINDS.contains(&kind);

        if is_branch {
            *branches += 1;
        }
        if nests {
            *cog += 1 + depth;
        }
        score(
            child,
            if nests { depth + 1 } else { depth },
            src,
            branches,
            cog,
        );
    }
}

fn is_boolean_op(node: Node<'_>, src: &str) -> bool {
    if node.kind() != "binary_expression" {
        return false;
    }
    let op = node
        .child_by_field_name("operator")
        .map(|o| text(o, src))
        .unwrap_or("");
    op == "&&" || op == "||"
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"
fn plain(a: i32, b: i32) -> i32 {
    a + b
}

fn with_loop(xs: &[i32]) -> i32 {
    let mut total = 0;
    for x in xs {
        if *x > 0 {
            total += *x;
        }
    }
    total
}

fn no_args() {
    let s = "hello";
    let _ = s;
}

struct Point {
    x: i32,
    y: i32,
}

trait Shape {
    fn area(&self) -> f64;
    fn name(&self) -> &'static str;
}

use crate::geometry::Point2;
"#;

    fn parse_sample() -> FileFacts {
        let mut parser = tree_sitter::Parser::new();
        parser
            .set_language(&tree_sitter_rust::LANGUAGE.into())
            .expect("rust grammar");
        let tree = parser.parse(SAMPLE, None).expect("parse");
        assert!(
            !tree.root_node().has_error(),
            "sample must be syntactically valid"
        );
        extract("demo", SAMPLE, &tree)
    }

    #[test]
    fn extracts_every_function_with_parameter_counts() {
        let facts = parse_sample();
        let names: Vec<&str> = facts.funcs.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, vec!["plain", "with_loop", "no_args", "area", "name"]);

        let plain = &facts.funcs[0];
        assert_eq!(plain.params, 2);
        assert_eq!(plain.start, 2);
        assert_eq!(plain.end, 4);

        assert_eq!(facts.funcs[2].params, 0);
    }

    #[test]
    fn counts_branches_and_nesting() {
        let facts = parse_sample();
        let with_loop = &facts.funcs[1];
        // for_expression + if_expression
        assert_eq!(with_loop.branches, 2);
        // for 在深度 0（+1），if 在深度 1（+2）
        assert_eq!(with_loop.cog_complexity, 3);
    }

    #[test]
    fn token_stream_drops_comments_and_collapses_identifiers() {
        let facts = parse_sample();
        let no_args = &facts.funcs[2];
        assert!(no_args.tokens > 0);
        assert_eq!(no_args.tokens as usize, no_args.token_bag.len());
        assert!(no_args.token_bag.iter().any(|t| t == "ID"));
        assert!(no_args.token_bag.iter().any(|t| t == "LIT"));
        assert!(!no_args.token_bag.iter().any(|t| t.contains("comment")));
    }

    #[test]
    fn visibility_and_trait_impl_flags_are_filled() {
        let src = r#"
impl Shape for Circle {
    fn area(&self) -> f64 { 1.0 }
}

pub fn exported() {}

fn private() {}
"#;
        let mut parser = tree_sitter::Parser::new();
        parser
            .set_language(&tree_sitter_rust::LANGUAGE.into())
            .expect("grammar");
        let tree = parser.parse(src, None).expect("parse");
        let facts = extract("demo", src, &tree);

        let area = facts.funcs.iter().find(|f| f.name == "area").expect("area");
        assert!(area.in_trait_impl, "trait impl 里的方法应标记");
        assert!(!area.is_public, "trait 方法没有 visibility_modifier");

        let exported = facts
            .funcs
            .iter()
            .find(|f| f.name == "exported")
            .expect("exported");
        assert!(exported.is_public);
        assert!(!exported.in_trait_impl);

        let private = facts
            .funcs
            .iter()
            .find(|f| f.name == "private")
            .expect("private");
        assert!(!private.is_public && !private.in_trait_impl);
    }

    #[test]
    fn struct_fields_and_trait_methods_are_counted() {
        let facts = parse_sample();
        let point = facts
            .tys
            .iter()
            .find(|t| t.name == "Point")
            .expect("struct");
        assert_eq!(point.fields, 2);
        let shape = facts.tys.iter().find(|t| t.name == "Shape").expect("trait");
        assert_eq!(shape.methods, 2);
    }

    #[test]
    fn use_declaration_becomes_a_resolved_refer() {
        let facts = parse_sample();
        let refer = facts
            .refers
            .iter()
            .find(|r| r.name.contains("geometry"))
            .expect("refer");
        assert_eq!(refer.from_module, "demo");
        assert_eq!(refer.to_module, "geometry");
        assert!(refer.resolved);
    }

    fn parse_src(src: &str) -> FileFacts {
        let mut parser = tree_sitter::Parser::new();
        parser
            .set_language(&tree_sitter_rust::LANGUAGE.into())
            .expect("grammar");
        let tree = parser.parse(src, None).expect("parse");
        extract("demo", src, &tree)
    }

    #[test]
    fn cfg_test_modules_are_marked_and_production_is_not() {
        let src = r#"
fn production() {}

#[cfg(test)]
mod tests {
    fn helper() {}
    mod inner {
        fn deep() {}
    }
}

fn after_tests() {}
"#;
        let facts = parse_src(src);
        let by_name = |name: &str| facts.funcs.iter().find(|f| f.name == name).expect(name);
        assert!(!by_name("production").in_test_module);
        assert!(by_name("helper").in_test_module, "测试模块内函数应标记");
        assert!(by_name("deep").in_test_module, "嵌套 mod 也应继承标记");
        assert!(
            !by_name("after_tests").in_test_module,
            "属性只作用于下一个 item"
        );
    }

    #[test]
    fn field_access_is_split_between_self_and_others() {
        let src = r#"
struct S { total: i64 }

impl S {
    fn bump(&mut self, other: &S) {
        self.total += 1;
        let _ = self.total;
        let _ = other.amount;
        let local = other;
        let _ = local.amount;
    }
}
"#;
        let facts = parse_src(src);
        let bump = facts.funcs.iter().find(|f| f.name == "bump").expect("bump");
        assert_eq!(bump.self_field_access, 2, "self.total 两次");
        assert_eq!(
            bump.other_field_access, 1,
            "只有参数 other.amount；local 是局部变量不计"
        );
    }

    #[test]
    fn macro_arguments_are_collected_as_call_names() {
        let src = r#"
fn helper() -> u8 { 1 }

fn run() {
    let _ = format!("{}-{}", helper(), 2);
    assert_eq!(helper(), 1);
}
"#;
        let mut parser = tree_sitter::Parser::new();
        parser
            .set_language(&tree_sitter_rust::LANGUAGE.into())
            .expect("grammar");
        let tree = parser.parse(src, None).expect("parse");
        let calls = super::super::collect_macro_idents(
            tree.root_node(),
            src,
            "demo",
            &["macro_invocation"],
        );
        assert!(
            calls.iter().any(|c| c.name == "helper"),
            "宏实参里的 helper 应被收集：{:?}",
            calls
        );
    }
}
