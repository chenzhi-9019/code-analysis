---
status: done
---

# 扫描信息质量提升 增量架构分析

## 变更背景

把写死的阈值换成「一个 0~1 的旋钮驱动每规则两端插值」，并把重复检测从成对输出改成按簇合并。需求见 `delta-spec.md`（ADDED 2 / MODIFIED 4），实现单元见 `delta-design.md` 的 `## Changes`。

事实源是实读代码：`rules.rs:195`/`clones.rs:90`/`graph.rs:31` 三个入口当前都是 `pub fn xxx(facts: &Facts)`，`report.rs:10` 是 `SCHEMA_VERSION: u32 = 1`，`main.rs:83` 的 `run(dir, workers, fail_on, dump_facts)`，`facts.rs` 的 `Func` 有 9 个字段、无可见性信息。

## 待修改模块

| 模块 | 现有职责 | 本次改动 | 影响面 |
|---|---|---|---|
| `crates/core/src/settings.rs`（新增） | 无 | `Settings`（sensitivity + 每规则 `Range`）、`Settings::new(s, &Facts)`、插值、`RuleThreshold` 输出快照 | 被 cli/rules/clones/graph 读取，只依赖 `metrics::percentile` 与 `facts::Facts` |
| `crates/core/src/rules.rs` | `evaluate(&Facts)`，`Thresholds::from_facts` 内部算 P95+下限 | 改为 `evaluate(&Facts, &Settings)`；`Thresholds::from_settings`；`unused_abstraction` 增加 impl/pub/单行豁免 | 公共接口签名变化，唯一调用方是 cli |
| `crates/core/src/clones.rs` | `detect(&Facts)`，成对输出，`MIN_TOKENS=20`/`OVERLAP=0.70` 常量 | `detect(&Facts, &Settings)`；阈值从 Settings 取；新增并查集簇合并，每簇一条 | 输出条数数量级变化，形状变化 |
| `crates/core/src/graph.rs` | `detect(&Facts)`，hub/神组件固定 P90 | `detect(&Facts, &Settings)`；分位数改为 `Settings` 提供 | 签名变化 |
| `crates/core/src/facts.rs` | `Func` 9 个字段 | 增加 `in_trait_impl: bool`、`is_public: bool`（serde 默认 false） | `--dump-facts` 输出形状变化，旧 JSON 仍可反序列化 |
| `crates/core/src/report.rs` | `SCHEMA_VERSION=1`，`Summary` 14 个字段 | `SCHEMA_VERSION=2`；`Summary` 增加 `sensitivity`、`thresholds` | 破坏性 schema 变更 |
| `crates/core/src/lib.rs` | 声明 8 个模块 | 增加 `pub mod settings;` 与 `pub use settings::{Settings, RuleThreshold};` | 导出面扩大一项 |
| `crates/cli/src/main.rs` | `run(dir, workers, fail_on, dump_facts)` | 增加 `--sensitivity`、构造 `Settings`、把灵敏度与阈值写进 summary | 对外用法新增一个参数 |
| `crates/lang/src/extractor/rust.rs` | 抽 `Func`，不填可见性 | 填 `in_trait_impl`（`impl_item` 的 `trait` 字段）与 `is_public`（`visibility_modifier`） | 只影响 Rust 的 facts 内容 |

## 直接关联模块

| 模块 | 与待改模块的关系 | 本次是否要动 | 理由 |
|---|---|---|---|
| `crates/core/src/metrics.rs` | `Settings` 调 `percentile` 做插值 | 否 | 函数签名不变，最近秩语义不变 |
| `crates/lang/src/parser.rs` | 产出 `ExtractOutput` 交给 cli | 否 | 结构体字段不变（`facts` 内部字段扩充不影响外层形状） |
| `crates/lang/src/extractor/{c,cpp,go,java,js,python,ts}.rs` | 同层兄弟 extractor | 否 | 不填新字段，默认 false；README 记为已知局限 |
| `crates/cli/tests/integration.rs` | 断言 golden 与 CLI 行为 | 否（由 solver 的测试任务覆盖） | 属于测试资产，不在本轮架构改动范围 |

依赖方向：`cli → lang → core` 不变；`core` 内部新增 `rules/clones/graph → settings → metrics` 一条单向引用，无环。

## 接口与依赖变化

| 接口 | 变化 | 谁实现 | 谁调用 |
|---|---|---|---|
| `core::settings::Settings` | 新增：`new(sensitivity: f64, facts: &Facts)`、`percentile(&str) -> f64`、`floor(&str) -> f64`、`thresholds()` 返回 `RuleThreshold` 列表 | core | cli、rules、clones、graph |
| `core::settings::RuleThreshold` | 新增：`rule_id`/`percentile`/`floor`/`effective`，序列化进 summary | core | report |
| `rules::evaluate` | `(&Facts)` → `(&Facts, &Settings)` | core | cli |
| `clones::detect` | `(&Facts)` → `(&Facts, &Settings)` | core | cli |
| `graph::detect` | `(&Facts)` → `(&Facts, &Settings)` | core | cli |
| `report::Summary` | 增加 `sensitivity`、`thresholds`；`SCHEMA_VERSION` 1→2 | core | cli |
| `facts::Func` | 增加 `in_trait_impl`、`is_public` | core 定义、lang 填值 | rules、report（dump） |
| CLI 契约 | 增加 `--sensitivity F64`（0..1，默认 0.5） | cli | 用户 / CI |

## 时序图（必需）

```mermaid
sequenceDiagram
    participant U as 用户
    participant CLI as crates/cli
    participant SCAN as core::scan
    participant LANG as lang::parser
    participant SET as core::settings
    participant AN as core::rules/clones/graph
    participant REP as core::report
    U->>CLI: code-analy --dir R --sensitivity 0.7
    CLI->>SCAN: 枚举文件
    CLI->>LANG: extract_files(files, workers)
    LANG-->>CLI: Facts + imports/defs + calls
    CLI->>SET: Settings::new(0.7, &facts)
    SET->>SET: 每规则 percentile/floor 插值
    SET-->>CLI: Settings + 阈值列表
    CLI->>AN: evaluate / detect(&facts, &settings)
    AN-->>REP: findings（duplicate 已按簇合并）
    CLI->>REP: 填 summary.sensitivity 与 summary.thresholds
    REP-->>U: stdout JSON(version=2) + stderr 摘要 + 退出码
```

## UML 图（必需）

```mermaid
classDiagram
    class Settings {
        +f64 sensitivity
        +Range percentile_defaults
        +new(sensitivity, facts) Settings
        +percentile(rule) f64
        +floor(rule) f64
        +thresholds() Vec~RuleThreshold~
    }
    class RuleThreshold {
        +String rule_id
        +f64 percentile
        +f64 floor
        +f64 effective
    }
    class Range {
        +f64 loose
        +f64 tight
        +at(s) f64
    }
    class Summary {
        +f64 sensitivity
        +Vec~RuleThreshold~ thresholds
        +BTreeMap files_by_language
    }
    class Func {
        +bool in_trait_impl
        +bool is_public
    }
    Settings *-- Range
    Settings --> RuleThreshold : 产出
    Summary *-- RuleThreshold : 序列化
    Func ..> Settings : 提供分布
```

## 对整体架构的影响

- **分层**：不变（`cli → lang → core`），`core` 内部新增 `settings` 这一层「阈值计算」，把原先散在 rules/clones/graph 里的常数集中到一处。
- **依赖方向**：`rules/clones/graph → settings → metrics`，单向无环；`settings` 不反向依赖任何分析模块。
- **部署形态**：不变，仍是单机 CLI。
- **超出本次的结构变化**：无。二跳以上的模块（`symbols`、`report` 的渲染细节、`testdata`）只在测试资产层面受影响。

## 风险与回滚

| 风险 | 连带影响 | 应对 |
|---|---|---|
| 三个 `detect` 签名变化 | 任何外部按旧签名调用会编译失败 | 本仓库唯一调用方是 `cli/src/main.rs`；作为破坏性变更写进 README |
| `Func` 增两字段 | `--dump-facts` 输出变大；golden 若含 facts 会红 | golden 本就不含 facts（只比 6 个 finding 字段） |
| 簇合并改变 duplicate 形状 | 下游按“一对一条”解析会错位 | `version` 升到 2，README 点名 |
| `settings` 成为新的集中点 | 若插值逻辑写错，三处同时错 | `Settings` 纯函数可单测：同一 facts + 同一 s 的结果可断言，不依赖 IO |

回滚：删除 `settings.rs`、把三个入口改回无参、`Summary` 去掉两个字段、`SCHEMA_VERSION` 回 1、`Func` 两字段删除；`Func` 字段有 serde 默认值，旧 JSON 双向可读，回滚不会留下不可解析的数据。
