//! 度量聚合：把逐节点的计数变成可用于阈值判断的分布。
//!
//! 逐节点计数（LOC、参数数、分支数、认知复杂度、token 数）在 `Func` 上由 extractor 填好；
//! 本模块只负责「这些数字在本仓库里算大还是小」——即分位数。

use serde::{Deserialize, Serialize};

/// 本仓库内某类度量的分位分布。
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Distribution {
    pub p50: f64,
    pub p90: f64,
    pub p95: f64,
}

impl Distribution {
    /// 从一列取值算出 P50/P90/P95。空输入返回全 0。
    pub fn from_values(values: &[f64]) -> Self {
        Self {
            p50: percentile(values, 50.0),
            p90: percentile(values, 90.0),
            p95: percentile(values, 95.0),
        }
    }
}

/// 最近秩法分位数：`p` 取 0–100。空切片返回 0.0。
///
/// 小样本（n=1、n=2）不做插值——与其编一个平滑曲线，不如让调用方看到真实的秩。
pub fn percentile(values: &[f64], p: f64) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    let mut sorted: Vec<f64> = values.to_vec();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let clamped = p.clamp(0.0, 100.0) / 100.0;
    let rank = (clamped * sorted.len() as f64).ceil() as usize;
    let index = rank.saturating_sub(1).min(sorted.len() - 1);
    sorted[index]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_input_is_zero() {
        assert_eq!(percentile(&[], 95.0), 0.0);
        assert_eq!(Distribution::from_values(&[]), Distribution::default());
    }

    #[test]
    fn single_value_is_returned_for_every_rank() {
        assert_eq!(percentile(&[7.0], 50.0), 7.0);
        assert_eq!(percentile(&[7.0], 95.0), 7.0);
    }

    #[test]
    fn nearest_rank_on_known_series() {
        let values: Vec<f64> = (1..=10).map(|v| v as f64).collect();
        assert_eq!(percentile(&values, 50.0), 5.0);
        assert_eq!(percentile(&values, 90.0), 9.0);
        assert_eq!(percentile(&values, 95.0), 10.0);
    }

    #[test]
    fn does_not_require_pre_sorted_input() {
        let a = percentile(&[10.0, 1.0, 5.0, 3.0], 90.0);
        let b = percentile(&[1.0, 3.0, 5.0, 10.0], 90.0);
        assert_eq!(a, b);
    }

    #[test]
    fn distribution_reports_three_ranks() {
        let values: Vec<f64> = (1..=20).map(|v| v as f64).collect();
        let d = Distribution::from_values(&values);
        assert_eq!(d.p50, 10.0);
        assert_eq!(d.p90, 18.0);
        assert_eq!(d.p95, 19.0);
    }
}
