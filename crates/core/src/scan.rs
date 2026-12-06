//! 目录扫描与语言识别：把文件路径分派到八种语言之一，并统计跳过与未知项。

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::facts::Lang;

/// 一律跳过的目录名（构建产物与依赖）。
pub const SKIP_DIRS: &[&str] = &["target", "node_modules", "vendor", "build", "dist", ".git"];

/// 一个待解析的文件。
#[derive(Debug, Clone, PartialEq)]
pub struct FileEntry {
    pub path: PathBuf,
    pub lang: Lang,
}

/// 扫描统计。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ScanStats {
    /// 每种语言识别到的文件数。
    pub languages: BTreeMap<String, usize>,
    /// 扩展名不在八语言之内的文件数。
    pub unknown_files: usize,
    /// 因落在跳过目录里而未被扫描的文件数。
    pub skipped_files: usize,
}

/// 扫描结果。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ScanResult {
    pub files: Vec<FileEntry>,
    pub stats: ScanStats,
}

#[derive(Debug, thiserror::Error)]
pub enum ScanError {
    #[error("目录不存在或不可读: {0}")]
    Root(PathBuf),
    #[error("遍历目录失败: {0}")]
    Walk(#[from] ignore::Error),
}

/// 扩展名 → 语言。大小写不敏感；`.h` 一律归 C++。
pub fn lang_for_path(path: &Path) -> Option<Lang> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    let lang = match ext.as_str() {
        "c" => Lang::C,
        "h" | "hpp" | "hh" | "hxx" | "cc" | "cpp" | "cxx" => Lang::Cpp,
        "py" | "pyi" => Lang::Python,
        "java" => Lang::Java,
        "rs" => Lang::Rust,
        "go" => Lang::Go,
        "js" | "jsx" | "mjs" | "cjs" => Lang::Js,
        "ts" | "tsx" => Lang::Ts,
        _ => return None,
    };
    Some(lang)
}

/// 递归扫描 `root`，跳过 `SKIP_DIRS`，不跟随符号链接。
///
/// 不用 `.gitignore`（`standard_filters(false)`）：跳过规则只由 [`SKIP_DIRS`] 显式决定，
/// 这样同一个目录在任何仓库里都得到同一份结果。落在跳过目录下的文件计入
/// `stats.skipped_files`，不进入 `files`。
pub fn scan_dir(root: &Path) -> Result<ScanResult, ScanError> {
    if !root.is_dir() {
        return Err(ScanError::Root(root.to_path_buf()));
    }

    let mut result = ScanResult::default();
    let walker = ignore::WalkBuilder::new(root)
        .follow_links(false)
        .standard_filters(false)
        .build();

    for entry in walker {
        let entry = entry?;
        if !entry.file_type().map(|t| t.is_file()).unwrap_or(false) {
            continue;
        }
        let path = entry.path();
        let under_skipped_dir = path
            .strip_prefix(root)
            .ok()
            .map(|rel| {
                rel.components().any(|c| {
                    let name = c.as_os_str().to_string_lossy();
                    SKIP_DIRS.contains(&name.as_ref())
                })
            })
            .unwrap_or(false);

        if under_skipped_dir {
            result.stats.skipped_files += 1;
            continue;
        }

        match lang_for_path(path) {
            Some(lang) => {
                *result
                    .stats
                    .languages
                    .entry(lang.as_str().to_string())
                    .or_default() += 1;
                result.files.push(FileEntry {
                    path: path.to_path_buf(),
                    lang,
                });
            }
            None => result.stats.unknown_files += 1,
        }
    }

    result.files.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn temp_dir(tag: &str) -> PathBuf {
        let mut dir = std::env::temp_dir();
        dir.push(format!(
            "code-analy-scan-{}-{}-{:?}",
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

    fn write(dir: &Path, rel: &str) {
        let path = dir.join(rel);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("create parent");
        }
        fs::write(&path, "fn main() {}\n").expect("write file");
    }

    #[test]
    fn extension_mapping_is_case_insensitive_and_h_is_cpp() {
        assert_eq!(lang_for_path(Path::new("a.rs")), Some(Lang::Rust));
        assert_eq!(lang_for_path(Path::new("A.RS")), Some(Lang::Rust));
        assert_eq!(lang_for_path(Path::new("x.h")), Some(Lang::Cpp));
        assert_eq!(lang_for_path(Path::new("x.hpp")), Some(Lang::Cpp));
        assert_eq!(lang_for_path(Path::new("x.tsx")), Some(Lang::Ts));
        assert_eq!(lang_for_path(Path::new("x.jsx")), Some(Lang::Js));
        assert_eq!(lang_for_path(Path::new("x.kt")), None);
        assert_eq!(lang_for_path(Path::new("Makefile")), None);
    }

    #[test]
    fn unknown_extension_is_counted_not_listed() {
        let dir = temp_dir("unknown");
        write(&dir, "a.kt");
        write(&dir, "b.rs");

        let result = scan_dir(&dir).expect("scan");
        assert_eq!(result.files.len(), 1);
        assert_eq!(result.files[0].lang, Lang::Rust);
        assert_eq!(result.stats.unknown_files, 1);
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn build_directories_are_skipped() {
        let dir = temp_dir("skip");
        write(&dir, "target/debug/build/x.rs");
        write(&dir, "node_modules/pkg/y.js");
        write(&dir, "src/z.rs");

        let result = scan_dir(&dir).expect("scan");
        assert_eq!(result.files.len(), 1);
        assert_eq!(result.files[0].lang, Lang::Rust);
        assert_eq!(result.stats.skipped_files, 2);
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn stats_count_each_language() {
        let dir = temp_dir("stats");
        write(&dir, "a.rs");
        write(&dir, "b.rs");
        write(&dir, "c.py");
        write(&dir, "d.go");

        let result = scan_dir(&dir).expect("scan");
        assert_eq!(result.stats.languages.get("rust"), Some(&2));
        assert_eq!(result.stats.languages.get("python"), Some(&1));
        assert_eq!(result.stats.languages.get("go"), Some(&1));
        assert_eq!(result.stats.languages.get("java"), None);
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn missing_root_is_an_error() {
        let missing = std::env::temp_dir().join("code-analy-scan-does-not-exist-xyz");
        assert!(scan_dir(&missing).is_err());
    }
}
