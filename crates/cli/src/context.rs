//! 可选的工程上下文。只解析编译参数，绝不执行数据库中的命令。
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

use code_analy_core::{facts::Lang, report::History, scan::ScanResult, symbols::SearchPaths};
use code_analy_lang::parser::module_id_of;

#[derive(serde::Deserialize)]
struct Entry {
    file: PathBuf,
    directory: PathBuf,
    arguments: Option<Vec<String>>,
    command: Option<String>,
}

fn relative(root: &Path, path: PathBuf) -> Option<String> {
    let full = path.canonicalize().ok()?;
    full.strip_prefix(root).ok()?;
    Some(module_id_of(root, &full))
}

pub fn database(root: &Path, db: &Path, scan: &mut ScanResult) -> Result<SearchPaths, String> {
    let root = root.canonicalize().map_err(|e| e.to_string())?;
    let entries: Vec<Entry> = serde_json::from_reader(
        std::fs::File::open(db).map_err(|e| format!("{}: {e}", db.display()))?,
    )
    .map_err(|e| e.to_string())?;
    let mut paths = SearchPaths::default();
    let mut languages = BTreeMap::new();
    for entry in entries {
        let base = db.parent().unwrap_or(Path::new(".")).join(&entry.directory);
        let Some(file) = relative(&root, base.join(&entry.file)) else {
            continue;
        };
        if paths.includes.contains_key(&file) {
            continue;
        }
        let args = entry
            .arguments
            .or_else(|| shlex::split(entry.command.as_deref()?))
            .ok_or_else(|| format!("invalid compile command for {file}"))?;
        let mut dirs = code_analy_core::symbols::Includes::default();
        let mut args = args.iter().map(String::as_str).peekable();
        while let Some(flag) = args.next() {
            if let Some(x) = flag.strip_prefix("-x") {
                let kind = match if x.is_empty() {
                    args.next().unwrap_or("")
                } else {
                    x
                } {
                    "c" | "c-header" => Lang::C,
                    "c++" | "c++-header" => Lang::Cpp,
                    _ => continue,
                };
                languages.insert(file.clone(), kind);
                continue;
            }
            if let Some(tail) = ["-I", "-iquote", "-isystem", "/I"]
                .iter()
                .find_map(|p| flag.strip_prefix(p))
            {
                let arg = if tail.is_empty() {
                    args.next()
                        .ok_or_else(|| format!("missing include path for {file}"))?
                } else {
                    tail
                };
                if let Some(dir) = relative(&root, base.join(arg)) {
                    match flag {
                        _ if flag.starts_with("-iquote") => dirs.quote.push(dir),
                        _ if flag.starts_with("-isystem") => dirs.system.push(dir),
                        _ => dirs.common.push(dir),
                    }
                }
            }
        }
        paths.includes.insert(file, dirs);
    }
    for file in &mut scan.files {
        if !matches!(file.lang, Lang::C | Lang::Cpp) {
            continue;
        }
        if let Some(lang) = relative(&root, file.path.clone()).and_then(|f| languages.get(&f)) {
            file.lang = *lang;
        }
    }
    scan.stats.languages.clear();
    for f in &scan.files {
        *scan
            .stats
            .languages
            .entry(f.lang.as_str().to_owned())
            .or_default() += 1;
    }
    Ok(paths)
}

pub fn history(root: &Path, scan: &ScanResult, limit: usize) -> Result<History, String> {
    let selected = scan
        .files
        .iter()
        .map(|f| module_id_of(root, &f.path))
        .collect::<BTreeSet<_>>();
    let log = Command::new("git")
        .current_dir(root)
        .args([
            "log",
            "--no-renames",
            "--no-ext-diff",
            "--format=%x00%H",
            "--name-only",
            "-z",
            "--relative",
            "-n",
            &limit.to_string(),
            "--",
            ".",
        ])
        .output()
        .map_err(|e| format!("git log: {e}"))?;
    if !log.status.success() {
        return Err(String::from_utf8_lossy(&log.stderr).to_string());
    }
    let mut result = History::default();
    let mut pairs = BTreeMap::new();
    // Git 使用 NUL 分隔路径，额外的 NUL 标记下一条提交。
    let raw = String::from_utf8_lossy(&log.stdout);
    for record in raw
        .trim_start_matches('\0')
        .split("\0\0")
        .filter(|r| !r.is_empty())
    {
        result.commits += 1;
        let files = record
            .split_once('\0')
            .map_or("", |(_, f)| f)
            .strip_prefix('\n')
            .unwrap_or_default()
            .split('\0')
            .filter(|f| selected.contains(*f))
            .collect::<BTreeSet<_>>();
        for file in &files {
            *result.changes.entry(file.to_string()).or_default() += 1;
        }
        if files.len() > 100 {
            result.large_commits += 1;
            continue;
        }
        for (i, a) in files.iter().enumerate() {
            for b in files.iter().skip(i + 1) {
                *pairs.entry((*a, *b)).or_default() += 1;
            }
        }
    }
    result.cochanges = pairs
        .into_iter()
        .map(|((a, b), n)| (a.into(), b.into(), n))
        .collect();
    result.cochanges.sort_by_key(|p| std::cmp::Reverse(p.2));
    Ok(result)
}

/// 仅采集常见 Cargo 清单中的包名和直接依赖，不调用 Cargo 或执行构建脚本。
pub fn index_manifests(root: &Path, scan: &ScanResult, paths: &mut SearchPaths) {
    for file in &scan.manifests {
        let Ok(src) = std::fs::read_to_string(file) else {
            continue;
        };
        let dir = module_id_of(root, file.parent().unwrap_or(root));
        let mut section = "";
        let mut package = None;
        let mut lib = None;
        let mut deps = BTreeSet::new();
        for line in src.lines().map(str::trim) {
            if line.starts_with('[') {
                section = line;
                continue;
            }
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let key = key.trim();
            if key.starts_with('#') {
                continue;
            }
            if matches!(
                section,
                "[dependencies]" | "[dev-dependencies]" | "[build-dependencies]"
            ) {
                deps.insert(
                    key.split('.')
                        .next()
                        .unwrap_or(key)
                        .trim_matches('"')
                        .replace('-', "_"),
                );
            }
            if key == "name" {
                let name = value.trim().trim_matches('"').replace('-', "_");
                match section {
                    "[package]" => package = Some(name),
                    "[lib]" => lib = Some(name),
                    _ => (),
                }
            }
        }
        if let Some(name) = lib.or(package) {
            paths
                .rust_packages
                .entry(name)
                .or_default()
                .insert(code_analy_core::symbols::join(&dir, "src"));
            paths.rust_dependencies.insert(dir, deps);
        }
    }
}
