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

    /// 判定灵敏度：0.0 最松、1.0 最紧，0.5 等价于首版行为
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
    run(
        &cli.dir,
        workers,
        cli.fail_on,
        cli.dump_facts,
        cli.sensitivity,
    )
}

fn run(
    dir: &std::path::Path,
    workers: usize,
    fail_on: FailOn,
    dump_facts: bool,
    sensitivity: f64,
) -> ExitCode {
    let started = Instant::now();

    let abi = code_analy_lang::parser::abi_selfcheck();
    eprintln!(
        "code-analy {} | grammar abi: {:?} | fail_on={}",
        code_analy_core::VERSION,
        abi,
        fail_on.as_str()
    );

    let scan = match code_analy_core::scan::scan_dir(dir) {
        Ok(scan) => scan,
        Err(err) => {
            eprintln!("error: {err}");
            return ExitCode::from(2);
        }
    };

    let out = code_analy_lang::parser::extract_files(dir, &scan.files, workers);
    let parse_stats = out.stats;
    let mut facts = out.facts;

    let resolve_stats = code_analy_core::symbols::resolve(&mut facts, &out.imports, &out.defs);
    let settings = code_analy_core::Settings::new(sensitivity, &facts);

    let mut findings = code_analy_core::rules::evaluate(&facts, &settings);
    findings.extend(code_analy_core::clones::detect(&facts, &settings));
    findings.extend(code_analy_core::graph::detect(&facts, &settings));

    let mut report = Report {
        version: SCHEMA_VERSION,
        summary: Summary {
            files_by_language: scan.stats.languages.clone(),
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
        facts: dump_facts.then(|| facts.clone()),
    };
    report.sort_findings();

    println!("{}", report.to_json());
    eprintln!("{}", report.render_summary(started.elapsed().as_millis()));

    match fail_on.threshold() {
        Some(threshold) if report.has_at_least(threshold) => ExitCode::from(1),
        _ => ExitCode::SUCCESS,
    }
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
