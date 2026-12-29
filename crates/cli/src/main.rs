mod context;
use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Instant;

use clap::{Parser, ValueEnum};

use code_analy_core::metrics::Distribution;
use code_analy_core::report::SCHEMA_VERSION;
use code_analy_core::{Report, Severity, Summary};

/// 扫描一个目录，输出坏味道与架构缺陷。
#[derive(Debug, Parser)]
#[command(name = "code-analy", version, about)]
struct Cli {
    /// 要扫描的目录
    #[arg(long, value_name = "PATH")]
    dir: PathBuf,

    /// 工作线程数（默认 min(可用核数, 32)）
    #[arg(long, value_name = "N", default_value_t = default_workers())]
    worker_num: usize,

    /// 发现到该等级及以上的问题时以非零码退出
    #[arg(long, value_enum, default_value_t = FailOn::None)]
    fail_on: FailOn,

    /// 在 JSON 里附带结构事实（函数/类型/模块/引用/调用点）
    #[arg(long)]
    dump_facts: bool,
    /// 扩展结构、控制流及过度设计候选审查
    #[arg(long)]
    review: bool,
    /// JSON 架构约束，开启扩展审查
    #[arg(long)]
    policy: Option<PathBuf>,
    /// 只输出指定文件或目录下的告警；仍索引整个 --dir
    #[arg(long)]
    focus: Vec<PathBuf>,

    /// 读取 compile_commands.json 的包含路径与 -x 语言选项
    #[arg(long)]
    compile_commands: Option<PathBuf>,
    /// 用本地可信目录缓存单文件解析结果
    #[arg(long)]
    cache_dir: Option<PathBuf>,
    /// 输出函数内控制流与定义使用关系（包含 --dump-facts）
    #[arg(long)]
    flow: bool,
    /// 统计最近 N 个提交的变更与共同变更
    #[arg(long, default_value_t = 0)]
    git_history: usize,
    /// 未扫描完整时返回 2（--fail-on high/medium 自动启用）
    #[arg(long)]
    fail_on_incomplete: bool,
    /// 判定灵敏度：0.0 最松、1.0 最紧
    #[arg(
        long,
        value_name = "F",
        default_value_t = 0.5,
        allow_negative_numbers = true
    )]
    sensitivity: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum FailOn {
    None,
    High,
    Medium,
}

impl FailOn {
    fn as_str(self) -> &'static str {
        match self {
            FailOn::None => "none",
            FailOn::High => "high",
            FailOn::Medium => "medium",
        }
    }

    fn threshold(self) -> Option<Severity> {
        match self {
            FailOn::None => None,
            FailOn::High => Some(Severity::High),
            FailOn::Medium => Some(Severity::Medium),
        }
    }
}

fn default_workers() -> usize {
    std::thread::available_parallelism()
        .map(|n| n.get().min(32))
        .unwrap_or(1)
}

fn validate_sensitivity(s: f64) -> Result<f64, String> {
    if !(0.0..=1.0).contains(&s) {
        Err(format!("--sensitivity must be within 0.0..=1.0, got {s}"))
    } else {
        Ok(s)
    }
}

fn validate_workers(n: usize) -> Result<usize, String> {
    if n == 0 {
        Err("--worker-num must be at least 1".to_string())
    } else {
        Ok(n)
    }
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let workers = match validate_workers(cli.worker_num) {
        Ok(n) => n,
        Err(msg) => {
            eprintln!("error: {msg}");
            return ExitCode::from(2);
        }
    };
    if let Err(msg) = validate_sensitivity(cli.sensitivity) {
        eprintln!("error: {msg}");
        return ExitCode::from(2);
    }
    match run(&cli, workers) {
        Ok(code) => code,
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::from(2)
        }
    }
}

fn run(cli: &Cli, workers: usize) -> Result<ExitCode, String> {
    let dir = &cli.dir;
    let fail_on = cli.fail_on;
    let sensitivity = cli.sensitivity;
    let started = Instant::now();

    let abi = code_analy_lang::parser::abi_selfcheck();
    eprintln!(
        "code-analy {} | grammar abi: {:?} | fail_on={}",
        code_analy_core::VERSION,
        abi,
        fail_on.as_str()
    );

    if !dir.is_dir() {
        return Err(format!("unreadable directory: {}", dir.display()));
    }
    if let Some(cache) = &cli.cache_dir {
        std::fs::create_dir_all(cache).map_err(|e| e.to_string())?;
        if cache.canonicalize().map_err(|e| e.to_string())?
            == dir.canonicalize().map_err(|e| e.to_string())?
        {
            return Err("--cache-dir must differ from --dir".into());
        }
    }
    let mut scan = code_analy_core::scan::scan_excluding(dir, cli.cache_dir.as_deref())
        .map_err(|e| e.to_string())?;
    let mut paths = cli
        .compile_commands
        .as_ref()
        .map(|db| context::database(dir, db, &mut scan))
        .transpose()?
        .unwrap_or_default();
    context::index_manifests(dir, &scan, &mut paths);
    let history = (cli.git_history > 0)
        .then(|| context::history(dir, &scan, cli.git_history))
        .transpose()?;
    let options = code_analy_lang::parser::ParseOptions {
        cache: cli.cache_dir.as_deref(),
        flow: cli.flow || cli.review || cli.policy.is_some(),
    };
    let out = code_analy_lang::parser::extract_configured(dir, &scan.files, workers, &options);
    if options.cache.is_some() {
        eprintln!("cache hits: {}/{}", out.cache_hits, scan.files.len());
    }
    let parse_stats = out.stats;
    let mut facts = out.facts;

    let resolve_stats =
        code_analy_core::symbols::resolve_with(&mut facts, &out.imports, &out.defs, &paths);
    let settings = code_analy_core::Settings::new(sensitivity, &facts);

    let mut findings = code_analy_core::rules::evaluate(&facts, &settings);
    let (duplicates, coverage) = code_analy_core::clones::analyze(&facts, &settings);
    let skipped_clone_pairs = coverage.skipped_pairs;
    findings.extend(duplicates);
    findings.extend(code_analy_core::graph::analyze(&mut facts, &settings));
    if cli.review || cli.policy.is_some() {
        let policy = match &cli.policy {
            Some(path) => serde_json::from_slice(&std::fs::read(path).map_err(|e| e.to_string())?)
                .map_err(|e| e.to_string())?,
            None => Default::default(),
        };
        findings.extend(code_analy_core::review::analyze(&facts, &policy));
    }
    for path in &cli.focus {
        if !facts
            .modules
            .iter()
            .any(|m| std::path::Path::new(&m.id).starts_with(path))
        {
            return Err(format!("unknown focus: {}", path.display()));
        }
    }
    if !cli.focus.is_empty() {
        findings.retain(|f| {
            cli.focus
                .iter()
                .any(|p| std::path::Path::new(&f.loc.file).starts_with(p))
        });
    }
    let incomplete = scan.files.is_empty()
        || parse_stats.read_errors + parse_stats.parse_errors + parse_stats.unsupported > 0
        || skipped_clone_pairs > 0;
    let mut reference_status = std::collections::BTreeMap::new();
    for r in &facts.refers {
        *reference_status.entry(r.status.clone()).or_default() += 1;
    }
    let mut report = Report {
        version: SCHEMA_VERSION,
        summary: Summary {
            incomplete,
            skipped_clone_pairs,
            affected_clone_funcs: coverage.affected_funcs,
            reference_status,
            history,
            skipped_dirs: scan.stats.skipped_dirs,
            failed_files: out.failed,
            call_targets: facts.calls.iter().filter(|c| c.target.is_some()).count(),
            files_by_language: scan.stats.languages,
            unknown_files: scan.stats.unknown_files,
            skipped_files: scan.stats.skipped_files,
            unsupported_files: parse_stats.unsupported,
            read_errors: parse_stats.read_errors,
            parse_errors: parse_stats.parse_errors,
            unresolved_refs: resolve_stats.unresolved,
            funcs: facts.funcs.len(),
            types: facts.tys.len(),
            modules: facts.modules.len(),
            loc: Distribution::from_values(
                &facts
                    .funcs
                    .iter()
                    .map(|f| f.loc() as f64)
                    .collect::<Vec<_>>(),
            ),
            params: Distribution::from_values(
                &facts
                    .funcs
                    .iter()
                    .map(|f| f.params as f64)
                    .collect::<Vec<_>>(),
            ),
            complexity: Distribution::from_values(
                &facts
                    .funcs
                    .iter()
                    .map(|f| f.cog_complexity as f64)
                    .collect::<Vec<_>>(),
            ),
            sensitivity: settings.sensitivity(),
            thresholds: settings.thresholds(),
        },
        findings,
        facts: (cli.dump_facts || cli.flow).then_some(facts),
    };
    report.sort_findings();

    let mut writer = std::io::BufWriter::new(std::io::stdout().lock());
    serde_json::to_writer(&mut writer, &report).map_err(|e| e.to_string())?;
    writeln!(writer)
        .and_then(|_| writer.flush())
        .map_err(|e| e.to_string())?;
    eprintln!("{}", report.render_summary(started.elapsed().as_millis()));

    if incomplete {
        eprintln!(
            "incomplete scan: {} failed files, {} skipped clone pairs, {} selected files",
            report.summary.failed_files.len(),
            skipped_clone_pairs,
            scan.files.len()
        );
        if cli.fail_on_incomplete || fail_on != FailOn::None {
            return Ok(ExitCode::from(2));
        }
    }
    Ok(match fail_on.threshold() {
        Some(threshold) if report.has_at_least(threshold) => ExitCode::from(1),
        _ => ExitCode::SUCCESS,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn worker_num_zero_is_rejected() {
        assert!(validate_workers(0).is_err());
    }

    #[test]
    fn positive_worker_num_is_accepted() {
        assert_eq!(validate_workers(1).unwrap(), 1);
        assert!(default_workers() >= 1);
    }

    #[test]
    fn dir_is_required() {
        assert!(Cli::try_parse_from(["code-analy"]).is_err());
    }

    #[test]
    fn flags_are_parsed() {
        let cli = Cli::try_parse_from([
            "code-analy",
            "--dir",
            ".",
            "--worker-num",
            "4",
            "--fail-on",
            "high",
        ])
        .expect("valid args");
        assert_eq!(cli.worker_num, 4);
        assert_eq!(cli.fail_on, FailOn::High);
        assert_eq!(cli.fail_on.threshold(), Some(Severity::High));
    }

    #[test]
    fn unknown_fail_on_value_is_rejected() {
        assert!(Cli::try_parse_from(["code-analy", "--dir", ".", "--fail-on", "huge"]).is_err());
    }
}
