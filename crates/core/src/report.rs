//! 报告：固定的 JSON schema、稳定排序与人读摘要。

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::metrics::Distribution;
use crate::settings::RuleThreshold;

/// 报告 schema 版本，schema 变更时递增。
pub const SCHEMA_VERSION: u32 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Low,
    Medium,
    High,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum Confidence {
    Low,
    Medium,
    High,
}

/// 一条结果的位置。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Location {
    pub file: String,
    pub start: usize,
    pub end: usize,
}

/// 支撑一条结果的证据。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Evidence {
    /// 人类可读的一句话，带关键数字。
    pub detail: String,
    /// 本次使用的阈值及其来源（如 `p95 of loc = 42`）。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub threshold: Option<String>,
}

/// 一条分析结果。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Finding {
    pub rule_id: String,
    pub severity: Severity,
    pub confidence: Confidence,
    pub loc: Location,
    pub evidence: Evidence,
}

impl Finding {
    /// 排序键：位置优先，同位置按 rule_id，保证与并行度无关。
    pub fn sort_key(&self) -> (&str, usize, &str) {
        (&self.loc.file, self.loc.start, &self.rule_id)
    }
}

/// 汇总统计。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Summary {
    #[serde(default)]
    pub incomplete: bool,
    #[serde(default)]
    pub skipped_dirs: usize,
    #[serde(default)]
    pub failed_files: BTreeMap<String, String>,
    #[serde(default)]
    pub skipped_clone_pairs: usize,
    #[serde(default)]
    pub affected_clone_funcs: usize,
    #[serde(default)]
    pub reference_status: BTreeMap<String, usize>,
    #[serde(default)]
    pub call_targets: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub history: Option<History>,
    pub files_by_language: BTreeMap<String, usize>,
    pub unknown_files: usize,
    pub skipped_files: usize,
    pub unsupported_files: usize,
    pub read_errors: usize,
    pub parse_errors: usize,
    pub unresolved_refs: usize,
    pub funcs: usize,
    pub types: usize,
    pub modules: usize,
    pub loc: Distribution,
    pub params: Distribution,
    pub complexity: Distribution,
    /// 本次生效的灵敏度（0~1）。
    pub sensitivity: f64,
    /// 每条规则本次生效的阈值快照，按 `rule_id` 升序。
    pub thresholds: Vec<RuleThreshold>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct History {
    pub commits: usize,
    pub large_commits: usize,
    pub changes: BTreeMap<String, usize>,
    pub cochanges: Vec<(String, String, usize)>,
}
/// 顶层报告。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Report {
    pub version: u32,
    pub summary: Summary,
    pub findings: Vec<Finding>,
    /// 仅在 `--dump-facts` 时出现：让 spec 里的「函数事实可查」「引用可归属」能从 CLI 输出观察。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub facts: Option<crate::facts::Facts>,
}

impl Report {
    /// 序列化为 JSON（紧凑形态，字段顺序由结构体定义固定）。
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).expect("Report 是可序列化的")
    }

    /// 稳定排序：先按位置，再按 rule_id。
    pub fn sort_findings(&mut self) {
        self.findings
            .sort_by(|a, b| a.sort_key().cmp(&b.sort_key()));
    }

    /// 人读摘要，写到 stderr。
    pub fn render_summary(&self, elapsed_ms: u128) -> String {
        let langs = self
            .summary
            .files_by_language
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect::<Vec<_>>()
            .join(" ");
        format!(
            "scanned {} files ({}) | funcs={} types={} modules={} | parse_errors={} unresolved={} | findings={} | {}ms",
            self.summary.files_by_language.values().sum::<usize>(),
            if langs.is_empty() { "-".to_string() } else { langs },
            self.summary.funcs,
            self.summary.types,
            self.summary.modules,
            self.summary.parse_errors,
            self.summary.unresolved_refs,
            self.findings.len(),
            elapsed_ms
        )
    }

    /// 是否存在达到或超过 `threshold` 的 finding。
    pub fn has_at_least(&self, threshold: Severity) -> bool {
        self.findings.iter().any(|f| f.severity >= threshold)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn finding(file: &str, start: usize, rule: &str, severity: Severity) -> Finding {
        Finding {
            rule_id: rule.to_string(),
            severity,
            confidence: Confidence::Medium,
            loc: Location {
                file: file.to_string(),
                start,
                end: start + 1,
            },
            evidence: Evidence {
                detail: "demo".to_string(),
                threshold: None,
            },
        }
    }

    #[test]
    fn json_has_schema_version_and_three_sections() {
        let report = Report {
            version: SCHEMA_VERSION,
            ..Default::default()
        };
        let json = report.to_json();
        let value: serde_json::Value = serde_json::from_str(&json).expect("valid json");
        assert_eq!(value["version"], SCHEMA_VERSION);
        assert!(value["summary"].is_object());
        assert_eq!(value["findings"].as_array().expect("array").len(), 0);
    }

    #[test]
    fn findings_are_sorted_by_location_then_rule() {
        let mut report = Report {
            findings: vec![
                finding("b.rs", 1, "zeta", Severity::Low),
                finding("a.rs", 9, "alpha", Severity::Low),
                finding("a.rs", 9, "beta", Severity::Low),
                finding("a.rs", 2, "gamma", Severity::Low),
            ],
            ..Default::default()
        };
        report.sort_findings();
        let keys: Vec<(&str, usize, &str)> = report.findings.iter().map(|f| f.sort_key()).collect();
        assert_eq!(
            keys,
            vec![
                ("a.rs", 2, "gamma"),
                ("a.rs", 9, "alpha"),
                ("a.rs", 9, "beta"),
                ("b.rs", 1, "zeta")
            ]
        );
    }

    #[test]
    fn severity_gate_matches_fail_on_contract() {
        let report = Report {
            findings: vec![finding("a.rs", 1, "r", Severity::Medium)],
            ..Default::default()
        };
        assert!(report.has_at_least(Severity::Medium));
        assert!(!report.has_at_least(Severity::High));
    }

    #[test]
    fn summary_mentions_finding_count() {
        let report = Report {
            findings: vec![finding("a.rs", 1, "r", Severity::High)],
            ..Default::default()
        };
        assert!(report.render_summary(0).contains("findings=1"));
    }
}
