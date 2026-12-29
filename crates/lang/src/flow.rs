//! 结构化语句的函数内控制流与局部定义到达分析。
//! 只建模顺序、条件、显式退出及循环。未知复杂语句作为一个不透明节点。
use crate::extractor::{text, walk};
use code_analy_core::facts::{Block, Flow, Func};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use tree_sitter::Node;

fn named(node: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    (0..node.named_child_count() as u32).filter_map(move |i| node.named_child(i))
}
fn ident(node: Node<'_>) -> Option<Node<'_>> {
    if matches!(
        node.kind(),
        "identifier" | "field_identifier" | "shorthand_property_identifier_pattern"
    ) {
        return Some(node);
    }
    for key in ["name", "pattern", "declarator", "parameter", "left"] {
        if let Some(n) = node.child_by_field_name(key) {
            return ident(n);
        }
    }
    named(node).find(|n| n.kind() == "identifier")
}
fn signature(mut n: Node<'_>) -> Option<Node<'_>> {
    loop {
        if let Some(l) = n.child_by_field_name("parameters") {
            return Some(l);
        }
        n = n.child_by_field_name("declarator")?;
    }
}
fn parameters(node: Node<'_>, src: &str) -> Vec<String> {
    let mut params = Vec::new();
    if let Some(list) = signature(node) {
        for item in named(list) {
            let ty = item
                .child_by_field_name("type")
                .map(|v| text(v, src))
                .unwrap_or("");
            let ids = if item.kind() == "parameter_declaration"
                && item.child_by_field_name("declarator").is_none()
            {
                named(item).filter(|v| v.kind() == "identifier").collect()
            } else {
                ident(item).into_iter().collect::<Vec<_>>()
            };
            for id in ids {
                let name = text(id, src);
                if matches!(name, "self" | "this" | "cls" | "_") {
                    continue;
                }
                params.push(if ty.is_empty() {
                    name.to_string()
                } else {
                    format!("{name}:{ty}")
                });
            }
        }
    }
    params
}

pub fn function(kind: &str) -> bool {
    matches!(
        kind,
        "function_item"
            | "function_signature_item"
            | "function_definition"
            | "function_declaration"
            | "function_expression"
            | "arrow_function"
            | "generator_function"
            | "generator_function_declaration"
            | "method_declaration"
            | "constructor_declaration"
            | "method_definition"
    )
}
pub fn enrich(root: Node<'_>, src: &str, funcs: &mut [Func], include_flow: bool) -> Vec<Flow> {
    let mut spans: BTreeMap<_, VecDeque<usize>> = BTreeMap::new();
    for (i, f) in funcs.iter().enumerate() {
        spans.entry((f.start, f.end)).or_default().push_back(i)
    }
    let mut comments = BTreeSet::new();
    let mut code = BTreeSet::new();
    let blanks = src
        .lines()
        .enumerate()
        .filter_map(|(n, s)| s.trim().is_empty().then_some(n + 1))
        .collect::<BTreeSet<_>>();
    let mut callbacks = BTreeSet::new();
    let mut flows = vec![];
    walk(root, &mut |n| {
        if matches!(
            n.kind(),
            "comment" | "line_comment" | "block_comment" | "doc_comment"
        ) {
            let last = n.end_position();
            comments.extend(n.start_position().row + 1..=last.row + usize::from(last.column > 0));
        } else if n.child_count() == 0 && !n.is_extra() && n.end_byte() > n.start_byte() {
            // 同一物理行可以同时包含代码和行尾注释。
            let end = n.end_position();
            code.extend(n.start_position().row + 1..=end.row + usize::from(end.column > 0));
        }
        if n.kind() == "argument_list" {
            for arg in named(n).filter(|a| a.kind() == "identifier") {
                callbacks.insert(text(arg, src));
            }
        }
        if !function(n.kind()) {
            return;
        }
        let key = (n.start_position().row + 1, n.end_position().row + 1);
        let Some(i) = spans.get_mut(&key).and_then(|v| v.pop_front()) else {
            return;
        };
        let f = &mut funcs[i];
        let mut parts = vec![f.name.clone()];
        let mut parent = n.parent();
        while let Some(p) = parent {
            if matches!(
                p.kind(),
                "class_specifier"
                    | "class_definition"
                    | "class_declaration"
                    | "struct_specifier"
                    | "impl_item"
                    | "namespace_definition"
                    | "mod_item"
                    | "trait_item"
            ) {
                if let Some(name) = p
                    .child_by_field_name("name")
                    .or_else(|| p.child_by_field_name("type"))
                {
                    parts.push(text(name, src).to_owned());
                }
            }
            if p.kind() == "export_statement" {
                f.is_public = true;
            }
            parent = p.parent();
        }
        if matches!(n.kind(), "function_declaration" | "method_declaration")
            && f.file.ends_with(".go")
            && f.name.starts_with(char::is_uppercase)
        {
            f.is_public = true
        }
        if named(n).any(|m| {
            m.kind() == "modifiers"
                && text(m, src)
                    .split_whitespace()
                    .any(|s| matches!(s, "public" | "protected"))
        }) {
            f.is_public = true
        }
        parts.reverse();
        f.qualified = parts.join("::");
        f.parameters = parameters(n, src);
        if include_flow {
            if let Some(body) = n.child_by_field_name("body") {
                let mut flow = Flow {
                    function: format!("{}:{}:{}", f.file, f.start, f.qualified),
                    ..Default::default()
                };
                flow.entry = build(body, src, None, None, None, &mut flow.blocks);
                reaching(&mut flow);
                flows.push(flow);
            }
        }
    });
    for f in funcs {
        f.passed_as_argument = callbacks.contains(f.name.as_str());
        f.comment_lines = comments.range(f.start..=f.end).count() as u32;
        f.blank_lines = blanks.range(f.start..=f.end).count() as u32;
        f.code_lines = code
            .range(f.start..=f.end)
            .filter(|n| !blanks.contains(n))
            .count() as u32;
    }
    flows
}

fn block(n: Node<'_>, src: &str) -> Block {
    let mut names = BTreeSet::new();
    let mut definitions = BTreeSet::new();
    let mut writes = BTreeSet::new();
    walk(n, &mut |x| {
        let field = match x.kind() {
            "assignment"
            | "assignment_expression"
            | "short_var_declaration"
            | "augmented_assignment" => "left",
            "init_declarator" => "declarator",
            "let_declaration" => "pattern",
            "variable_declarator" | "var_spec" if x.child_by_field_name("value").is_some() => {
                "name"
            }
            _ => "",
        };
        if !field.is_empty() {
            if let Some(id) = x
                .child_by_field_name(field)
                .filter(|p| p.kind() == "identifier")
            {
                definitions.insert(text(id, src).to_owned());
                if !text(x, src).contains("+=")
                    && !text(x, src).contains("-=")
                    && x.kind() != "augmented_assignment"
                {
                    writes.insert(id.id());
                }
            }
        }
        if x.kind() == "identifier"
            && !writes.contains(&x.id())
            && !x
                .parent()
                .is_some_and(|p| p.child_by_field_name("attribute") == Some(x))
        {
            names.insert(text(x, src).to_owned());
        }
    });
    let returned_args = n
        .named_child(0)
        .filter(|v| matches!(v.kind(), "call" | "call_expression" | "method_invocation"))
        .and_then(|v| v.child_by_field_name("arguments"))
        .map(|args| named(args).map(|a| text(a, src).to_owned()).collect());
    Block {
        returned_args,
        byte_range: (n.start_position().row == n.end_position().row)
            .then_some([n.start_position().column, n.end_position().column]),
        line: n.start_position().row + 1,
        kind: n.kind().to_string(),
        defines: definitions.into_iter().collect(),
        uses: names.into_iter().collect(),
        ..Default::default()
    }
}
fn build(
    n: Node<'_>,
    src: &str,
    next: Option<usize>,
    brk: Option<usize>,
    cont: Option<usize>,
    blocks: &mut Vec<Block>,
) -> Option<usize> {
    if n.kind() == "expression_statement" {
        if let Some(child) = n.named_child(0).filter(|v| {
            matches!(
                v.kind(),
                "if_expression"
                    | "for_expression"
                    | "loop_expression"
                    | "while_expression"
                    | "return_expression"
                    | "break_expression"
                    | "continue_expression"
            )
        }) {
            return build(child, src, next, brk, cont, blocks);
        }
    }
    match n.kind() {
        "block" | "compound_statement" | "statement_block" | "statement_list" | "else_clause" => {
            let mut tail = next;
            for i in (0..n.named_child_count() as u32).rev() {
                if let Some(child) = n.named_child(i) {
                    tail = build(child, src, tail, brk, cont, blocks);
                }
            }
            return tail;
        }
        "comment" | "line_comment" | "block_comment" => return next,
        _ => (),
    }
    let i = blocks.len();
    let mut b = if let Some(cond) = n
        .child_by_field_name("condition")
        .or_else(|| match n.kind() {
            "for_statement" | "for_in_statement" => n.child_by_field_name("right"),
            "for_expression" => n.child_by_field_name("value"),
            _ => None,
        }) {
        block(cond, src)
    } else if matches!(
        n.kind(),
        "loop_expression"
            | "for_expression"
            | "for_statement"
            | "for_in_statement"
            | "for_range_loop"
    ) {
        Block::default()
    } else {
        block(n, src)
    };
    b.kind = n.kind().into();
    if b.line == 0 {
        b.line = n.start_position().row + 1;
    }
    blocks.push(b);
    let mut successors = Vec::new();
    match n.kind() {
        "if_statement" | "if_expression" | "elif_clause" => {
            for side in ["consequence", "alternative"] {
                successors.extend(
                    n.child_by_field_name(side)
                        .map_or(next, |sub| build(sub, src, next, brk, cont, blocks)),
                );
            }
        }
        "for_statement" | "while_statement" | "for_expression" | "while_expression"
        | "for_in_statement" | "for_range_loop" | "loop_expression" => {
            if let Some(body) = n.child_by_field_name("body") {
                successors.extend(build(body, src, Some(i), next, Some(i), blocks));
            }
            if n.kind() != "loop_expression" {
                successors.extend(next)
            }
        }
        "break_statement" | "break_expression" => successors.extend(brk),
        "continue_statement" | "continue_expression" => successors.extend(cont),
        "return_statement" | "return_expression" | "throw_statement" | "raise_statement" => (),
        _ => successors.extend(next),
    }
    successors.dedup();
    blocks[i].successors = successors;
    Some(i)
}
/// 从定义向后沿可达边传播，遇见同名重定义就停止。
fn reaching(flow: &mut Flow) {
    let Some(entry) = flow.entry else { return };
    let blocks = &mut flow.blocks;
    let mut seen = BTreeSet::new();
    let mut todo = vec![entry];
    while let Some(i) = todo.pop() {
        if seen.insert(i) {
            todo.extend(&blocks[i].successors);
        }
    }
    for def in seen {
        for name in blocks[def].defines.clone() {
            let mut visited = BTreeSet::new();
            let mut stack = blocks[def].successors.clone();
            while let Some(i) = stack.pop() {
                if !visited.insert(i) {
                    continue;
                }
                let target = &mut blocks[i];
                if target.uses.contains(&name) {
                    target.reaching.entry(name.clone()).or_default().push(def);
                }
                if !target.defines.contains(&name) {
                    stack.extend(&target.successors);
                }
            }
        }
    }
}
