---
status: done
---

# 扫描信息质量提升 Design Delta

## Context

基线 `design.md` 的 D6 规定「阈值取仓库内分位数」，实现里是写死的组合：`rules.rs` 的 `Thresholds::from_facts` 固定 P95 + 下限，`graph.rs` 固定 P90，`clones.rs` 固定 `min_tokens=20`/`overlap=0.70`。`docs/arch.md` §4.1 的分层不变（`cli → lang → core`），本次只动 `core` 内的阈值来源、已知入口签名、`facts` 两个字段与报告 schema。

`delta-spec.md` 的六条需求落点：

| 需求 | 落点 |
|---|---|
| 灵敏度参数 | `crates/cli/src/main.rs`（参数与校验） |
| 阈值随灵敏度插值 | 新增 `crates/core/src/settings.rs`；`rules`/`clones`/`graph` 改为读 `Settings` |
| 坏味道规则（MODIFIED） | `crates/core/src/rules.rs` 的 `Thresholds` |
| 重复检测（MODIFIED） | `crates/core/src/clones.rs`（簇合并 + 阈值参数化） |
| 报告输出（MODIFIED） | `crates/core/src/report.rs`（version 2、`sensitivity`、`thresholds`） |
| 测试数据与回归（MODIFIED） | `testdata/labels/expected.json`、`scripts/compare_sensitivity.py` |

## Scope

按 `delta-spec.md` 的 ADDED 2 条 + MODIFIED 4 条推进，不删不改其余六条基线的语义。`--sensitivity` 缺省 0.5 时，除 `version` 与 duplicate 形状外，输出与首版逐字节一致——这是本轮的**核心验收判据**，也是回滚的锚点。

## Changes

| 实现单元 | 新增/修改 | 内容 | 对应需求 |
|---|---|---|---|
| `crates/core/src/settings.rs` | 新增 | `Settings`（`sensitivity` + 每规则 `Range{loose, tight}`）、`Settings::new(s, &Facts)`、`percentile()`/`floor()` 插值、`RuleThreshold` 列表（供 summary 输出） | 阈值随灵敏度插值 / 报告输出 |
| `crates/core/src/rules.rs` | 修改 | `Thresholds::from_facts(facts)` → `Thresholds::from_settings(&Settings)`；`evaluate(&Facts, &Settings)`；`unused_abstraction` 增加 `in_trait_impl`/`is_public`/单行豁免 | 坏味道规则 / 未使用符号收窄 |
| `crates/core/src/clones.rs` | 修改 | `detect(&Facts, &Settings)`；`min_tokens`/`overlap` 改为从 `Settings` 取；新增簇合并（并查集 → 每簇一条） | 重复检测 |
| `crates/core/src/graph.rs` | 修改 | `detect(&Facts, &Settings)`；hub/神组件分位数改为 `Settings.percentile("architecture")` | 阈值随灵敏度插值 |
| `crates/core/src/facts.rs` | 修改 | `Func` 增加 `in_trait_impl: bool`、`is_public: bool`（serde 默认 false） | 未使用符号收窄 |
| `crates/core/src/report.rs` | 修改 | `SCHEMA_VERSION = 2`；`Summary` 增加 `sensitivity: f64`、`thresholds`（`RuleThreshold` 列表） | 报告输出 |
| `crates/lang/src/extractor/rust.rs` | 修改 | 填 `in_trait_impl`（`impl_item` 有 `trait` 字段）与 `is_public`（`visibility_modifier`） | 未使用符号收窄 |
| `crates/cli/src/main.rs` | 修改 | `--sensitivity`（默认 0.5，越界退出 2）；构造 `Settings` 并传给三处分析；summary 填入 sensitivity 与 thresholds | 灵敏度参数 / 报告输出 |
| `testdata/labels/expected.json` | 新增 | 人工标注：`true_positives` / `false_positives` 两组（≥30 条），锚点 = `rule_id + file + line` | 测试数据与回归 |
| `scripts/compare_sensitivity.py` | 新增 | 跑 0.0/0.5/1.0 三档，打印条数、TP 命中数、FP 重现数 | 测试数据与回归 |

### df-simple 简化拷问

| 构件 | 删掉后失败的验收判据 | 结论 |
|---|---|---|
| `settings.rs`（独立模块） | 「阈值随灵敏度插值」的两个场景与「阈值可追溯」 | 保留；曾考虑塞进 `report.rs`，但 `rules`/`clones`/`graph` 都要读它，放报告层会造成反向依赖 |
| `Func.in_trait_impl` / `is_public` | 「未使用符号收窄」需要可观测判据，靠命名猜无法验证 | 保留；只有 Rust 填值，其余语言 false——**这不是"为将来预留"，是当前的已知局限**，写进 README |
| `Range{loose, tight}` 结构体 | 每规则两端若不结构化成数据，插值逻辑会散成 8 处 `match` | 保留；它是插值的唯一输入 |
| `RuleThreshold`（输出用） | 「summary 写每规则实际阈值」场景 | 保留；与 `Range` 分开是因为一个是输入、一个是输出快照 |
| 簇的并查集 | 「一个函数只报一条」场景 | 保留；用 `BTreeMap` 手写并查集（键值是 usize 下标），不引入 `petgraph` 的 union-find |
| `compare_sensitivity.py` | 「三档对比可复现」场景 | 保留；与 `update_golden.py` 分开，因为一个改文件、一个只读打印 |

净减少概念数 0；净新增 1 个模块 + 2 个字段 + 1 个输出结构 + 1 个脚本，每个都能指到判据。

## Baseline Diff

| 基线文件 | 章节 | 变成什么 |
|---|---|---|
| `specs/spec.md` | 坏味道规则 / 重复检测 / 报告输出 / 测试数据与回归 | 用 `delta-spec.md` 的 MODIFIED 正文替换整节；新增「灵敏度参数」「阈值随灵敏度插值」两节（按 `## MODIFIED` / `## ADDED` 顺序插入到坏味道规则之前） |
| `specs/design.md` | D6 | 补一句「分位数与下限都随 `--sensitivity` 在端点间插值，0.5 为基线值」 |
| `specs/design.md` | Decisions | 新增 D11（单一灵敏度旋钮 + 两端插值）、D12（重复按簇合并，loc 指簇内首处）、D13（`Func` 增加 impl/pub 两个可见性事实，仅 Rust 填值） |
| `docs/arch.md` | §4.1 模块图 | `core` 下新增 `settings` 节点；`rules`/`clones`/`graph` 的箭头来源改为 `settings` |
| `docs/arch.md` | §5.1 时序图 | 在 `scan` 之后、`symbols` 之前插入「构造 Settings」一步 |
| `docs/arch.md` | §6.1 实体图 | `FUNC` 增加 `in_trait_impl`/`is_public` 两个属性注释 |
| `docs/arch.md` | §9.3 技术债台账 | 划掉「阈值写死」相关条目；补「非 Rust 语言的 impl/pub 事实恒为 false」新条目 |
| `README.md` | 用法 / 规则清单 / 能力边界 | 新增 `--sensitivity` 用法与三档对比表；规则表补「阈值随档位在两端间插值」；能力边界补「非 Rust 的可见性事实未实现」 |

## Risks / Rollback

| 风险 | 触发 | 应对 |
|---|---|---|
| 端点初值靠拍 | 0.0/1.0 数字不合理，导致某档全空或全爆 | 端点写进 README 表格并标注「可调」；三档对比脚本给出条数，若某档 finding 数为 0 视为不通过 |
| JSON 破坏性变更 | `version` 1→2、duplicate 形状变化 | 在 README 的能力边界里点名；golden 全量重生并人工复核 diff |
| 簇合并把无关代码连成一片 | 链式合并（A~B、B~C）在样板密集的仓库里形成大簇 | evidence 里注明「簇内 N 个成员，链式合并」；簇超过 8 个成员时降 confidence 到 low |
| 插值让阈值非整数 | 分位数插值后秩号可能落在同一元素上，三档无差异 | 分位数按 `round` 取秩号，并在 `thresholds` 里输出生效值；三档对比若完全一样则调端点 |
| 非 Rust 语言无法豁免 trait/pub | 用户对 Go/Java 扫描仍看到 trait/接口实现被当无用 | README 能力边界点名；后续 US 再做（不本轮顺手扩） |

回滚：删除 `settings.rs` 与两处 schema 字段、把三个 `detect` 签名改回无参即可恢复首版；`Func` 两个 bool 字段有 serde 默认值，旧 JSON 仍可读。全部改动集中在 `core` 与 `cli`，`lang` 只有 Rust extractor 的两行赋值。
