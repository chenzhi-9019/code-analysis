//! 解析调度：grammar 注册、ABI 自检、按 `worker_num` 并行抽取 facts。

use std::path::Path;

use code_analy_core::facts::{Facts, Lang};
use code_analy_core::scan::FileEntry;
use code_analy_core::symbols::{Def, ImportEdge};

use crate::extractor::{self, FileFacts};
use crate::symbols;

/// 解析统计。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ParseStats {
    /// 语法树带错误（`has_error()`）或解析返回 `None` 的文件数。
    pub parse_errors: usize,
    /// 当前版本尚未实现 extractor 的语言的文件数。
    pub unsupported: usize,
    /// 读取失败的文件数。
    pub read_errors: usize,
}

/// 该语言的 grammar；尚未接入时返回 `None`。
pub fn grammar(lang: Lang) -> Option<tree_sitter::Language> {
    let language = match lang {
        Lang::Rust => tree_sitter_rust::LANGUAGE.into(),
        Lang::Go => tree_sitter_go::LANGUAGE.into(),
        Lang::Python => tree_sitter_python::LANGUAGE.into(),
        Lang::Java => tree_sitter_java::LANGUAGE.into(),
        Lang::Js => tree_sitter_javascript::LANGUAGE.into(),
        Lang::Ts => tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(),
        Lang::C => tree_sitter_c::LANGUAGE.into(),
        Lang::Cpp => tree_sitter_cpp::LANGUAGE.into(),
    };
    Some(language)
}

/// grammar 的 ABI 版本，用于启动自检（超出行支持区间时 `set_language` 会失败）。
pub fn abi_version(lang: Lang) -> Option<usize> {
    grammar(lang).map(|l| l.abi_version())
}

/// 由文件路径推出模块 id：相对扫描根、去掉扩展名、用 `/` 分隔。
pub fn module_id_of(root: &Path, path: &Path) -> String {
    let rel = path.strip_prefix(root).unwrap_or(path);
    let without_ext = rel.with_extension("");
    without_ext
        .components()
        .map(|c| c.as_os_str().to_string_lossy().to_string())
        .collect::<Vec<_>>()
        .join("/")
}

/// 一次并行解析的全部产出。
#[derive(Debug, Clone, Default)]
pub struct ExtractOutput {
    pub facts: Facts,
    pub stats: ParseStats,
    pub imports: Vec<ImportEdge>,
    pub defs: Vec<Def>,
}

/// 并行解析全部文件，返回排序后的 facts、符号表输入与统计。
///
/// 单个文件的失败只记入统计，不中断整体扫描。
pub fn extract_files(root: &Path, files: &[FileEntry], workers: usize) -> ExtractOutput {
    // 线程池建不起来（极端资源受限）时退化为串行，不 panic（评审建议 A7）。
    let per_file: Vec<Outcome> = match rayon::ThreadPoolBuilder::new()
        .num_threads(workers.max(1))
        .build()
    {
        Ok(pool) => pool.install(|| {
            use rayon::prelude::*;
            files
                .par_iter()
                .map(|entry| extract_one(root, entry))
                .collect()
        }),
        Err(_) => files.iter().map(|entry| extract_one(root, entry)).collect(),
    };

    let mut out = ExtractOutput::default();
    for outcome in per_file {
        match outcome {
            Outcome::Ok(per_file) => merge(&mut out, per_file),
            Outcome::ParseError(per_file) => {
                out.stats.parse_errors += 1;
                merge(&mut out, per_file);
            }
            Outcome::Unsupported => out.stats.unsupported += 1,
            Outcome::ReadError => out.stats.read_errors += 1,
        }
    }

    out.facts.sort_keys();
    out.imports.sort();
    out.imports.dedup();
    out.defs.sort();
    out.defs.dedup();
    derive_modules(&mut out.facts);
    out
}

fn merge(out: &mut ExtractOutput, per_file: PerFile) {
    out.facts.funcs.extend(per_file.facts.funcs);
    out.facts.tys.extend(per_file.facts.tys);
    out.facts.refers.extend(per_file.facts.refers);
    out.facts.calls.extend(per_file.calls);
    out.imports.extend(per_file.imports);
    out.defs.extend(per_file.defs);
}

/// 各语言的调用表达式节点名。
fn call_kinds(lang: Lang) -> &'static [&'static str] {
    match lang {
        Lang::Java => &["method_invocation", "object_creation_expression"],
        Lang::Python => &["call"],
        _ => &["call_expression"],
    }
}

/// 从函数事实推导模块事实：模块 id = 文件级模块 id，父模块 = 上级目录。
///
/// 只做「目录层级」这一层——Rust 的 `mod`/Go 的 package 边界需要名称解析，
/// 由后续阶段补；这里保证 `Facts.modules` 不再恒为空。
fn derive_modules(facts: &mut Facts) {
    use std::collections::BTreeMap;

    let mut loc: BTreeMap<&str, u32> = BTreeMap::new();
    for func in &facts.funcs {
        if func.file.is_empty() {
            continue;
        }
        *loc.entry(func.file.as_str()).or_insert(0) += func.loc();
    }

    facts.modules = loc
        .into_iter()
        .map(|(id, loc)| code_analy_core::facts::Module {
            id: id.to_string(),
            parent: id.rsplit_once('/').map(|(parent, _)| parent.to_string()),
            loc,
            fan_in: 0,
            fan_out: 0,
        })
        .collect();
}

/// 单个文件的产出。
#[derive(Debug, Clone, Default)]
struct PerFile {
    facts: FileFacts,
    imports: Vec<ImportEdge>,
    defs: Vec<Def>,
    calls: Vec<code_analy_core::facts::Call>,
}

enum Outcome {
    Ok(PerFile),
    ParseError(PerFile),
    Unsupported,
    ReadError,
}

fn extract_one(root: &Path, entry: &FileEntry) -> Outcome {
    let lang = entry.lang;
    let Some(grammar) = grammar(lang) else {
        return Outcome::Unsupported;
    };
    let Ok(src) = std::fs::read_to_string(&entry.path) else {
        return Outcome::ReadError;
    };

    let mut parser = tree_sitter::Parser::new();
    if parser.set_language(&grammar).is_err() {
        // ABI 不兼容：视为该文件解析失败，由启动自检负责把原因讲清楚。
        return Outcome::ParseError(PerFile::default());
    }
    let Some(tree) = parser.parse(&src, None) else {
        return Outcome::ParseError(PerFile::default());
    };

    let module_id = module_id_of(root, &entry.path);
    let (facts, imports, defs) = match lang {
        Lang::Rust => (
            extractor::rust::extract(&module_id, &src, &tree),
            symbols::rust::imports(&module_id, &src, &tree),
            symbols::rust::defs(&module_id, &src, &tree),
        ),
        Lang::Go => (
            extractor::go::extract(&module_id, &src, &tree),
            symbols::go::imports(&module_id, &src, &tree),
            symbols::go::defs(&module_id, &src, &tree),
        ),
        Lang::Python => (
            extractor::python::extract(&module_id, &src, &tree),
            symbols::python::imports(&module_id, &src, &tree),
            symbols::python::defs(&module_id, &src, &tree),
        ),
        Lang::Java => (
            extractor::java::extract(&module_id, &src, &tree),
            symbols::java::imports(&module_id, &src, &tree),
            symbols::java::defs(&module_id, &src, &tree),
        ),
        Lang::Js => (
            extractor::js::extract(&module_id, &src, &tree),
            symbols::js::imports(&module_id, &src, &tree),
            symbols::js::defs(&module_id, &src, &tree),
        ),
        Lang::Ts => (
            extractor::ts::extract(&module_id, &src, &tree),
            symbols::ts::imports(&module_id, &src, &tree),
            symbols::ts::defs(&module_id, &src, &tree),
        ),
        Lang::C => (
            extractor::c::extract(&module_id, &src, &tree),
            symbols::c::imports(&module_id, &src, &tree),
            symbols::c::defs(&module_id, &src, &tree),
        ),
        Lang::Cpp => (
            extractor::cpp::extract(&module_id, &src, &tree),
            symbols::cpp::imports(&module_id, &src, &tree),
            symbols::cpp::defs(&module_id, &src, &tree),
        ),
    };

    let per_file = PerFile {
        facts,
        imports,
        defs,
        calls: {
            let mut calls =
                extractor::collect_calls(tree.root_node(), &src, &module_id, call_kinds(lang));
            // 宏实参里的调用点在语法树里不是 `call_expression`，按「名字被提到」补进来
            // （评审轮定位的 14 条误报来源）。
            if matches!(lang, Lang::Rust) {
                calls.extend(extractor::collect_macro_idents(
                    tree.root_node(),
                    &src,
                    &module_id,
                    &["macro_invocation"],
                ));
                calls.sort();
                calls.dedup();
            }
            calls
        },
    };
    if tree.root_node().has_error() {
        Outcome::ParseError(per_file)
    } else {
        Outcome::Ok(per_file)
    }
}

/// 启动自检：返回每个已接入语言的 `(语言, ABI 版本)`。
pub fn abi_selfcheck() -> Vec<(Lang, usize)> {
    Lang::all()
        .iter()
        .filter_map(|lang| abi_version(*lang).map(|abi| (*lang, abi)))
        .collect()
}

/// 供 CLI 打印用的路径集合（保持确定顺序）。
pub fn supported_languages() -> Vec<Lang> {
    Lang::all()
        .iter()
        .copied()
        .filter(|lang| grammar(*lang).is_some())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    fn temp_dir(tag: &str) -> PathBuf {
        let mut dir = std::env::temp_dir();
        dir.push(format!(
            "code-analy-parse-{}-{}-{:?}",
            tag,
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock")
                .as_nanos()
        ));
        fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    fn write(dir: &Path, rel: &str, body: &str) {
        let path = dir.join(rel);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("create parent");
        }
        fs::write(&path, body).expect("write file");
    }

    #[test]
    fn module_id_is_relative_and_extensionless() {
        let root = Path::new("/proj");
        assert_eq!(module_id_of(root, Path::new("/proj/src/lib.rs")), "src/lib");
    }

    #[test]
    fn rust_grammar_is_wired_and_abi_is_visible() {
        assert!(grammar(Lang::Rust).is_some());
        let abi = abi_version(Lang::Rust).expect("abi");
        assert!(abi >= 13, "unexpected ABI {abi}");
        // 八种语言全部接入后，自检应覆盖 Lang::all()。
        assert_eq!(abi_selfcheck().len(), Lang::all().len());
        assert_eq!(supported_languages().len(), Lang::all().len());
    }

    #[test]
    fn extraction_is_deterministic_across_worker_counts() {
        let dir = temp_dir("determinism");
        write(&dir, "a.rs", "fn a(x: i32) -> i32 { x + 1 }\n");
        write(&dir, "b.rs", "fn b() { let _y = 2; }\n");

        let files = code_analy_core::scan::scan_dir(&dir).expect("scan").files;
        let one = extract_files(&dir, &files, 1);
        let four = extract_files(&dir, &files, 4);

        assert_eq!(one.facts, four.facts);
        assert_eq!(one.stats, four.stats);
        assert_eq!(one.imports, four.imports);
        assert_eq!(one.defs, four.defs);
        assert_eq!(one.facts.funcs.len(), 2);
        assert_eq!(one.stats.parse_errors, 0);
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn syntax_errors_are_counted_but_do_not_abort_the_scan() {
        let dir = temp_dir("broken");
        write(&dir, "ok.rs", "fn ok() {}\n");
        write(&dir, "broken.rs", "fn broken( {\n");

        let files = code_analy_core::scan::scan_dir(&dir).expect("scan").files;
        let out = extract_files(&dir, &files, 2);

        assert_eq!(out.stats.parse_errors, 1);
        assert!(out.facts.funcs.iter().any(|f| f.name == "ok"));
        fs::remove_dir_all(&dir).ok();
    }
}
