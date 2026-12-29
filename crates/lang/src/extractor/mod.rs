//! AST → facts 的翻译：每种语言一个子模块，形状由 `FileFacts` 固定。

use code_analy_core::facts::{Func, Refer, Type};

pub mod c;
pub mod cpp;
pub mod go;
pub mod java;
pub mod js;
pub mod python;
pub mod rust;
pub mod ts;

/// 一个文件抽出的事实。
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct FileFacts {
    pub funcs: Vec<Func>,
    pub tys: Vec<Type>,
    pub refers: Vec<Refer>,
}

/// 归一化后算作字面量的叶子节点。
pub const LITERAL_KINDS: &[&str] = &[
    "integer_literal",
    "float_literal",
    "string_literal",
    "raw_string_literal",
    "char_literal",
    "boolean_literal",
];

/// 归一化后算作标识符的叶子节点（Type-2 克隆检测依赖这一步）。
pub const IDENT_KINDS: &[&str] = &[
    "identifier",
    "field_identifier",
    "type_identifier",
    "shorthand_field_identifier",
    "primitive_type",
    "self",
    "super",
    "crate",
];

/// 注释类叶子，直接丢弃。
pub const COMMENT_KINDS: &[&str] = &["line_comment", "block_comment", "doc_comment"];

/// 叶子节点的归一化结果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeafToken<'a> {
    /// 标识符类：统一成 `ID`，实现改名不变性。
    Id,
    /// 字面量：统一成 `LIT`。
    Lit,
    /// 结构 token：保留原 kind。
    Keep(&'a str),
    /// 注释：不进 token 流。
    Drop,
}

/// 把叶子节点归一化成 token 类别。
pub fn normalize_leaf(kind: &str) -> LeafToken<'_> {
    if COMMENT_KINDS.contains(&kind) {
        return LeafToken::Drop;
    }
    if IDENT_KINDS.contains(&kind) {
        return LeafToken::Id;
    }
    if LITERAL_KINDS.contains(&kind) {
        return LeafToken::Lit;
    }
    LeafToken::Keep(kind)
}

/// 先序遍历整棵语法树：先父后子，兄弟按文档顺序。
pub fn walk<'t>(root: tree_sitter::Node<'t>, visit: &mut dyn FnMut(tree_sitter::Node<'t>)) {
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        visit(node);
        // 逆序入栈，保证出栈顺序是文档顺序。
        for i in (0..node.child_count()).rev() {
            if let Some(child) = node.child(i) {
                stack.push(child);
            }
        }
    }
}

/// 节点原文；取不到时给空串，**不 panic**（`utf8_text` 只在字节非法时失败）。
pub fn text<'a>(node: tree_sitter::Node<'_>, src: &'a str) -> &'a str {
    node.utf8_text(src.as_bytes()).unwrap_or("")
}

/// 文件路径是否像测试代码。
///
/// 只看路径与文件名：目录段是 `tests`/`test`/`spec`/`__tests__`，或文件名里有一段是
/// `test`/`tests`/`spec`/`*_test`/`test_*`。这是「尽力而为」的判定，语法级判定交给各语言
/// 自己的 extractor（例如 Rust 的 `#[cfg(test)]`）。
pub fn is_test_path(path: &str) -> bool {
    let lower = path.to_ascii_lowercase().replace('\\', "/");
    let segments: Vec<&str> = lower.split('/').filter(|s| !s.is_empty()).collect();
    if segments
        .iter()
        .any(|segment| matches!(*segment, "tests" | "test" | "spec" | "__tests__"))
    {
        return true;
    }
    let file = segments.last().copied().unwrap_or("");
    file.split('.').any(|part| {
        matches!(part, "test" | "tests" | "spec")
            || part.ends_with("_test")
            || part.ends_with("_tests")
            || part.starts_with("test_")
            || part.starts_with("spec_")
    })
}

/// 收集函数参数名：`feature_envy` 只把「参数上的字段访问」算作访问他人数据。
///
/// `parameters_field` 是该语言形参列表的字段名（Rust/Go/Python/JS/Java/C 多为 `parameters`）。
pub fn collect_param_names(
    node: tree_sitter::Node<'_>,
    src: &str,
    parameters_field: &str,
) -> Vec<String> {
    let mut names = Vec::new();
    let Some(params) = node.child_by_field_name(parameters_field) else {
        return names;
    };
    walk(params, &mut |current| {
        let ident_like = matches!(
            current.kind(),
            "identifier" | "field_identifier" | "shorthand_field_identifier"
        );
        if ident_like {
            let name = text(current, src);
            if !name.is_empty() {
                names.push(name.to_string());
            }
        }
    });
    names.sort();
    names.dedup();
    names
}

/// 统计函数体内的字段访问：返回 `(self 访问数, 他人访问数)`。
///
/// `receiver_field` 是各语言成员访问节点里「接收者」的字段名（Rust `value`、JS `object`、
/// Python `object`、Java `object`、Go `operand`、C/C++ `argument`）；`field_kinds` 是各语言的
/// 成员访问节点名。接收者以 `self`/`this` 开头算自身字段，其余算他人——没有类型推断时，
/// 这是唯一低成本信号。
pub fn count_field_access(
    root: tree_sitter::Node<'_>,
    src: &str,
    field_kinds: &[&str],
    receiver_field: &str,
    param_receivers: &[String],
) -> (u32, u32) {
    let go_receiver = root
        .parent()
        .and_then(|p| p.child_by_field_name("receiver"))
        .and_then(|r| r.named_child(0))
        .and_then(|d| d.child_by_field_name("name"))
        .map(|id| text(id, src));
    let mut own = 0u32;
    let mut other = 0u32;
    walk(root, &mut |node| {
        if !field_kinds.contains(&node.kind()) {
            return;
        }
        let Some(receiver) = node.child_by_field_name(receiver_field) else {
            return;
        };
        let raw = text(receiver, src);
        let trimmed = raw.trim_start_matches(['&', '*', ' ']);
        let head = trimmed
            .split(|c: char| !(c.is_alphanumeric() || c == '_'))
            .next()
            .unwrap_or("");
        if head == "self" || head == "this" || Some(head) == go_receiver {
            own += 1;
        } else if param_receivers.iter().any(|p| p == head) {
            // 只有「访问了参数上的字段」才算他人数据；`args.dir` 这类局部变量不算——
            // 没有类型系统时，把任何非 self 都算成依恋会让规则退化成「有没有点号」。
            other += 1;
        }
    });
    (own, other)
}

/// 收集宏 `token_tree` 里出现的标识符：宏实参里的调用点在语法树里不是 `call_expression`，
/// 只能按「名字被提到」计。宁可漏报死代码，也不要继续把宏里用到的函数判成没人用。
pub fn collect_macro_idents(
    root: tree_sitter::Node<'_>,
    src: &str,
    module_id: &str,
    macro_kinds: &[&str],
) -> Vec<code_analy_core::facts::Call> {
    let mut calls = Vec::new();
    walk(root, &mut |node| {
        if !macro_kinds.contains(&node.kind()) {
            return;
        }
        let mut stack = vec![node];
        while let Some(current) = stack.pop() {
            if current.kind() == "identifier" {
                let name = text(current, src);
                if !name.is_empty() {
                    calls.push(code_analy_core::facts::Call {
                        file: module_id.to_string(),
                        name: name.to_string(),
                        ..Default::default()
                    });
                }
            }
            for i in (0..current.child_count()).rev() {
                if let Some(child) = current.child(i) {
                    stack.push(child);
                }
            }
        }
    });
    calls.sort();
    calls.dedup();
    calls
}

/// 收集调用点：`call_kinds` 由各语言给出（Rust/Go/JS/TS/C/C++ 是 `call_expression`，
/// Python 是 `call`，Java 是 `method_invocation`）。
///
/// 收集调用位置、接收者、参数个数和最内层函数位置，解析阶段再关联定义。
pub fn collect_calls(
    root: tree_sitter::Node<'_>,
    src: &str,
    module_id: &str,
    call_kinds: &[&str],
) -> Vec<code_analy_core::facts::Call> {
    let mut calls = Vec::new();
    walk(root, &mut |node| {
        if !call_kinds.contains(&node.kind()) {
            return;
        }
        let callee = node
            .child_by_field_name("function")
            .or_else(|| node.child_by_field_name("name"))
            .or_else(|| node.named_child(0));
        let Some(callee) = callee else {
            return;
        };
        let mut symbol = callee;
        let receiver = callee
            .child_by_field_name("argument")
            .or_else(|| callee.child_by_field_name("object"))
            .or_else(|| callee.child_by_field_name("value"))
            .or_else(|| node.child_by_field_name("object"))
            .map(|r| text(r, src).to_string())
            .unwrap_or_default();
        while let Some(n) = symbol
            .child_by_field_name("field")
            .or_else(|| symbol.child_by_field_name("attribute"))
            .or_else(|| symbol.child_by_field_name("property"))
            .or_else(|| symbol.child_by_field_name("name"))
            .or_else(|| symbol.child_by_field_name("function"))
        {
            symbol = n;
        }
        let name = text(symbol, src)
            .rsplit(['.', ':', '>'])
            .next()
            .unwrap_or("")
            .trim();
        if name.is_empty() || !name.chars().all(|c| c.is_alphanumeric() || c == '_') {
            return;
        }
        let mut parent = node.parent();
        let mut caller = String::new();
        while let Some(p) = parent {
            if crate::flow::function(p.kind()) {
                caller = format!("{module_id}:{}", p.start_position().row + 1);
                break;
            }
            parent = p.parent();
        }
        calls.push(code_analy_core::facts::Call {
            file: module_id.to_owned(),
            name: name.to_owned(),
            receiver,
            caller,
            line: node.start_position().row + 1,
            column: node.start_position().column + 1,
            argc: node
                .child_by_field_name("arguments")
                .map(|a| a.named_child_count()),
            target: None,
        });
    });
    calls.sort();
    calls.dedup();
    calls
}

/// 收集归一化后的 token 流：标识符 → `ID`、字面量 → `LIT`、注释丢弃、结构 token 保留。
///
/// `extra_literals` / `extra_comments` 用来补各语言自己的口径：`LITERAL_KINDS`、
/// `IDENT_KINDS`、`COMMENT_KINDS` 是 Rust 的既有名单，不在这里改——
/// 例如 Go/Python/JS/C/C++ 的注释节点统一叫 `comment`，不在 `COMMENT_KINDS` 里，
/// 不补上就会当成结构 token 混进 token 流；字面量同理（`int_literal`、`number` 等）。
pub fn collect_tokens_with<'t>(
    node: tree_sitter::Node<'t>,
    extra_literals: &[&str],
    extra_comments: &[&str],
    out: &mut Vec<&'t str>,
) {
    let mut cursor = node.walk();
    'outer: loop {
        let current = cursor.node();
        let mut descend = true;
        let kind = current.kind();
        let mut leaf = normalize_leaf(kind);
        if matches!(leaf, LeafToken::Keep(_)) {
            if extra_comments.contains(&kind) {
                leaf = LeafToken::Drop;
            } else if extra_literals.contains(&kind) {
                leaf = LeafToken::Lit;
            }
        }
        match leaf {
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
            LeafToken::Keep(token) => {
                if current.child_count() == 0 {
                    out.push(token);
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

/// 统计分支数与认知复杂度，规则与 `rust.rs` 一致：
/// 命中 `branch_kinds` 记一个分支，`&&`/`||` 也算一个分支；
/// 命中 `nesting_kinds` 额外按 `1 + 当前深度` 记认知复杂度并让子节点深度 +1。
pub fn score_complexity<'t>(
    node: tree_sitter::Node<'t>,
    src: &str,
    depth: u32,
    branch_kinds: &[&str],
    nesting_kinds: &[&str],
    branches: &mut u32,
    cog: &mut u32,
) {
    for i in 0..node.named_child_count() as u32 {
        let Some(child) = node.named_child(i) else {
            continue;
        };
        let kind = child.kind();
        let is_branch = branch_kinds.contains(&kind) || is_logical_op(child, src);
        let nests = nesting_kinds.contains(&kind);

        if is_branch {
            *branches += 1;
        }
        if nests {
            *cog += 1 + depth;
        }
        score_complexity(
            child,
            src,
            if nests { depth + 1 } else { depth },
            branch_kinds,
            nesting_kinds,
            branches,
            cog,
        );
    }
}

/// 数参数：`field` 子节点里的 named children，跳过 `skip` 中的 kind。
///
/// 与 `rust.rs` 的 `params_of` 同口径（数参数节点、不数名字）：各语言拿它处理
/// `parameters`/`parameter_list`/`formal_parameters` 之间的差异只在于 `skip` 名单。
pub fn count_params(node: tree_sitter::Node<'_>, field: &str, skip: &[&str]) -> u32 {
    let Some(list) = node.child_by_field_name(field) else {
        return 0;
    };
    let mut count = 0;
    for i in 0..list.named_child_count() as u32 {
        if let Some(child) = list.named_child(i) {
            if !skip.contains(&child.kind()) {
                count += 1;
            }
        }
    }
    count
}

/// 把符号表产出的导入边投影成引用。
///
/// `resolved` 一律给 `false`：真正的判定在 `core::symbols::resolve`，这里不替它猜。
pub fn refers_from_imports(edges: Vec<code_analy_core::symbols::ImportEdge>) -> Vec<Refer> {
    edges
        .into_iter()
        .map(|edge| Refer {
            alias: edge.alias,
            status: String::new(),
            from_module: edge.from_module,
            to_module: edge.to_module,
            name: edge.name,
            resolved: false,
        })
        .collect()
}

/// `&&` / `||` 记一个分支（各语言的二元表达式 kind 都是 `binary_expression`）。
fn is_logical_op(node: tree_sitter::Node<'_>, src: &str) -> bool {
    if node.kind() != "binary_expression" {
        return false;
    }
    let operator = node
        .child_by_field_name("operator")
        .map(|o| text(o, src))
        .unwrap_or("");
    operator == "&&" || operator == "||"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifiers_and_literals_are_collapsed() {
        assert_eq!(normalize_leaf("identifier"), LeafToken::Id);
        assert_eq!(normalize_leaf("field_identifier"), LeafToken::Id);
        assert_eq!(normalize_leaf("integer_literal"), LeafToken::Lit);
        assert_eq!(normalize_leaf("string_literal"), LeafToken::Lit);
    }

    #[test]
    fn comments_are_dropped_and_structure_is_kept() {
        assert_eq!(normalize_leaf("line_comment"), LeafToken::Drop);
        assert_eq!(normalize_leaf("block_comment"), LeafToken::Drop);
        assert_eq!(
            normalize_leaf("let_declaration"),
            LeafToken::Keep("let_declaration")
        );
        assert_eq!(normalize_leaf("+="), LeafToken::Keep("+="));
    }
}

#[cfg(test)]
mod helper_tests {
    use super::*;

    #[test]
    fn test_paths_are_recognised() {
        assert!(is_test_path("tests/a.rs"));
        assert!(is_test_path("crates/core/tests/integration"));
        assert!(is_test_path("a_test.rs"));
        assert!(is_test_path("test_settings.py"));
        assert!(is_test_path("report.spec.ts"));
        assert!(is_test_path("pkg/__tests__/x"));
        assert!(!is_test_path("crates/core/src/settings"));
        assert!(!is_test_path("src/testing_utils"));
        assert!(!is_test_path(""));
    }
}
