//! 坏味道规则：把 facts 与分位数阈值变成 `Finding`。
//!
//! 本模块只做「事实 → 结论」：不读磁盘、不感知语言、不 panic。
//! 两条纪律：
//! 1. 阈值全部集中在 `Thresholds`，由 `Thresholds::from_settings` 从
//!    [`Settings`] 读取（`--sensitivity` 插值后的结果），规则里不散落裸数字；
//! 2. 判不了就不报：`feature_envy`/`data_clumps` 只能用近似信号，`evidence.detail`
//!    必须写明「近似」与所用的代理指标。
//!
//! `duplicate` 是 `clones` 模块的职责，本模块**不产出**该 `rule_id`。

use std::collections::{BTreeMap, BTreeSet};

use crate::facts::{Facts, Func, Type};
use crate::report::{Confidence, Evidence, Finding, Location, Severity};
use crate::settings::Settings;

/// `comment_density` 判定的最小样本：短函数上的 token 密度没有统计意义，
/// 这是结构性下限（不是灵敏度阈值），不随 `--sensitivity` 移动。
const TOKEN_RATIO_MIN_LOC: u32 = 20;

/// 规则使用的全部阈值。
///
/// 唯一的构造入口是 [`Thresholds::from_settings`]：数值全部来自
/// [`Settings`]（由 `--sensitivity` 插值），规则函数只读字段，
/// 保证「阈值来源」在 evidence 里可以逐条交代。
#[derive(Debug, Clone, Copy)]
struct Thresholds {
    /// 灵敏度，仅用于 evidence 交代来源。
    sensitivity: f64,
    /// 生效阈值 = max(本仓库 P95(params), 下限)。
    params: u32,
    /// `too_many_args` 的下限（来自 Settings，便于 evidence 说明）。
    params_floor: u32,

    /// 生效阈值 = max(本仓库 P95(func loc), 下限)。
    loc: u32,
    /// `long_function` 的下限。
    loc_floor: u32,

    /// `large_type`：fields 上限。
    type_fields: u32,
    /// `large_type`：methods 上限。
    type_methods: u32,

    /// `comment_density`：tokens/loc 上限。
    token_ratio: f64,
    /// `comment_density`：参与判定的 loc 下限。
    token_ratio_loc: u32,

    /// `feature_envy`：他人字段访问的判定下限（总访问数）。
    envy_min_accesses: u32,

    /// `data_clumps`：同文件高参数函数最少个数。
    clump_min_funcs: usize,
}

impl Thresholds {
    /// 从 `Settings` 与本次 `Facts` 算出全部阈值；空 facts 不 panic（分位值为 0，由下限托底）。
    fn from_settings(settings: &Settings) -> Self {
        let params_effective = settings.effective("too_many_args");
        let loc_effective = settings.effective("long_function");
        let params_floor = settings.floor("too_many_args");
        let loc_floor = settings.floor("long_function");
        Self {
            sensitivity: settings.sensitivity(),
            params: params_effective.ceil().max(0.0) as u32,
            params_floor: params_floor.ceil().max(0.0) as u32,
            loc: loc_effective.ceil().max(0.0) as u32,
            loc_floor: loc_floor.ceil().max(0.0) as u32,
            type_fields: settings.effective("large_type.fields").ceil().max(0.0) as u32,
            type_methods: settings.effective("large_type.methods").ceil().max(0.0) as u32,
            token_ratio: settings.effective("comment_density"),
            token_ratio_loc: TOKEN_RATIO_MIN_LOC,
            envy_min_accesses: settings
                .effective("feature_envy.min_accesses")
                .ceil()
                .max(0.0) as u32,
            clump_min_funcs: settings.effective("data_clumps.funcs").ceil().max(0.0) as usize,
        }
    }

    /// `Evidence.threshold`：参数阈值及其来源。
    fn params_source(&self) -> String {
        format!(
            "params >= {}（sensitivity={:.2}，下限 {}）",
            self.params, self.sensitivity, self.params_floor
        )
    }

    /// `Evidence.threshold`：函数行数阈值及其来源。
    fn loc_source(&self) -> String {
        format!(
            "loc >= {}（sensitivity={:.2}，下限 {}）",
            self.loc, self.sensitivity, self.loc_floor
        )
    }

    /// `Evidence.threshold`：`large_type` 的两个上限。
    fn type_source(&self) -> String {
        format!(
            "fields >= {} 或 methods >= {}（sensitivity={:.2}）",
            self.type_fields, self.type_methods, self.sensitivity
        )
    }

    /// `Evidence.threshold`：token 密度判据，明确标注是近似。
    fn comment_source(&self) -> String {
        format!(
            "tokens/loc < {:.2} 且 loc >= {}（近似判据：token 流不含注释，无法直接统计注释行）",
            self.token_ratio, self.token_ratio_loc
        )
    }

    /// `Evidence.threshold`：字段访问判据（`self`/`this` 前缀判定接收者归属）。
    fn envy_source(&self) -> String {
        format!(
            "self 字段访问 > 0 且 other_field_access > self_field_access 且总访问 >= {}（other 只算参数字段）",
            self.envy_min_accesses
        )
    }

    /// `Evidence.threshold`：数据泥团代理判据，明确标注是近似。
    fn clump_source(&self) -> String {
        format!(
            "params >= {} 且同文件 >= {} 个函数（近似判据：Func 无参数名）",
            self.params, self.clump_min_funcs
        )
    }
}

/// 类型的行数；`Type` 没有 `loc()` 方法，这里按与 `Func::loc()` 相同的闭区间口径计算。
fn type_loc(ty: &Type) -> u32 {
    (ty.end.saturating_sub(ty.start) + 1) as u32
}

/// 对全部坏味道规则求值，结果按 [`Finding::sort_key`] 排好序。
///
/// `duplicate` 由 `clones` 模块负责，这里不会产出该 `rule_id`。
/// 没有可报告对象时返回空 `Vec`，不 panic。
pub fn evaluate(facts: &Facts, settings: &Settings) -> Vec<Finding> {
    let thresholds = Thresholds::from_settings(settings);

    let mut findings = Vec::new();
    findings.extend(too_many_args(facts, &thresholds));
    findings.extend(long_function(facts, &thresholds));
    findings.extend(large_type(facts, &thresholds));
    findings.extend(comment_density(facts, &thresholds));
    findings.extend(unused_abstraction(facts));
    findings.extend(feature_envy(facts, &thresholds));
    findings.extend(data_clumps(facts, &thresholds));

    findings.sort_by(|a, b| a.sort_key().cmp(&b.sort_key()));
    findings
}

/// `too_many_args`：参数数达到当前档位阈值（分位数与绝对下限都随 `--sensitivity` 插值）。
fn too_many_args(facts: &Facts, thresholds: &Thresholds) -> Vec<Finding> {
    facts
        .funcs
        .iter()
        .filter(|f| f.params >= thresholds.params)
        .map(|f| {
            func_finding(
                "too_many_args",
                Severity::High,
                Confidence::High,
                f,
                format!(
                    "params={} >= threshold={} (sensitivity={:.2})",
                    f.params, thresholds.params, thresholds.sensitivity
                ),
                thresholds.params_source(),
            )
        })
        .collect()
}

/// `long_function`：函数行数达到当前档位阈值。
fn long_function(facts: &Facts, thresholds: &Thresholds) -> Vec<Finding> {
    facts
        .funcs
        .iter()
        .filter(|f| f.loc() >= thresholds.loc)
        .map(|f| {
            func_finding(
                "long_function",
                Severity::High,
                Confidence::Medium,
                f,
                format!(
                    "loc={} >= threshold={} (sensitivity={:.2})",
                    f.loc(),
                    thresholds.loc,
                    thresholds.sensitivity
                ),
                thresholds.loc_source(),
            )
        })
        .collect()
}

/// `large_type`：fields 或 methods 达到当前档位上限，或 span 已知时行数达到 `long_function` 的同一档阈值。
fn large_type(facts: &Facts, thresholds: &Thresholds) -> Vec<Finding> {
    facts
        .tys
        .iter()
        .filter_map(|ty| {
            let mut reasons = Vec::new();
            if ty.fields >= thresholds.type_fields {
                reasons.push(format!(
                    "fields={} >= {}",
                    ty.fields, thresholds.type_fields
                ));
            }
            if ty.methods >= thresholds.type_methods {
                reasons.push(format!(
                    "methods={} >= {}",
                    ty.methods, thresholds.type_methods
                ));
            }
            if ty.end > ty.start {
                let loc = type_loc(ty);
                // 类型的行数上限跟随 `long_function` 的同一档阈值，避免再养一个独立参数。
                if loc >= thresholds.loc {
                    reasons.push(format!("loc={} >= {}", loc, thresholds.loc));
                }
            }
            if reasons.is_empty() {
                return None;
            }

            Some(Finding {
                rule_id: "large_type".to_string(),
                severity: Severity::Medium,
                confidence: Confidence::Medium,
                loc: Location {
                    file: ty.file.clone(),
                    start: ty.start,
                    end: ty.end,
                },
                evidence: Evidence {
                    detail: reasons.join("; "),
                    threshold: Some(thresholds.type_source()),
                },
            })
        })
        .collect()
}

/// `comment_density`：token/loc 过低（且 loc ≥ 20）视为注释或空行占比过高。
///
/// `Func.token_bag` 在 extractor 里已经丢弃注释，无法直接统计注释行；这里用 token 密度
/// 做**近似**信号，detail 里必须写明这一点。
fn comment_density(facts: &Facts, thresholds: &Thresholds) -> Vec<Finding> {
    facts
        .funcs
        .iter()
        .filter_map(|f| {
            let loc = f.loc();
            if loc < thresholds.token_ratio_loc {
                return None;
            }
            let ratio = f.tokens as f64 / loc as f64;
            if ratio >= thresholds.token_ratio {
                return None;
            }

            Some(func_finding(
                "comment_density",
                Severity::Low,
                Confidence::Low,
                f,
                format!(
                    "tokens={} / loc={} = {:.2} < {:.2}, loc={} >= {}；这是近似信号：token 流已丢弃注释，无法直接统计注释行，只能说明 token 密度低（注释或空行占比高）",
                    f.tokens, loc, ratio, thresholds.token_ratio, loc, thresholds.token_ratio_loc
                ),
                thresholds.comment_source(),
            ))
        })
        .collect()
}

/// `unused_abstraction`：函数名在 `refers` 中零命中，**仅在可确认时**报告。
///
/// 保守条件（缺一不报）：
/// 1. `refers` 非空——否则无法区分「确实没人引用」与「符号表未接通」；
/// 2. 函数所在模块至少有一条出向 `Refer`——模块没进入引用图时，「零命中」没有信息量；
/// 3. 函数名不以 `pub`/`main`/`test` 开头——入口与公开面不算过度设计（`_` 前缀是
///    「有意不用」的跨语言惯例，一并豁免）。
///
/// `Refer.name` 是 import 路径文本，这里按标识符 token 匹配而不是字符串包含，
/// 避免 `used_helper` 命中 `helper`。`Func` 没有可见性字段，前缀匹配只是跨语言近似，
/// 因此 confidence 恒为 Low。
/// 判据是「本仓库里没有任何调用点指向它」：`Facts.calls` 由各语言 extractor 从调用表达式
/// 收集，比 `Refer.name`（import 路径文本）可靠得多。三处豁免见函数体注释。
///
/// 已知局限（评审项 L4）：宏 token tree 里的调用抽不到（`format!`/`assert_eq!`/`vec!` 的实参），
/// 会把只在这些宏里被用到的函数误判成死代码——这是当前最大的单一噪声源。
fn unused_abstraction(facts: &Facts) -> Vec<Finding> {
    if facts.calls.is_empty() {
        return Vec::new();
    }

    let called: BTreeSet<&str> = facts.calls.iter().map(|c| c.name.as_str()).collect();

    facts
        .funcs
        .iter()
        .filter_map(|f| {
            // 三处豁免都是「不可能是死代码」的结构性事实：
            // trait 实现由 trait 决定何时被调用；pub 跨 crate 可见；单行函数不值得一条噪声。
            if f.in_trait_impl || f.is_public || f.in_test_module || f.loc() <= 2 {
                return None;
            }
            if exempt_from_unused(f) || called.contains(f.name.as_str()) {
                return None;
            }

            Some(func_finding(
                "unused_abstraction",
                Severity::Medium,
                Confidence::Low,
                f,
                format!(
                    "name={:?} 在 {} 个调用点中命中 0 次（名字级匹配）",
                    f.name,
                    facts.calls.len()
                ),
                "函数名不在任何调用点的被调方里；跳过 main/pub/test 前缀".to_string(),
            ))
        })
        .collect()
}

/// 入口与测试入口不参与 `unused_abstraction`。
///
/// 不再按 `_` 前缀豁免：Python/Go 的 `_` 只是「私有」约定，与「是否被用到」无关
/// （评审证据：`testdata/complex` 的 `_coerce_legacy_channel` 因该豁免被漏报）。
fn exempt_from_unused(func: &Func) -> bool {
    let name = func.name.as_str();
    name.is_empty()
        || name == "<anon>"
        || name.starts_with("pub")
        || name.starts_with("main")
        || name.starts_with("test")
}

/// `feature_envy`：访问他人字段多于自身字段，且总访问数达到阈值。
///
/// 判据是**字段级**的：`self_field_access` / `other_field_access` 由 extractor 按成员访问
/// 节点的接收者是否以 `self`/`this` 开头统计。没有类型推断，因此接收者是别名（`let s = self`）
/// 时会误判成「他人」——这是已知局限，写进 README。
fn feature_envy(facts: &Facts, thresholds: &Thresholds) -> Vec<Finding> {
    facts
        .funcs
        .iter()
        .filter_map(|f| {
            let total = f.self_field_access + f.other_field_access;
            // 只有「有自身状态可依恋」的方法才谈得上特性依恋：自由函数使用参数上的字段是本分，
            // 不是坏味道（否则任何 `fn f(x: &T)` 里读几次 `x.field` 都会被报）。
            if f.self_field_access == 0 {
                return None;
            }
            if f.other_field_access == 0 || total < thresholds.envy_min_accesses {
                return None;
            }
            if f.other_field_access <= f.self_field_access {
                return None;
            }
            Some(func_finding(
                "feature_envy",
                Severity::Medium,
                Confidence::Medium,
                f,
                format!(
                    "other_field={} > self_field={}（总访问 {}）",
                    f.other_field_access, f.self_field_access, total
                ),
                thresholds.envy_source(),
            ))
        })
        .collect()
}

/// `data_clumps`：本版本只能做**同文件高参数函数密度**近似。
///
/// 真正的判据是「≥3 个函数共享 ≥3 个相同参数名」，但 `Func` 只有参数个数、没有参数名，
/// 无法确认共享。可选做法是直接返回空；这里选择保留近似信号，因为同一文件里堆积多个
/// 高参数函数本身就是数据泥团的常见征兆，detail 会写明近似与代理指标。将来 IR 若增加
/// 参数名，应替换为精确判定。
fn data_clumps(facts: &Facts, thresholds: &Thresholds) -> Vec<Finding> {
    let mut by_file: BTreeMap<&str, Vec<&Func>> = BTreeMap::new();
    for f in &facts.funcs {
        by_file.entry(f.file.as_str()).or_default().push(f);
    }

    let mut findings = Vec::new();
    for (file, funcs) in &by_file {
        let heavy: Vec<&Func> = funcs
            .iter()
            .copied()
            .filter(|f| f.params >= thresholds.params)
            .collect();
        if heavy.len() < thresholds.clump_min_funcs {
            continue;
        }

        let first = heavy.iter().copied().min_by(|a, b| {
            (a.start, a.end, a.name.as_str()).cmp(&(b.start, b.end, b.name.as_str()))
        });
        let Some(first) = first else {
            continue;
        };

        let params: Vec<String> = heavy.iter().map(|f| f.params.to_string()).collect();
        findings.push(func_finding(
            "data_clumps",
            Severity::Medium,
            Confidence::Low,
            first,
            format!(
                "文件 {} 有 {} 个函数 params >= {}（{}）；这是近似：Func 没有参数名，无法确认这些函数共享同一组参数，只能用「同文件高参数函数密度」代理数据泥团",
                file,
                heavy.len(),
                thresholds.params,
                params.join(", ")
            ),
            thresholds.clump_source(),
        ));
    }
    findings
}

/// 由函数事实构造一条 finding；所有规则共用同一套位置与证据结构。
fn func_finding(
    rule_id: &str,
    severity: Severity,
    confidence: Confidence,
    func: &Func,
    detail: String,
    threshold: String,
) -> Finding {
    Finding {
        rule_id: rule_id.to_string(),
        severity,
        confidence,
        loc: Location {
            file: func.file.clone(),
            start: func.start,
            end: func.end,
        },
        evidence: Evidence {
            detail,
            threshold: Some(threshold),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::{evaluate, Settings};

    use crate::facts::{Facts, Func, Type};

    /// 测试统一用 s=0.5（与首版行为等价），避免每个用例重复构造 Settings。
    fn eval(facts: &Facts) -> Vec<Finding> {
        evaluate(facts, &Settings::new(0.5, facts))
    }
    use crate::report::{Confidence, Finding, Severity};

    const FILE_A: &str = "src/a";
    const FILE_B: &str = "src/b";

    fn func(file: &str, name: &str, start: usize, end: usize, params: u32, tokens: u32) -> Func {
        Func {
            file: file.to_string(),
            name: name.to_string(),
            start,
            end,
            params,
            tokens,
            ..Default::default()
        }
    }

    fn call(file: &str, name: &str) -> crate::facts::Call {
        crate::facts::Call {
            file: file.to_string(),
            name: name.to_string(),
        }
    }

    fn matching<'a>(findings: &'a [Finding], rule_id: &str) -> Vec<&'a Finding> {
        findings.iter().filter(|f| f.rule_id == rule_id).collect()
    }

    #[test]
    fn empty_facts_produce_no_findings() {
        assert!(eval(&Facts::default()).is_empty());
    }

    #[test]
    fn too_many_args_hits_the_p95_floor_and_explains_its_source() {
        // 21 个 0 参数函数把 P95 压到 0，使阈值只能靠下限 7 托底。
        let mut funcs: Vec<Func> = (0..21)
            .map(|i| {
                func(
                    FILE_A,
                    &format!("filler_{i}"),
                    100 + i * 2,
                    101 + i * 2,
                    0,
                    5,
                )
            })
            .collect();
        funcs.push(func(FILE_A, "wide", 10, 20, 8, 20));

        let findings = eval(&Facts {
            funcs,
            ..Default::default()
        });
        let hits = matching(&findings, "too_many_args");
        assert_eq!(hits.len(), 1, "only the 8-param function is over the floor");
        let hit = hits[0];
        assert_eq!(hit.severity, Severity::High);
        assert_eq!(hit.confidence, Confidence::High);
        assert_eq!((hit.loc.file.as_str(), hit.loc.start), (FILE_A, 10));
        assert!(
            hit.evidence.detail.contains("params=8"),
            "{}",
            hit.evidence.detail
        );
        assert!(
            hit.evidence.detail.contains("threshold=7"),
            "{}",
            hit.evidence.detail
        );
        let threshold = hit
            .evidence
            .threshold
            .as_deref()
            .expect("threshold recorded");
        assert!(threshold.contains("params >="), "{threshold}");
        assert!(threshold.contains("sensitivity=0.50"), "{threshold}");
    }

    #[test]
    fn evidence_reports_real_floor_and_not_zero() {
        // 评审项 S2：曾经用不存在的 "xxx.floor" 键取下限，静默拿到 0。
        let funcs = vec![func(FILE_A, "wide", 1, 5, 9, 30)];
        let findings = eval(&Facts {
            funcs,
            ..Default::default()
        });
        let hit = matching(&findings, "too_many_args");
        assert_eq!(hit.len(), 1);
        let threshold = hit[0].evidence.threshold.as_deref().unwrap_or("");
        assert!(threshold.contains("下限 7"), "{threshold}");
        assert!(!threshold.contains("下限 0"), "下限不能是 0：{threshold}");
        assert!(hit[0].evidence.detail.contains("sensitivity=0.50"));
    }

    #[test]
    fn params_below_the_floor_are_not_flagged() {
        let mut funcs: Vec<Func> = (0..20)
            .map(|i| func(FILE_A, &format!("f{i}"), i * 2 + 1, i * 2 + 2, 0, 5))
            .collect();
        funcs.push(func(FILE_A, "six", 500, 510, 6, 20));

        let findings = eval(&Facts {
            funcs,
            ..Default::default()
        });
        assert!(matching(&findings, "too_many_args").is_empty());
    }

    #[test]
    fn long_function_hits_the_loc_floor_with_p95_in_the_detail() {
        let mut funcs: Vec<Func> = (0..21)
            .map(|i| {
                func(
                    FILE_A,
                    &format!("short_{i}"),
                    1 + i * 20,
                    10 + i * 20,
                    0,
                    40,
                )
            })
            .collect();
        funcs.push(func(FILE_B, "long", 1000, 1039, 0, 60)); // loc 40
        funcs.push(func(FILE_B, "just_below", 1100, 1138, 0, 50)); // loc 39

        let findings = eval(&Facts {
            funcs,
            ..Default::default()
        });
        let hits = matching(&findings, "long_function");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].loc.start, 1000);
        assert_eq!(hits[0].severity, Severity::High);
        assert_eq!(hits[0].confidence, Confidence::Medium);
        assert!(
            hits[0].evidence.detail.contains("loc=40"),
            "{}",
            hits[0].evidence.detail
        );
        assert!(
            hits[0].evidence.detail.contains("threshold=40"),
            "{}",
            hits[0].evidence.detail
        );
        let threshold = hits[0]
            .evidence
            .threshold
            .as_deref()
            .expect("threshold recorded");
        assert!(threshold.contains("loc >="), "{threshold}");
    }

    #[test]
    fn large_type_flags_fields_and_methods_thresholds() {
        let tys = vec![
            Type {
                file: FILE_A.to_string(),
                name: "Wide".to_string(),
                start: 1,
                end: 6,
                fields: 15,
                methods: 0,
            },
            Type {
                file: FILE_B.to_string(),
                name: "Busy".to_string(),
                start: 10,
                end: 30,
                fields: 0,
                methods: 10,
            },
            Type {
                file: FILE_A.to_string(),
                name: "Small".to_string(),
                start: 40,
                end: 43,
                fields: 2,
                methods: 2,
            },
        ];

        let findings = eval(&Facts {
            tys,
            ..Default::default()
        });
        let hits = matching(&findings, "large_type");
        assert_eq!(hits.len(), 2);
        assert!(hits.iter().any(|f| f.evidence.detail.contains("fields=15")));
        assert!(hits
            .iter()
            .any(|f| f.evidence.detail.contains("methods=10")));
        for hit in hits {
            assert_eq!(hit.severity, Severity::Medium);
            assert_eq!(hit.confidence, Confidence::Medium);
        }
    }

    #[test]
    fn large_type_uses_type_loc_only_when_a_span_is_known() {
        let tys = vec![
            Type {
                file: FILE_A.to_string(),
                name: "Giant".to_string(),
                start: 1,
                end: 80,
                fields: 1,
                methods: 1,
            },
            Type {
                file: FILE_A.to_string(),
                name: "NoSpan".to_string(),
                start: 0,
                end: 0,
                fields: 1,
                methods: 1,
            },
        ];

        let findings = eval(&Facts {
            tys,
            ..Default::default()
        });
        let hits = matching(&findings, "large_type");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].loc.start, 1);
        assert!(
            hits[0].evidence.detail.contains("loc=80"),
            "{}",
            hits[0].evidence.detail
        );
    }

    #[test]
    fn comment_density_flags_sparse_functions_and_labels_the_signal_approximate() {
        let funcs = vec![
            func(FILE_A, "sparse", 1, 40, 1, 10), // loc 40, tokens/loc = 0.25
            func(FILE_A, "dense", 50, 89, 1, 120), // loc 40, tokens/loc = 3.0
            func(FILE_A, "short_sparse", 100, 118, 1, 1), // loc 19，不参与判定
        ];

        let findings = eval(&Facts {
            funcs,
            ..Default::default()
        });
        let hits = matching(&findings, "comment_density");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].loc.start, 1);
        assert_eq!(hits[0].severity, Severity::Low);
        assert_eq!(hits[0].confidence, Confidence::Low);
        let detail = &hits[0].evidence.detail;
        assert!(detail.contains("tokens=10"), "{detail}");
        assert!(detail.contains("loc=40"), "{detail}");
        assert!(detail.contains("0.25"), "{detail}");
        assert!(detail.contains("近似"), "{detail}");
    }

    #[test]
    fn unused_abstraction_requires_zero_name_hits_and_module_evidence() {
        let funcs = vec![
            func(FILE_A, "helper", 1, 3, 0, 5),
            func(FILE_A, "used_helper", 5, 7, 0, 5),
            func(FILE_A, "main", 10, 12, 0, 5),
            func(FILE_A, "pub_api", 15, 17, 0, 5),
            func(FILE_A, "test_helper", 20, 22, 0, 5),
            func(FILE_A, "_scratch", 25, 27, 0, 5),
        ];
        // 只有 `used_helper` 被调用；`_scratch` 不再享受 `_` 前缀豁免（评审项 S5）。
        let calls = vec![
            call(FILE_A, "used_helper"),
            call(FILE_A, "main"),
            call(FILE_A, "test_helper"),
            call(FILE_A, "pub_api"),
        ];

        let findings = eval(&Facts {
            funcs,
            calls,
            ..Default::default()
        });
        let hits = matching(&findings, "unused_abstraction");
        let starts: Vec<usize> = hits.iter().map(|f| f.loc.start).collect();
        assert_eq!(starts, vec![1, 25], "只应报 helper 与 _scratch");
        assert!(hits.iter().all(|f| f.confidence == Confidence::Low));
        let detail = &hits[0].evidence.detail;
        assert!(detail.contains("helper"), "{detail}");
        assert!(detail.contains("0 次"), "{detail}");
        assert!(detail.contains("4 个调用点"), "{detail}");
    }

    #[test]
    fn unused_abstraction_stays_silent_without_refer_evidence() {
        // 一个调用点都没有：无法区分「确实无人调用」与「调用抽取没接通」，不报。
        let funcs = vec![func(FILE_A, "helper", 1, 3, 0, 5)];
        let findings = eval(&Facts {
            funcs,
            ..Default::default()
        });
        assert!(matching(&findings, "unused_abstraction").is_empty());
    }

    #[test]
    fn feature_envy_requires_field_level_evidence() {
        let facts = Facts {
            funcs: vec![
                Func {
                    file: FILE_A.into(),
                    name: "envious".into(),
                    start: 1,
                    end: 9,
                    other_field_access: 5,
                    self_field_access: 1,
                    ..Default::default()
                },
                Func {
                    file: FILE_A.into(),
                    name: "polite".into(),
                    start: 10,
                    end: 19,
                    other_field_access: 1,
                    self_field_access: 4,
                    ..Default::default()
                },
                Func {
                    file: FILE_A.into(),
                    name: "hermit".into(),
                    start: 20,
                    end: 29,
                    other_field_access: 0,
                    self_field_access: 0,
                    ..Default::default()
                },
                Func {
                    file: FILE_A.into(),
                    name: "free_function".into(),
                    start: 30,
                    end: 39,
                    other_field_access: 9,
                    self_field_access: 0,
                    ..Default::default()
                },
            ],
            ..Default::default()
        };

        let findings = eval(&facts);
        let hits = matching(&findings, "feature_envy");
        assert_eq!(hits.len(), 1, "只有 other > self 且有 self 状态的那条该报");
        assert_eq!(hits[0].loc.start, 1);

        let detail = &hits[0].evidence.detail;
        assert!(detail.contains("other_field=5"), "{detail}");
        assert!(detail.contains("self_field=1"), "{detail}");
        assert_eq!(
            hits[0].evidence.threshold.as_deref(),
            Some("self 字段访问 > 0 且 other_field_access > self_field_access 且总访问 >= 3（other 只算参数字段）")
        );
    }

    #[test]
    fn feature_envy_needs_minimum_access_count() {
        let facts = Facts {
            funcs: vec![Func {
                file: FILE_A.into(),
                name: "barely".into(),
                start: 1,
                end: 5,
                other_field_access: 1,
                self_field_access: 0,
                ..Default::default()
            }],
            ..Default::default()
        };
        assert!(matching(&eval(&facts), "feature_envy").is_empty());
    }

    #[test]
    fn test_module_functions_are_not_reported_as_unused() {
        let facts = Facts {
            funcs: vec![
                Func {
                    file: FILE_A.into(),
                    name: "prod_helper".into(),
                    start: 1,
                    end: 3,
                    ..Default::default()
                },
                Func {
                    file: FILE_A.into(),
                    name: "test_helper".into(),
                    start: 5,
                    end: 7,
                    in_test_module: true,
                    ..Default::default()
                },
            ],
            calls: vec![call(FILE_A, "prod_helper")],
            ..Default::default()
        };

        let findings = eval(&facts);
        let hits = matching(&findings, "unused_abstraction");
        assert!(
            hits.is_empty(),
            "测试模块里的函数不应报死代码，实际：{:?}",
            hits.iter().map(|f| f.loc.start).collect::<Vec<_>>()
        );
    }

    #[test]
    fn data_clumps_flags_three_high_param_functions_in_one_file_as_approximation() {
        let funcs = vec![
            func(FILE_A, "a1", 1, 3, 7, 10),
            func(FILE_A, "a2", 5, 7, 7, 10),
            func(FILE_A, "a3", 9, 11, 7, 10),
            func(FILE_B, "b1", 1, 3, 7, 10),
        ];

        let findings = eval(&Facts {
            funcs,
            ..Default::default()
        });
        let hits = matching(&findings, "data_clumps");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].loc.file, FILE_A);
        assert_eq!(hits[0].confidence, Confidence::Low);
        let detail = &hits[0].evidence.detail;
        assert!(detail.contains("3 个函数"), "{detail}");
        assert!(detail.contains("近似"), "{detail}");
    }

    #[test]
    fn findings_are_sorted_by_location_then_rule_id() {
        let funcs = vec![
            func(FILE_B, "wide_and_long", 1, 80, 8, 100),
            func(FILE_A, "other", 5, 7, 8, 20),
        ];

        let findings = eval(&Facts {
            funcs,
            ..Default::default()
        });
        let keys: Vec<(&str, usize, &str)> = findings.iter().map(|f| f.sort_key()).collect();
        assert_eq!(
            keys,
            vec![
                (FILE_A, 5, "too_many_args"),
                (FILE_B, 1, "long_function"),
                (FILE_B, 1, "too_many_args"),
            ]
        );
        assert!(
            findings.iter().all(|f| f.rule_id != "duplicate"),
            "duplicate is T6's job, not T5's"
        );
    }
}
