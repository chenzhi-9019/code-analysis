//! 灵敏度与阈值：把「判多严」收敛成一个 0~1 的旋钮。
//!
//! 每条阈值都由三段构成：`loose`（s=0.0）、`mid`（s=0.5，等于首版行为）、`tight`（s=1.0）。
//! 0→0.5 与 0.5→1 各自线性插值，保证 `s=0.5` 时与首版逐字节一致。
//!
//! 分位数类阈值（参数个数、函数长度、架构）取 `max(本仓库该分位数上的实测值, 绝对下限)`；
//! 纯下限类阈值（重复检测、注释密度等）直接用插值结果。

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::facts::Facts;
use crate::metrics::percentile;

/// 三段插值区间。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Seg {
    pub loose: f64,
    pub mid: f64,
    pub tight: f64,
}

impl Seg {
    pub const fn new(loose: f64, mid: f64, tight: f64) -> Self {
        Self { loose, mid, tight }
    }

    /// 按灵敏度取有效值：`[0,0.5]` 走 `loose→mid`，`[0.5,1]` 走 `mid→tight`。
    pub fn at(&self, sensitivity: f64) -> f64 {
        let s = sensitivity.clamp(0.0, 1.0);
        if s <= 0.5 {
            self.loose + (self.mid - self.loose) * (s / 0.5)
        } else {
            self.mid + (self.tight - self.mid) * ((s - 0.5) / 0.5)
        }
    }
}

/// 一条规则本次生效的阈值快照（会写进报告 summary）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RuleThreshold {
    pub rule_id: String,
    /// 分位数（0–100）；纯下限类规则为 `None`。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub percentile: Option<f64>,
    /// 绝对下限（或纯下限类规则的插值结果）。
    pub floor: f64,
    /// 最终生效值：分位数类取 `max(实测分位值, floor)`，纯下限类等于 `floor`。
    pub effective: f64,
}

/// 一条规则的完整定义。
struct Spec {
    key: &'static str,
    /// 分位数端点；`None` 表示这条规则不用分位数。
    pct: Option<Seg>,
    /// 绝对下限端点。
    floor: Seg,
    /// 该规则的度量值来源。
    metric: Metric,
}

#[derive(Clone, Copy)]
enum Metric {
    Params,
    Loc,
    Fields,
    Methods,
    /// 不用分位数，`floor` 已经是最终值。
    FloorOnly,
}

/// 规则表：`s=0.5` 的 `mid` 必须与首版实现里的常量一致。
const SPECS: &[Spec] = &[
    Spec {
        key: "too_many_args",
        pct: Some(Seg::new(80.0, 95.0, 99.0)),
        floor: Seg::new(5.0, 7.0, 12.0),
        metric: Metric::Params,
    },
    Spec {
        key: "long_function",
        pct: Some(Seg::new(80.0, 95.0, 99.0)),
        floor: Seg::new(24.0, 40.0, 80.0),
        metric: Metric::Loc,
    },
    Spec {
        key: "large_type.fields",
        pct: Some(Seg::new(80.0, 95.0, 99.0)),
        floor: Seg::new(12.0, 15.0, 20.0),
        metric: Metric::Fields,
    },
    Spec {
        key: "large_type.methods",
        pct: Some(Seg::new(80.0, 95.0, 99.0)),
        floor: Seg::new(8.0, 10.0, 14.0),
        metric: Metric::Methods,
    },
    Spec {
        key: "high_complexity",
        pct: None,
        floor: Seg::new(10.0, 15.0, 25.0),
        metric: Metric::FloorOnly,
    },
    Spec {
        key: "comment_density",
        pct: None,
        floor: Seg::new(0.40, 0.50, 0.65),
        metric: Metric::FloorOnly,
    },
    Spec {
        key: "feature_envy.min_accesses",
        pct: None,
        floor: Seg::new(2.0, 3.0, 5.0),
        metric: Metric::FloorOnly,
    },
    Spec {
        key: "data_clumps.funcs",
        pct: None,
        floor: Seg::new(2.0, 3.0, 6.0),
        metric: Metric::FloorOnly,
    },
    Spec {
        key: "duplicate.min_tokens",
        pct: None,
        floor: Seg::new(12.0, 20.0, 60.0),
        metric: Metric::FloorOnly,
    },
    Spec {
        key: "duplicate.overlap",
        pct: None,
        floor: Seg::new(0.60, 0.70, 0.85),
        metric: Metric::FloorOnly,
    },
    Spec {
        key: "architecture",
        pct: Some(Seg::new(80.0, 90.0, 99.0)),
        floor: Seg::new(0.0, 0.0, 0.0),
        metric: Metric::FloorOnly,
    },
];

/// 本次扫描的阈值集合。
#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    sensitivity: f64,
    thresholds: BTreeMap<&'static str, RuleThreshold>,
}

impl Settings {
    /// 由灵敏度与本次 facts 构造。`sensitivity` 会 clamp 到 `[0,1]`；
    /// 越界校验属于 CLI 的职责（CLI 会先报错退出）。
    pub fn new(sensitivity: f64, facts: &Facts) -> Self {
        let s = sensitivity.clamp(0.0, 1.0);
        let params: Vec<f64> = facts.funcs.iter().map(|f| f.params as f64).collect();
        let locs: Vec<f64> = facts.funcs.iter().map(|f| f.loc() as f64).collect();
        let fields: Vec<f64> = facts.tys.iter().map(|t| t.fields as f64).collect();
        let methods: Vec<f64> = facts.tys.iter().map(|t| t.methods as f64).collect();

        let mut thresholds = BTreeMap::new();
        for spec in SPECS {
            let floor = spec.floor.at(s);
            let (pct, measured) = match (spec.metric, spec.pct) {
                (Metric::Params, Some(seg)) => (Some(seg.at(s)), percentile(&params, seg.at(s))),
                (Metric::Loc, Some(seg)) => (Some(seg.at(s)), percentile(&locs, seg.at(s))),
                (Metric::Fields, Some(seg)) => (Some(seg.at(s)), percentile(&fields, seg.at(s))),
                (Metric::Methods, Some(seg)) => (Some(seg.at(s)), percentile(&methods, seg.at(s))),
                (Metric::FloorOnly, Some(seg)) => (Some(seg.at(s)), 0.0),
                (Metric::FloorOnly, None) => (None, 0.0),
                (_, None) => (None, 0.0),
            };
            // 三种情况：
            // - 分位数 + 度量：`max(实测分位值, floor)`（如参数个数、函数长度）
            // - 分位数但无度量：分位数本身就是阈值（架构缺陷由下游对度数取分位）
            // - 纯下限：插值结果就是阈值
            let effective = match (spec.metric, pct) {
                (Metric::FloorOnly, Some(pct_value)) => pct_value,
                (_, Some(_)) => measured.max(floor),
                (_, None) => floor,
            };
            // 与调用方的取整口径对齐，避免 summary 写 16.8 而 evidence 写 16（评审项 G2）。
            let effective = match spec.key {
                "duplicate.min_tokens" => effective.ceil(),
                "duplicate.overlap" => (effective * 100.0).round() / 100.0,
                _ => effective,
            };
            thresholds.insert(
                spec.key,
                RuleThreshold {
                    rule_id: spec.key.to_string(),
                    percentile: pct,
                    floor,
                    effective,
                },
            );
        }

        Self {
            sensitivity: s,
            thresholds,
        }
    }

    pub fn sensitivity(&self) -> f64 {
        self.sensitivity
    }

    /// 某条规则本次生效的阈值；键不存在时返回 0（调用方不该依赖未知键）。
    pub fn effective(&self, key: &str) -> f64 {
        self.thresholds.get(key).map(|t| t.effective).unwrap_or(0.0)
    }

    /// 某条规则本次生效的**绝对下限**（不是 `effective`）；
    /// 规则要把「下限」写进 evidence 时必须走这里，而不是自己拼 `"xxx.floor"` 这类不存在的键
    /// （评审项 S2：拼错键后 `effective()` 静默返回 0，evidence 写成了「下限 0」）。
    pub fn floor(&self, key: &str) -> f64 {
        self.thresholds.get(key).map(|t| t.floor).unwrap_or(0.0)
    }

    /// 报告用快照，顺序按 rule_id 稳定。
    pub fn thresholds(&self) -> Vec<RuleThreshold> {
        self.thresholds.values().cloned().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::facts::{Func, Type};

    fn facts() -> Facts {
        Facts {
            funcs: vec![
                Func {
                    name: "a".into(),
                    start: 1,
                    end: 5,
                    params: 1,
                    ..Default::default()
                },
                Func {
                    name: "b".into(),
                    start: 6,
                    end: 60,
                    params: 9,
                    ..Default::default()
                },
            ],
            tys: vec![Type {
                name: "T".into(),
                fields: 16,
                methods: 3,
                ..Default::default()
            }],
            ..Default::default()
        }
    }

    #[test]
    fn seg_is_piecewise_linear_with_mid_at_half() {
        let seg = Seg::new(10.0, 20.0, 40.0);
        assert_eq!(seg.at(0.0), 10.0);
        assert_eq!(seg.at(0.5), 20.0);
        assert_eq!(seg.at(1.0), 40.0);
        assert_eq!(seg.at(0.25), 15.0);
        assert_eq!(seg.at(0.75), 30.0);
        assert_eq!(seg.at(-1.0), 10.0, "越界按下界 clamp");
        assert_eq!(seg.at(9.0), 40.0, "越界按上界 clamp");
    }

    #[test]
    fn half_is_exactly_the_first_version_behavior() {
        let s = Settings::new(0.5, &facts());
        assert!(
            (s.effective("too_many_args") - 9.0).abs() < 1e-9,
            "params=[1,9] 的 P95 是 9，高于下限 7"
        );
        assert!(
            (s.effective("long_function") - 55.0).abs() < 1e-9,
            "loc=[5,55] 的 P95 是 55，高于下限 40"
        );
        assert!(
            (s.effective("large_type.fields") - 16.0).abs() < 1e-9,
            "fields=[16] 的 P95 是 16"
        );
        assert!((s.effective("large_type.methods") - 10.0).abs() < 1e-9);
        assert!((s.effective("comment_density") - 0.5).abs() < 1e-9);
        assert!((s.effective("feature_envy.min_accesses") - 3.0).abs() < 1e-9);
        assert!((s.effective("data_clumps.funcs") - 3.0).abs() < 1e-9);
        assert!((s.effective("duplicate.min_tokens") - 20.0).abs() < 1e-9);
        assert!((s.effective("duplicate.overlap") - 0.70).abs() < 1e-9);
        assert!((s.effective("architecture") - 90.0).abs() < 1e-9);
    }

    #[test]
    fn thresholds_move_monotonically_and_differ_across_levels() {
        let loose = Settings::new(0.0, &facts());
        let normal = Settings::new(0.5, &facts());
        let tight = Settings::new(1.0, &facts());

        for key in [
            "too_many_args",
            "long_function",
            "duplicate.min_tokens",
            "duplicate.overlap",
            "architecture",
            "feature_envy.min_accesses",
        ] {
            let l = loose.effective(key);
            let n = normal.effective(key);
            let t = tight.effective(key);
            assert!(l <= n && n <= t, "{key} 应随灵敏度单调不降：{l} {n} {t}");
            assert!(t > l, "{key} 两端必须不同，否则旋钮无效");
        }
    }

    #[test]
    fn percentile_rules_never_go_below_floor() {
        // 小仓库里分位值很小，必须被 floor 托住。
        let s = Settings::new(0.0, &facts());
        let t = s
            .thresholds()
            .into_iter()
            .find(|t| t.rule_id == "long_function")
            .expect("rule");
        assert!(t.effective >= t.floor);
    }

    #[test]
    fn empty_facts_do_not_panic_and_fall_back_to_floor() {
        let s = Settings::new(0.5, &Facts::default());
        assert!((s.effective("too_many_args") - 7.0).abs() < 1e-9);
        assert!((s.effective("architecture") - 90.0).abs() < 1e-9);
        assert_eq!(s.thresholds().len(), 11);
    }

    #[test]
    fn thresholds_snapshot_is_sorted_and_complete() {
        let s = Settings::new(0.7, &facts());
        let list = s.thresholds();
        assert_eq!(list.len(), 11);
        let mut ids: Vec<&str> = list.iter().map(|t| t.rule_id.as_str()).collect();
        let sorted = {
            let mut copy = ids.clone();
            copy.sort_unstable();
            copy
        };
        assert_eq!(ids, sorted, "快照顺序必须稳定");
        ids.sort_unstable();
        assert!(ids.contains(&"architecture"));
        assert!(ids.contains(&"duplicate.overlap"));
    }
}
