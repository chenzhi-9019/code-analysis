//! 集成测试：golden 回归、并行确定性、复杂工程的应检出清单。
//!
//! 这些测试打的是 CLI 进程边界（seam ①）与 golden 数据，不碰内部实现。

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("workspace root")
        .to_path_buf()
}

fn exe() -> &'static str {
    env!("CARGO_BIN_EXE_code-analy")
}

/// 运行分析器，返回 (stdout, exit_code)。
fn run(dir: &Path, workers: usize) -> (String, i32) {
    let output = Command::new(exe())
        .arg("--dir")
        .arg(dir)
        .arg("--worker-num")
        .arg(workers.to_string())
        .output()
        .expect("spawn code-analy");
    (
        String::from_utf8_lossy(&output.stdout).to_string(),
        output.status.code().unwrap_or(-1),
    )
}

/// 与 `scripts/update_golden.py` 的 normalise 保持同一口径。
fn normalise(report: &Value) -> Value {
    let mut findings: Vec<Value> = Vec::new();
    if let Some(items) = report.get("findings").and_then(Value::as_array) {
        for item in items {
            let loc = item.get("loc").cloned().unwrap_or(Value::Null);
            findings.push(serde_json::json!({
                "rule_id": item.get("rule_id"),
                "file": loc.get("file"),
                "line": loc.get("start"),
                "end": loc.get("end"),
                "severity": item.get("severity"),
                "confidence": item.get("confidence"),
            }));
        }
    }
    findings.sort_by(|a, b| {
        a["file"]
            .as_str()
            .cmp(&b["file"].as_str())
            .then(a["line"].as_u64().cmp(&b["line"].as_u64()))
            .then(a["rule_id"].as_str().cmp(&b["rule_id"].as_str()))
    });

    let mut counts = serde_json::Map::new();
    for item in &findings {
        let key = item["rule_id"].as_str().unwrap_or("").to_string();
        let next = counts.get(&key).and_then(Value::as_u64).unwrap_or(0) + 1;
        counts.insert(key, Value::from(next));
    }

    serde_json::json!({
        "version": report.get("version"),
        "counts_by_rule": counts,
        "findings": findings,
    })
}

fn fixture_dir(name: &str) -> PathBuf {
    let root = repo_root();
    if name == "complex" {
        root.join("testdata/complex")
    } else {
        root.join("testdata/samples").join(name)
    }
}

#[test]
fn golden_files_match_cli_output() {
    let golden_dir = repo_root().join("testdata/golden");
    let mut checked = 0;

    let mut entries: Vec<PathBuf> = std::fs::read_dir(&golden_dir)
        .expect("testdata/golden 应存在")
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
        .collect();
    entries.sort();

    for path in entries {
        let name = path.file_stem().and_then(|s| s.to_str()).expect("name");
        let (stdout, code) = run(&fixture_dir(name), 1);
        assert!(code == 0 || code == 1, "{name}: 非预期退出码 {code}");

        let actual: Value = serde_json::from_str(&stdout).expect("stdout 必须是合法 JSON");
        let expected: Value =
            serde_json::from_str(&std::fs::read_to_string(&path).expect("read golden"))
                .expect("golden 必须是合法 JSON");

        assert_eq!(
            normalise(&actual),
            expected,
            "{name} 的 golden 不一致（改了规则就重跑 scripts/update_golden.py 并人工复核 diff）"
        );
        checked += 1;
    }

    assert!(checked >= 9, "golden 文件数应 ≥9，实际 {checked}");
}

#[test]
fn worker_count_does_not_change_output() {
    let dir = fixture_dir("complex");
    let (single, code_single) = run(&dir, 1);
    let (quad, code_quad) = run(&dir, 4);

    assert_eq!(code_single, code_quad);
    assert_eq!(
        single, quad,
        "同一输入在 1 与 4 线程下的 stdout 必须逐字节一致"
    );
}

#[test]
fn complex_fixture_hits_expected_smells() {
    let (stdout, _code) = run(&fixture_dir("complex"), 2);
    let report: Value = serde_json::from_str(&stdout).expect("valid json");
    let findings = report["findings"].as_array().expect("findings 数组");

    let got: BTreeSet<(String, String)> = findings
        .iter()
        .map(|item| {
            (
                item["rule_id"].as_str().unwrap_or("").to_string(),
                item["loc"]["file"].as_str().unwrap_or("").to_string(),
            )
        })
        .collect();

    // 与 testdata/complex/README.md 的应检出清单对应的锚点（取实现的当前口径）。
    let expected = [
        ("cyclic_dependency", "rust/src/alpha"),
        ("long_function", "rust/src/alpha"),
        ("long_function", "go/pipeline/pipeline"),
        ("too_many_args", "rust/src/alpha"),
        ("too_many_args", "python/pipeline"),
        ("duplicate", "go/adjust/adjust"),
        ("large_type", "rust/src/domain"),
        ("unused_abstraction", "python/core"),
        ("god_component", "rust/src/alpha"),
        ("hub_like", "rust/src/beta"),
        ("unstable_dependency", "rust/src/beta"),
    ];

    for (rule, file) in expected {
        assert!(
            got.contains(&(rule.to_string(), file.to_string())),
            "复杂工程缺少 {rule} @ {file}；实际命中：{got:?}"
        );
    }

    // 已知缺口（评审项 L8）：comment_density 依赖注释行数，当前 `token_bag` 丢弃注释、
    // 判据退化成 tokens/loc，在 complex 上不触发。这里反向断言：一旦它开始出现，
    // 说明判据被改过，这个测试会红，逼着更新 README 与 golden。
    assert!(
        !got.iter().any(|(rule, _)| rule == "comment_density"),
        "comment_density 仍是已知缺口（见 validation.md L8）；若已实现，请更新本断言与 README"
    );

    assert_eq!(
        report["summary"]["parse_errors"].as_u64(),
        Some(0),
        "复杂工程不应有解析失败"
    );
}

#[test]
fn fail_on_gate_uses_finding_severity() {
    let dir = fixture_dir("complex");
    let output = Command::new(exe())
        .arg("--dir")
        .arg(&dir)
        .arg("--worker-num")
        .arg("1")
        .arg("--fail-on")
        .arg("high")
        .output()
        .expect("spawn");
    assert_eq!(
        output.status.code(),
        Some(1),
        "存在 high 级 finding 时 --fail-on high 应返回 1"
    );
}

#[test]
fn explicit_half_equals_default_sensitivity() {
    let dir = fixture_dir("complex");
    let default_run = Command::new(exe())
        .arg("--dir")
        .arg(&dir)
        .arg("--worker-num")
        .arg("2")
        .output()
        .expect("spawn");
    let explicit = Command::new(exe())
        .arg("--dir")
        .arg(&dir)
        .arg("--worker-num")
        .arg("2")
        .arg("--sensitivity")
        .arg("0.5")
        .output()
        .expect("spawn");

    assert_eq!(default_run.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&default_run.stdout),
        String::from_utf8_lossy(&explicit.stdout),
        "默认值与显式 0.5 必须逐字节一致"
    );
}

#[test]
fn sensitivity_out_of_range_is_rejected_with_exit_code_2() {
    // 评审项 G1：负数必须走到范围校验（`allow_negative_numbers`），
    // 否则 clap 会把它当未知参数，提示里没有取值范围。
    let negative = Command::new(exe())
        .arg("--dir")
        .arg(fixture_dir("complex"))
        .arg("--sensitivity")
        .arg("-0.1")
        .output()
        .expect("spawn");
    assert_eq!(negative.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&negative.stderr).contains("0.0..=1.0"),
        "stderr 应指出取值范围：{}",
        String::from_utf8_lossy(&negative.stderr)
    );

    for bad in ["1.5", "abc"] {
        let output = Command::new(exe())
            .arg("--dir")
            .arg(fixture_dir("complex"))
            .arg("--sensitivity")
            .arg(bad)
            .output()
            .expect("spawn");
        assert_eq!(
            output.status.code(),
            Some(2),
            "--sensitivity {bad} 应退出 2"
        );
    }
}

#[test]
fn duplicate_findings_are_clustered_per_function() {
    let (stdout, _code) = run(&fixture_dir("complex"), 2);
    let report: Value = serde_json::from_str(&stdout).expect("valid json");
    assert_eq!(report["version"], 2, "schema 版本应为 2");

    let mut anchors = std::collections::BTreeSet::new();
    for item in report["findings"].as_array().expect("findings") {
        if item["rule_id"] != "duplicate" {
            continue;
        }
        let key = (
            item["loc"]["file"].as_str().unwrap_or("").to_string(),
            item["loc"]["start"].as_u64().unwrap_or(0),
        );
        assert!(
            anchors.insert(key.clone()),
            "同一位置出现多条 duplicate，说明簇合并没有生效：{key:?}"
        );
        assert!(
            item["evidence"]["detail"]
                .as_str()
                .unwrap_or("")
                .contains("簇"),
            "簇合并后的 detail 应说明成员数：{}",
            item["evidence"]["detail"]
        );
    }
}

#[test]
fn sensitivity_levels_change_finding_counts() {
    let dir = fixture_dir("complex");
    let loose = Command::new(exe())
        .arg("--dir")
        .arg(&dir)
        .arg("--sensitivity")
        .arg("0.0")
        .output()
        .expect("spawn");
    let tight = Command::new(exe())
        .arg("--dir")
        .arg(&dir)
        .arg("--sensitivity")
        .arg("1.0")
        .output()
        .expect("spawn");

    let loose_count = serde_json::from_slice::<Value>(&loose.stdout)
        .expect("json")
        .get("findings")
        .and_then(Value::as_array)
        .map(Vec::len)
        .unwrap_or(0);
    let tight_count = serde_json::from_slice::<Value>(&tight.stdout)
        .expect("json")
        .get("findings")
        .and_then(Value::as_array)
        .map(Vec::len)
        .unwrap_or(0);

    assert!(
        loose_count >= tight_count,
        "松档({loose_count}) 的 finding 数不应少于紧档({tight_count})"
    );
    assert!(
        loose_count > tight_count,
        "三档必须真的产生差异，否则灵敏度无效（都等于 {loose_count}）"
    );
}

#[test]
fn dead_code_noise_stays_below_budget_on_this_repo() {
    // delta-spec 的硬指标：本仓自扫时 unused_abstraction 不超过 20 条。
    // 背景：改判据前是 134 条，其中 123 条是测试函数、14 条是宏里用到的函数。
    let root = repo_root();
    let output = Command::new(exe())
        .arg("--dir")
        .arg(root.join("crates"))
        .arg("--worker-num")
        .arg("8")
        .arg("--sensitivity")
        .arg("0.5")
        .output()
        .expect("spawn");
    assert_eq!(output.status.code(), Some(0));

    let report: Value = serde_json::from_slice(&output.stdout).expect("json");
    let findings = report["findings"].as_array().expect("findings");
    let unused = findings
        .iter()
        .filter(|f| f["rule_id"] == "unused_abstraction")
        .count();
    assert!(
        unused <= 20,
        "unused_abstraction 应 <=20 条，实际 {unused} 条"
    );

    for finding in findings.iter().filter(|f| f["rule_id"] == "feature_envy") {
        let detail = finding["evidence"]["detail"].as_str().unwrap_or("");
        assert!(
            detail.contains("other_field=") && detail.contains("self_field="),
            "feature_envy 的证据必须带双方计数：{detail}"
        );
    }
}
