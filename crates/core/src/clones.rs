//! 重复检测：长度分桶、档位判定、Overlap 校验与按簇合并。
//!
//! 输入是 [`crate::facts::Func::token_bag`]：extractor 已把标识符折叠成 `ID`、
//! 把字面量折叠成 `LIT`、丢弃注释，所以本模块拿到的只是结构骨架。
//!
//! 流程固定为六步：
//! 1. 尺寸下限：`token_bag.len()` 小于 `duplicate.min_tokens`（来自 [`Settings`]）的函数直接跳过；
//! 2. 长度分桶：下界 20/30/50/80/120/200，最后一桶无上界，**相邻桶也互相比较**；
//! 3. 先排除长度差过大的函数对，再按 [`Tier`] 三档判定，判据见 [`classify`]；
//! 4. 校验：`overlap = |A∩B| / min(|A|,|B|)`（多重集口径），阈值 `duplicate.overlap`；
//! 5. 合并：通过阈值的函数对用并查集连成簇，**每簇只产出一条 finding**，
//!    单函数不参与任何重复时不产出；
//! 6. 超预算时先比较共享片段的代表函数，并报告未比较的候选数。
//!
//! 簇的 finding 取簇内 `(file, start)` 最小者作 `loc`，`evidence.detail` 列出其余
//! 成员（最多 8 个位置，超出用「另有 N 处」收口），档位取簇内最高
//! （`identical` > `renamed` > `modified`）；簇成员超过 8 个时置信度降为 `low`。
//! 分桶下界 20 只是桶的粒度，真正的尺寸下限由 Settings 决定。
//!
//! ## 简化：Type-1 与 Type-2 的真区别已丢失
//!
//! 归一化把标识符全折成 `ID`、字面量全折成 `LIT`，原始名字没有保留，
//! 因此「只改名字的克隆（Type-2）」与「逐字节相同的克隆（Type-1）」在
//! `token_bag` 上是同一条序列，无法分辨。本模块据此取如下判据：
//! - 序列完全相同 → `identical`（Type-1，也可能是被归一化抹平的 Type-2）；
//! - 等长且滑动对齐后逐位差异 ≤ 20% → `renamed`（对 Type-2 的结构近似）；
//! - 相同前缀 + 相同后缀合计 ≥ 80% → `modified`（中段少/多出 ≤ 20% 的 Type-3）；
//! - 其余候选丢弃：有序性差太远，任何一档都不成立，宁可漏报不误报。

use std::collections::{BTreeMap, HashMap};

use crate::facts::{Facts, Func};
use crate::report::{Confidence, Evidence, Finding, Location, Severity};
use crate::settings::Settings;

/// 长度分桶的上界：`<30` 落第一桶、`<50` 落第二桶……最后一桶无上界。
const BUCKET_UPPER_BOUNDS: [usize; 5] = [30, 50, 80, 120, 200];

/// 单个桶（含一对相邻桶）允许的 pair 预算。相同序列合并不消耗此预算。
const MAX_PAIRS_PER_BUCKET: usize = 20_000;

/// 簇内最多列出的「其余位置」数；也是成员过多时置信度降为 `low` 的门槛。
const MAX_LISTED_POSITIONS: usize = 8;

/// `renamed` 的容差：滑动对齐允许的逐位差异比例。
const RENAME_TOLERANCE: f64 = 0.20;

/// `modified` 的锚定要求：相同前缀 + 相同后缀合计占较长序列的下限。
const MODIFIED_ANCHOR: f64 = 0.80;

/// 重复档位，与规格里的 `identical`/`renamed`/`modified` 三档对齐。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tier {
    /// 归一化后 token 序列逐位相同。
    Identical,
    /// 等长序列在 ≤20% 的滑动窗口内逐位差异 ≤20%。
    Renamed,
    /// 相同前缀与后缀合计 ≥80%，只有中段多出/缺失 ≤20%。
    Modified,
}

impl Tier {
    /// 写进 `evidence.detail` 的档位名。
    fn as_str(self) -> &'static str {
        match self {
            Tier::Identical => "identical",
            Tier::Renamed => "renamed",
            Tier::Modified => "modified",
        }
    }

    /// 档位高低：`identical` > `renamed` > `modified`，簇内取最高。
    fn rank(self) -> u8 {
        match self {
            Tier::Identical => 3,
            Tier::Renamed => 2,
            Tier::Modified => 1,
        }
    }

    /// 取更高的档位：并查集把多对并进一簇时用来累加簇档位。
    fn highest(self, other: Tier) -> Tier {
        if self.rank() >= other.rank() {
            self
        } else {
            other
        }
    }

    /// 越接近逐字节相同，越确定是复制粘贴，风险越高。
    fn severity(self) -> Severity {
        match self {
            Tier::Identical => Severity::High,
            Tier::Renamed => Severity::Medium,
            Tier::Modified => Severity::Low,
        }
    }

    /// 判据越严（档位越高），置信度越高。
    fn confidence(self) -> Confidence {
        match self {
            Tier::Identical => Confidence::High,
            Tier::Renamed => Confidence::Medium,
            Tier::Modified => Confidence::Low,
        }
    }
}

/// 一个通过阈值的重复函数对：候选下标 + 该对的档位。
#[derive(Debug, Clone, Copy)]
struct DuplicatePair {
    left: usize,
    right: usize,
    tier: Tier,
}

/// 找出重复函数并合并成簇，每个簇产出一条 finding。
///
/// 结果按 `(file, start, rule_id)` 排序；同一位置的多条 finding 再用
/// `evidence.detail` 兜底，保证与遍历顺序无关（golden 可回归）。
pub fn detect(facts: &Facts, settings: &Settings) -> Vec<Finding> {
    analyze(facts, settings).0
}
#[derive(Debug, Default)]
pub struct Coverage {
    pub skipped_pairs: usize,
    pub affected_funcs: usize,
}

/// 先按完整归一化序列聚合。哈希冲突仍由序列相等性判断。
pub fn analyze(facts: &Facts, settings: &Settings) -> (Vec<Finding>, Coverage) {
    let mut skipped = 0;
    let min_tokens = settings.effective("duplicate.min_tokens") as usize;
    let overlap_threshold = settings.effective("duplicate.overlap");

    let candidates: Vec<&Func> = facts
        .funcs
        .iter()
        .filter(|func| func.token_bag.len() >= min_tokens)
        .collect();

    let mut buckets: Vec<Vec<usize>> = vec![Vec::new(); BUCKET_UPPER_BOUNDS.len() + 1];
    let mut duplicates = Vec::new();
    let mut groups: HashMap<&[String], usize> = HashMap::new();
    let mut names = std::collections::HashSet::new();
    for (i, f) in candidates.iter().enumerate() {
        let first = *groups.entry(&f.token_bag).or_insert(i);
        let fresh = names.insert((first, &f.name));
        if first == i {
            buckets[bucket_index(f.token_bag.len())].push(i);
        } else {
            duplicates.push(DuplicatePair {
                left: first,
                right: i,
                tier: if fresh {
                    Tier::Renamed
                } else {
                    Tier::Identical
                },
            });
        }
    }
    let mut affected = std::collections::BTreeSet::new();
    for (bucket, group) in buckets.iter().enumerate() {
        for (j, other) in buckets.iter().enumerate().skip(bucket).take(2) {
            let count = compare_group(
                &candidates,
                group,
                other,
                bucket == j,
                overlap_threshold,
                &mut duplicates,
            );
            if count > 0 {
                // 按受限比较组所覆盖的函数统计，跨组去重。
                affected.extend(group.iter().chain(other).copied());
                skipped += count;
            }
        }
    }
    let affected_funcs = if skipped == 0 {
        0
    } else {
        candidates
            .iter()
            .filter(|f| affected.contains(&groups[f.token_bag.as_slice()]))
            .count()
    };
    let mut findings = cluster_findings(&candidates, &duplicates, min_tokens, overlap_threshold);
    findings.sort_by(|left, right| {
        left.sort_key()
            .cmp(&right.sort_key())
            .then_with(|| left.evidence.detail.cmp(&right.evidence.detail))
    });
    (
        findings,
        Coverage {
            skipped_pairs: skipped,
            affected_funcs,
        },
    )
}

/// 长度落在哪个桶：下界 20/30/50/80/120/200，最后一桶无上界。
fn bucket_index(len: usize) -> usize {
    BUCKET_UPPER_BOUNDS
        .iter()
        .position(|&upper| len < upper)
        .unwrap_or(BUCKET_UPPER_BOUNDS.len())
}

/// 比较两个索引组：`same_group` 为真即桶内两两，否则是相邻桶的笛卡尔积。
///
/// 同一对函数只会在一个组里被比较一次：同桶对只进本桶组，跨桶对只进
/// `(b, b+1)` 这一组，所以结果天然去重。
fn compare_group(
    candidates: &[&Func],
    left: &[usize],
    right: &[usize],
    same_group: bool,
    overlap_threshold: f64,
    pairs: &mut Vec<DuplicatePair>,
) -> usize {
    if left.is_empty() || right.is_empty() {
        return 0;
    }
    let possible = if same_group {
        left.len().saturating_mul(left.len().saturating_sub(1)) / 2
    } else {
        left.len().saturating_mul(right.len())
    };
    if possible > MAX_PAIRS_PER_BUCKET {
        // 优先稀有片段，固定处理顺序，预算耗尽仍能返回已确认的结果。
        let mut postings: HashMap<&[String], Vec<usize>> = HashMap::new();
        for &j in right {
            for segment in candidates[j].token_bag.windows(5) {
                let list = postings.entry(segment).or_default();
                if list.last() != Some(&j) {
                    list.push(j);
                }
            }
        }
        let mut compared = 0;
        for &i in left {
            let mut lists: Vec<_> = candidates[i]
                .token_bag
                .windows(5)
                .filter_map(|k| postings.get(k))
                .collect();
            lists.sort_by_key(|list| list.len());
            let mut seen = std::collections::HashSet::new();
            for list in lists {
                let start = if same_group {
                    list.partition_point(|&j| j <= i)
                } else {
                    0
                };
                for &j in &list[start..] {
                    if seen.insert(j) {
                        consider(candidates, i, j, overlap_threshold, pairs);
                        compared += 1;
                        if compared == MAX_PAIRS_PER_BUCKET {
                            return possible - compared;
                        }
                    }
                }
            }
        }
        return possible - compared;
    }

    for (offset, &left_index) in left.iter().enumerate() {
        let start = if same_group { offset + 1 } else { 0 };
        for &right_index in &right[start..] {
            consider(
                candidates,
                left_index,
                right_index,
                overlap_threshold,
                pairs,
            );
        }
    }
    0
}

/// 档位判定与 Overlap 校验都通过后，记录一条待合并的函数对。
fn consider(
    candidates: &[&Func],
    left_index: usize,
    right_index: usize,
    overlap_threshold: f64,
    pairs: &mut Vec<DuplicatePair>,
) {
    let (left, right) = (candidates[left_index], candidates[right_index]);
    let (a, b) = (&left.token_bag, &right.token_bag);
    // 异长序列只能靠首尾锚点匹配，即使短序列全匹配也不能低于下限。
    if (a.len().min(b.len()) as f64) < MODIFIED_ANCHOR * a.len().max(b.len()) as f64 {
        return;
    }
    let Some(tier) = classify(left, right) else {
        return;
    };
    // 结构匹配已保证至少 80% 共享 token，仅对更严格的阈值建立计数表。
    let guaranteed = MODIFIED_ANCHOR.min(1.0 - RENAME_TOLERANCE);
    if overlap_threshold > guaranteed && overlap(a, b) < overlap_threshold {
        return;
    }
    pairs.push(DuplicatePair {
        left: left_index,
        right: right_index,
        tier,
    });
}

/// 多重集交集的占比：`|A∩B| / min(|A|,|B|)`。
///
/// `token_bag` 允许重复 token，所以交集也按出现次数抵减，不能退化成集合交集。
fn overlap(left: &[String], right: &[String]) -> f64 {
    let denominator = left.len().min(right.len());
    if denominator == 0 {
        return 0.0;
    }

    let mut counts: HashMap<&str, usize> = HashMap::with_capacity(left.len());
    for token in left {
        *counts.entry(token.as_str()).or_insert(0) += 1;
    }

    let mut shared = 0;
    for token in right {
        if let Some(remaining) = counts.get_mut(token.as_str()) {
            if *remaining > 0 {
                *remaining -= 1;
                shared += 1;
            }
        }
    }

    shared as f64 / denominator as f64
}

/// 档位判定：`identical` → `renamed` → `modified`，都不成立则返回 `None`。
///
/// 简化点（判据与理由见模块文档「简化」一节）：这里没有原始标识符名可比，
/// 判据全部落在归一化序列上；因此「只改名字」的克隆会先撞上 `identical`，
/// `renamed` 退化为「结构几乎逐位相同、但少数结构 token 不同」的近似。
fn classify(left: &Func, right: &Func) -> Option<Tier> {
    let (left_bag, right_bag) = (&left.token_bag, &right.token_bag);
    if left_bag == right_bag {
        // 归一化后完全一致时，用函数名区分 Type-1 与 Type-2：
        // 名字也相同 → 逐字重复；名字不同 → 改名克隆。
        // （评审项 S1：早先这里直接返回 identical，导致 renamed 档永远不可达。）
        return Some(if left.name == right.name {
            Tier::Identical
        } else {
            Tier::Renamed
        });
    }
    let left = left_bag.as_slice();
    let right = right_bag.as_slice();
    if left.len() == right.len() && matches_shifted(left, right) {
        return Some(Tier::Renamed);
    }
    if anchored_ratio(left, right) >= MODIFIED_ANCHOR {
        return Some(Tier::Modified);
    }
    None
}

/// 先试原位，再向两侧滑动。位移占用同一差异预算。
fn matches_shifted(left: &[String], right: &[String]) -> bool {
    debug_assert_eq!(left.len(), right.len());
    let budget = (left.len() as f64 * RENAME_TOLERANCE).floor() as usize;
    let within = |a: &[String], b: &[String], shift: usize| {
        a[shift..]
            .iter()
            .zip(b)
            .filter(|(x, y)| x != y)
            .nth(budget - shift)
            .is_none()
    };
    within(left, right, 0) || (1..=budget).any(|d| within(left, right, d) || within(right, left, d))
}

/// 相同前缀 + 相同后缀占较长序列的比例，是「中段少/多出 ≤20%」的等价刻画。
fn anchored_ratio(left: &[String], right: &[String]) -> f64 {
    let longer = left.len().max(right.len());
    if longer == 0 {
        return 0.0;
    }

    let prefix = left.iter().zip(right).take_while(|(a, b)| a == b).count();
    let suffix = left[prefix..]
        .iter()
        .rev()
        .zip(right[prefix..].iter().rev())
        .take_while(|(a, b)| a == b)
        .count();

    (prefix + suffix) as f64 / longer as f64
}

/// 并查集的 `find`：沿父指针上溯到根，并把路径上的节点直挂到根（路径压缩）。
///
/// 用 `BTreeMap` 而不是新依赖：候选下标是稠密整数，`BTreeMap<usize, usize>`
/// 足够表达父子关系，且根的下标单调（`union` 总是小的当根），结果可复现。
fn find(parent: &mut BTreeMap<usize, usize>, index: usize) -> usize {
    let mut root = index;
    while let Some(&next) = parent.get(&root) {
        if next == root {
            break;
        }
        root = next;
    }

    let mut current = index;
    while let Some(&next) = parent.get(&current) {
        if next == root {
            break;
        }
        parent.insert(current, root);
        current = next;
    }
    root
}

/// 合并两个集合：总是让下标更小的根当父节点，保证根与调用顺序无关。
fn union(parent: &mut BTreeMap<usize, usize>, left: usize, right: usize) {
    let left_root = find(parent, left);
    let right_root = find(parent, right);
    if left_root == right_root {
        return;
    }
    let (root, child) = if left_root < right_root {
        (left_root, right_root)
    } else {
        (right_root, left_root)
    };
    parent.insert(child, root);
}

/// 把通过阈值的函数对并成簇，每簇一条 finding；单函数簇不输出。
fn cluster_findings(
    candidates: &[&Func],
    pairs: &[DuplicatePair],
    min_tokens: usize,
    overlap_threshold: f64,
) -> Vec<Finding> {
    if pairs.is_empty() {
        return Vec::new();
    }

    // 先把所有候选下标登记成独立的集合，后续 union 只改父子关系。
    let mut parent: BTreeMap<usize, usize> =
        (0..candidates.len()).map(|index| (index, index)).collect();
    for pair in pairs {
        union(&mut parent, pair.left, pair.right);
    }

    // 每个根聚合簇成员；配对只决定连通性，成员顺序留给下面统一排序。
    let mut members: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for index in 0..candidates.len() {
        let root = find(&mut parent, index);
        members.entry(root).or_default().push(index);
    }

    // 每个根取簇内最高档位：并查集只连边，档位要单独累加。
    let mut tiers: BTreeMap<usize, Tier> = BTreeMap::new();
    for pair in pairs {
        let root = find(&mut parent, pair.left);
        tiers
            .entry(root)
            .and_modify(|tier| *tier = tier.highest(pair.tier))
            .or_insert(pair.tier);
    }

    let mut findings = Vec::new();
    for (root, mut cluster) in members {
        if cluster.len() < 2 {
            continue; // 单函数不参与任何重复：不产出 finding。
        }
        cluster.sort_by(|&left, &right| {
            (candidates[left].file.as_str(), candidates[left].start)
                .cmp(&(candidates[right].file.as_str(), candidates[right].start))
        });
        let tier = tiers.get(&root).copied().unwrap_or(Tier::Modified);
        findings.push(cluster_finding(
            candidates,
            &cluster,
            tier,
            min_tokens,
            overlap_threshold,
        ));
    }
    findings
}

/// 组装一簇的 finding：`loc` 取簇内 `(file, start)` 最小者。
fn cluster_finding(
    candidates: &[&Func],
    cluster: &[usize],
    tier: Tier,
    min_tokens: usize,
    overlap_threshold: f64,
) -> Finding {
    let first = candidates[cluster[0]];
    let others = &cluster[1..];

    let mut detail = format!(
        "重复代码簇：{} 个成员，最高档位 {}，其余位置 ",
        cluster.len(),
        tier.as_str()
    );
    let positions: Vec<String> = others
        .iter()
        .take(MAX_LISTED_POSITIONS)
        .map(|&index| {
            let func = candidates[index];
            format!("{}:{}-{}", func.file, func.start, func.end)
        })
        .collect();
    detail.push_str(&positions.join(", "));
    let hidden = others.len().saturating_sub(MAX_LISTED_POSITIONS);
    if hidden > 0 {
        detail.push_str(&format!("，另有 {hidden} 处"));
    }

    // 簇太大时位置列表只是抽样，档位与成员的对应关系变弱，置信度降级。
    let confidence = if cluster.len() > MAX_LISTED_POSITIONS {
        Confidence::Low
    } else {
        tier.confidence()
    };

    Finding {
        rule_id: "duplicate".to_string(),
        severity: tier.severity(),
        confidence,
        loc: Location {
            file: first.file.clone(),
            start: first.start,
            end: first.end,
        },
        evidence: Evidence {
            detail,
            threshold: Some(format!(
                "overlap >= {overlap_threshold:.2}, min_tokens = {min_tokens}"
            )),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::facts::Func;

    /// 30 个结构 token 的样板函数体，覆盖 fn/let/for/if/call 五种骨架。
    const BASE: [&str; 30] = [
        "fn", "ID", "(", ")", "{", "let", "ID", "=", "LIT", ";", "for", "ID", "in", "ID", "{",
        "if", "ID", ">", "LIT", "{", "ID", ".", "ID", "(", "ID", ")", ";", "}", "}", "}",
    ];

    fn tokens_of(source: &[&str]) -> Vec<String> {
        source.iter().map(|token| (*token).to_string()).collect()
    }

    fn func_with(file: &str, start: usize, token_bag: Vec<String>) -> Func {
        Func {
            file: file.to_string(),
            name: format!("f{start}"),
            start,
            end: start + 9,
            tokens: token_bag.len() as u32,
            token_bag,
            ..Default::default()
        }
    }

    fn func(file: &str, start: usize) -> Func {
        func_with(file, start, tokens_of(&BASE))
    }

    fn facts_with(funcs: Vec<Func>) -> Facts {
        Facts {
            funcs,
            ..Default::default()
        }
    }

    /// 默认灵敏度（s=0.5）下跑一遍：min_tokens=20、overlap=0.70，等价于首版行为。
    fn detect_default(facts: &Facts) -> Vec<Finding> {
        detect(facts, &Settings::new(0.5, facts))
    }

    #[test]
    fn exact_copies_are_not_lost_when_the_pair_budget_is_exceeded() {
        for n in [200, 201, 1000] {
            let facts = facts_with((1..=n).map(|i| func("copies.py", i)).collect());
            let (hits, coverage) = analyze(&facts, &Settings::new(0.5, &facts));
            assert_eq!(hits.len(), 1);
            assert!(hits[0].evidence.detail.contains(&format!("{n} 个成员")));
            assert_eq!(coverage.skipped_pairs, 0);
            assert_eq!(coverage.affected_funcs, 0);
        }
    }
    #[test]
    fn unexamined_candidates_are_reported() {
        let facts = facts_with(
            (1..=201)
                .map(|i| func_with("unique.py", i, vec![format!("token{i}"); 30]))
                .collect(),
        );
        let (hits, coverage) = analyze(&facts, &Settings::new(0.5, &facts));
        assert!(hits.is_empty());
        assert_eq!(coverage.skipped_pairs, 20100);
        assert_eq!(coverage.affected_funcs, 201);
    }

    #[test]
    fn shifts_consume_the_mismatch_budget_in_both_directions() {
        let left = tokens_of(&["a", "b", "c", "d", "e"]);
        let right = tokens_of(&["b", "c", "d", "e", "f"]);
        assert!(matches_shifted(&left, &right));
        assert!(matches_shifted(&right, &left));
        let too_far = tokens_of(&["c", "d", "e", "f", "g"]);
        assert!(!matches_shifted(&left, &too_far));
    }

    #[test]
    fn identical_body_yields_one_finding_at_first_location() {
        // 名字也相同才算 Type-1（可见性判据见 classify 的注释）。
        let mut left = func("a.rs", 10);
        left.name = "dup".to_string();
        let mut right = func("b.rs", 20);
        right.name = "dup".to_string();
        let facts = facts_with(vec![left, right]);
        let findings = detect_default(&facts);
        assert_eq!(findings.len(), 1);
        let finding = &findings[0];
        assert_eq!(finding.rule_id, "duplicate");
        assert_eq!(finding.loc.file, "a.rs");
        assert_eq!(finding.loc.start, 10);
        assert_eq!(finding.loc.end, 19);
        assert!(finding.evidence.detail.contains("2 个成员"));
        assert!(finding.evidence.detail.contains("identical"));
        assert!(finding.evidence.detail.contains("b.rs:20-29"));
        assert!(
            !finding.evidence.detail.contains("a.rs:10-19"),
            "loc 那个位置不应再重复出现在「其余位置」里"
        );
        assert_eq!(
            finding.evidence.threshold.as_deref(),
            Some("overlap >= 0.70, min_tokens = 20"),
            "阈值必须来自 s=0.5 的 Settings"
        );
    }

    #[test]
    fn same_body_different_names_is_renamed() {
        // 评审项 S1：归一化后完全一致、函数名不同 = 改名克隆，必须落 renamed 档。
        let facts = facts_with(vec![func("a.rs", 10), func("b.rs", 20)]);
        let findings = detect_default(&facts);
        assert_eq!(findings.len(), 1);
        assert!(
            findings[0].evidence.detail.contains("renamed"),
            "同一函数体、不同名字应为 renamed: {}",
            findings[0].evidence.detail
        );
    }

    #[test]
    fn twelve_token_functions_are_below_size_floor() {
        let facts = facts_with(vec![
            func_with("a.rs", 1, tokens_of(&BASE[0..12])),
            func_with("b.rs", 1, tokens_of(&BASE[0..12])),
        ]);
        assert!(detect_default(&facts).is_empty());
    }

    #[test]
    fn unrelated_thirty_token_functions_do_not_match() {
        let mut left = vec!["ID".to_string(); 9];
        left.extend((0..21).map(|index| format!("a{index}")));
        let mut right = vec!["ID".to_string(); 9];
        right.extend((0..21).map(|index| format!("b{index}")));
        let facts = facts_with(vec![
            func_with("a.rs", 1, left),
            func_with("b.rs", 1, right),
        ]);
        assert!(detect_default(&facts).is_empty());
    }

    #[test]
    fn few_token_edits_are_classified_renamed() {
        let mut edited = tokens_of(&BASE);
        edited[7] = "+=".to_string();
        edited[10] = "while".to_string();
        edited[15] = "switch".to_string();
        let facts = facts_with(vec![func("a.rs", 1), func_with("b.rs", 1, edited)]);
        let findings = detect_default(&facts);
        assert_eq!(findings.len(), 1);
        assert!(findings[0].evidence.detail.contains("renamed"));
        assert!(!findings[0].evidence.detail.contains("identical"));
    }

    #[test]
    fn middle_insertion_is_classified_modified() {
        let mut with_gap = tokens_of(&BASE[0..15]);
        with_gap.extend(tokens_of(&["while", "ID", "<", "LIT", ")"]));
        with_gap.extend(tokens_of(&BASE[15..]));
        let facts = facts_with(vec![func("a.rs", 1), func_with("b.rs", 1, with_gap)]);
        let findings = detect_default(&facts);
        assert_eq!(findings.len(), 1);
        assert!(findings[0].evidence.detail.contains("modified"));
    }

    #[test]
    fn adjacent_bucket_boundary_is_compared() {
        let mut longer = tokens_of(&["while", "ID"]);
        longer.extend(tokens_of(&BASE[0..29]));
        let facts = facts_with(vec![
            func_with("a.rs", 1, tokens_of(&BASE[0..29])),
            func_with("b.rs", 1, longer),
        ]);
        assert_eq!(detect_default(&facts).len(), 1);
    }

    #[test]
    fn empty_and_tiny_bags_do_not_panic() {
        let facts = facts_with(vec![
            func_with("a.rs", 1, Vec::new()),
            func_with("a.rs", 2, tokens_of(&["ID"])),
        ]);
        assert!(detect_default(&facts).is_empty());
    }

    #[test]
    fn findings_are_sorted_by_location() {
        // 两簇互不相干的重复：a.rs 一对、b.rs/c.rs 一对，排序后按位置稳定输出。
        let other: Vec<String> = (0..30).map(|index| format!("z{index}")).collect();
        let facts = facts_with(vec![
            func("b.rs", 10),
            func("c.rs", 20),
            func_with("a.rs", 5, other.clone()),
            func_with("a.rs", 100, other),
        ]);
        let findings = detect_default(&facts);
        assert_eq!(findings.len(), 2);
        assert!(findings
            .windows(2)
            .all(|pair| pair[0].sort_key() <= pair[1].sort_key()));
        assert_eq!(findings[0].loc.file, "a.rs");
        assert_eq!(findings[0].loc.start, 5);
        assert_eq!(findings[1].loc.file, "b.rs");
        assert_eq!(findings[1].loc.start, 10);
    }

    #[test]
    fn three_function_chain_forms_a_single_cluster() {
        // A~B、B~C 成链：并查集应把三函数并成一簇，只出一条 finding。
        let facts = facts_with(vec![func("a.rs", 1), func("b.rs", 10), func("c.rs", 20)]);
        let findings = detect_default(&facts);
        assert_eq!(findings.len(), 1, "链式重复必须并成一簇，而不是成对输出");
        let finding = &findings[0];
        assert_eq!(finding.loc.file, "a.rs");
        assert_eq!(finding.loc.start, 1);
        assert!(finding.evidence.detail.contains("3 个成员"));
        assert_eq!(
            finding.evidence.detail.matches(".rs:").count(),
            2,
            "3 个成员应列出 loc 之外的 2 个位置: {}",
            finding.evidence.detail
        );
        assert!(finding.evidence.detail.contains("b.rs:10-19"));
        assert!(finding.evidence.detail.contains("c.rs:20-29"));
    }

    #[test]
    fn disjoint_pairs_are_reported_as_separate_clusters() {
        // 两对互不相干：A~B 与 C~D，各成一簇、各出一条。
        let other: Vec<String> = (0..30).map(|index| format!("z{index}")).collect();
        let facts = facts_with(vec![
            func("a.rs", 1),
            func("b.rs", 5),
            func_with("c.rs", 9, other.clone()),
            func_with("d.rs", 13, other),
        ]);
        let findings = detect_default(&facts);
        assert_eq!(findings.len(), 2);
        assert_eq!(findings[0].loc.file, "a.rs");
        assert_eq!(findings[0].loc.start, 1);
        assert_eq!(findings[1].loc.file, "c.rs");
        assert_eq!(findings[1].loc.start, 9);
    }

    #[test]
    fn looser_sensitivity_reports_more_duplicates() {
        // 同一份 facts：松档 min_tokens=12/overlap=0.60 看得见 30 token 的重复，
        // 紧档 min_tokens=60 直接把它过滤掉。
        let facts = facts_with(vec![func("a.rs", 1), func("b.rs", 9)]);
        let loose = detect(&facts, &Settings::new(0.0, &facts));
        let tight = detect(&facts, &Settings::new(1.0, &facts));
        assert_eq!(loose.len(), 1, "松档应看见 30 token 的重复");
        assert!(
            tight.is_empty(),
            "紧档 min_tokens=60 应过滤掉 30 token 的函数"
        );

        let threshold = loose[0]
            .evidence
            .threshold
            .as_deref()
            .expect("duplicate finding 必须带阈值");
        assert!(
            threshold.contains("min_tokens = 12"),
            "阈值应来自 settings: {threshold}"
        );
        assert!(
            threshold.contains("overlap >= 0.60"),
            "阈值应来自 settings: {threshold}"
        );
    }

    #[test]
    fn large_cluster_caps_positions_and_lowers_confidence() {
        // 10 个成员：位置列表截断到 8 个，剩余用「另有 N 处」收口；置信度降为 low。
        let funcs: Vec<Func> = (0..10)
            .map(|index| func(&format!("m{index}.rs"), index * 10))
            .collect();
        let facts = facts_with(funcs);
        let findings = detect_default(&facts);
        assert_eq!(findings.len(), 1);
        let finding = &findings[0];
        assert_eq!(
            finding.confidence,
            Confidence::Low,
            "簇成员超过 8 个时降为 low"
        );
        assert!(finding.evidence.detail.contains("10 个成员"));
        assert!(finding.evidence.detail.contains("另有 1 处"));
        assert_eq!(
            finding.evidence.detail.matches(".rs:").count(),
            8,
            "位置列表最多 8 个: {}",
            finding.evidence.detail
        );
    }
}
