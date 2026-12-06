---
status: done
---

# 噪声源治理 增量架构分析

## 变更背景

两条规则换判据，判据需要新的事实支撑，事实由八个 extractor 产出。需求见 `delta-spec.md`（MODIFIED 3），实现单元见 `delta-design.md` 的 `## Changes`。事实源为实读代码：`Func` 现有 11 个字段、`extractor/mod.rs` 已有 6 个公共函数、`rules.rs` 的两条规则分别走 `facts.calls` 与 `facts.refers`。

## 待修改模块

| 模块 | 现有职责 | 本次改动 | 影响面 |
|---|---|---|---|
| `crates/core/src/facts.rs` | `Func` 11 字段 | 增加 `in_test_module`、`self_field_access`、`other_field_access`（serde 默认） | `--dump-facts` 形状扩展 |
| `crates/lang/src/extractor/mod.rs` | 6 个公共函数 | 新增 `is_test_path`、`count_field_access`；`collect_calls` 增加 token_tree 分支 | 七个 extractor 复用 |
| `crates/lang/src/extractor/rust.rs` | 抽 Func、填 `in_trait_impl`/`is_public` | 填测试模块标记与字段访问计数 | 只影响 Rust facts 内容 |
| `crates/lang/src/extractor/{c,cpp,go,java,js,python,ts}.rs` | 各自抽 Func | 填三个新字段（启发式） | 七个文件，改动集中在 Func 字面量与一处统计 |
| `crates/core/src/rules.rs` | `unused_abstraction`、`feature_envy` | 前者加测试模块豁免；后者换字段级判据 | 两条规则的输出条数变化 |
| `crates/core/src/settings.rs` | 11 条阈值 | 新增 `feature_envy.min_accesses`（2/3/5） | summary.thresholds 变为 12 条 |

## 直接关联模块

| 模块 | 与待改模块的关系 | 本次是否要动 | 理由 |
|---|---|---|---|
| `crates/lang/src/parser.rs` | 汇总 `ExtractOutput` | 否 | `FileFacts` 形状不变，只是 `Func` 内部字段变多 |
| `crates/core/src/report.rs` | 消费 `Finding`/`Summary` | 否 | `version` 与 summary 结构不变；thresholds 多一条由数据驱动 |
| `crates/core/src/clones.rs` / `graph.rs` | 同层分析模块 | 否 | 不读新字段 |
| `testdata/golden/*` | 回归基线 | 否（由 T7 重生） | 属测试资产 |

依赖方向不变：`cli → lang → core`；`core` 内部仍是 `rules → facts/settings`。

## 接口与依赖变化

| 接口 | 变化 | 谁实现 | 谁调用 |
|---|---|---|---|
| `facts::Func` | 增加三个字段（`bool` + 两个 `u32`） | core 定义、lang 填值 | `rules`（两条规则）、report（dump） |
| `extractor::is_test_path` | 新增：按文件路径判定测试代码 | lang | 七个 extractor |
| `extractor::count_field_access` | 新增：按语言给的成员访问节点统计自/他字段访问 | lang | 七个 extractor |
| `extractor::collect_calls` | 扩展：额外收集 `token_tree` 内的 identifier | lang | Rust extractor（其余语言暂不传 macro 节点） |
| `settings::Settings` | 新增键 `feature_envy.min_accesses` | core | `rules::feature_envy` |

## 时序图（必需）

```mermaid
sequenceDiagram
    participant CLI as crates/cli
    participant PAR as lang::parser
    participant EX as lang::extractor
    participant RUL as core::rules
    participant REP as core::report
    CLI->>PAR: extract_files(files, workers)
    PAR->>EX: extract(module_id, src, tree)
    EX->>EX: in_test_module（路径/属性/注解）
    EX->>EX: count_field_access(self vs other)
    EX->>EX: collect_calls + token_tree identifiers
    EX-->>PAR: Func（含三个新字段）
    PAR-->>CLI: Facts
    CLI->>RUL: evaluate(&facts, &settings)
    RUL->>RUL: unused_abstraction 豁免 in_test_module
    RUL->>RUL: feature_envy: other > self && total >= min_accesses
    RUL-->>REP: findings
```

## UML 图（必需）

```mermaid
classDiagram
    class Func {
        +String file
        +usize start
        +usize end
        +u32 params
        +u32 tokens
        +bool in_trait_impl
        +bool is_public
        +bool in_test_module
        +u32 self_field_access
        +u32 other_field_access
    }
    class ExtractorHelpers {
        +is_test_path(path) bool
        +count_field_access(node, src, kinds) Tuple
        +collect_calls(root, src, module_id, kinds) Vec
    }
    class Rules {
        +unused_abstraction(facts, settings) Vec
        +feature_envy(facts, settings) Vec
    }
    ExtractorHelpers ..> Func : 填三个字段
    Rules ..> Func : 读 in_test_module / 字段访问计数
```

## 对整体架构的影响

- **分层**：不变。
- **依赖方向**：不变；新增的两个公共函数放在 `extractor/mod.rs`，由同层 extractor 复用，不引入新 crate 依赖。
- **部署形态**：不变。
- **数据契约**：`--dump-facts` 的 `facts.funcs[]` 增加三个键，属向后兼容扩展；`summary.thresholds` 从 11 条变 12 条（多一条 `feature_envy.min_accesses`），消费方按 `rule_id` 取值不受影响。

## 风险与回滚

| 风险 | 连带影响 | 应对 |
|---|---|---|
| 宏内 identifier 掩盖真死代码 | 私有无用函数不再被报 | README 明写；`Settings` 里不提供开关（避免又变成旋钮） |
| 七语言启发式不一致 | 同一仓库不同语言死代码判定宽严不同 | 路径判定集中在一个函数；每语言只接两类信号；README 列明 |
| `feature_envy` 条数骤降 | 从 26 条变几条，用户可能以为规则失效 | `evidence.detail` 写清 `other/self` 计数与阈值，便于核对 |
| golden 全红 | 回归噪声 | 逐份 diff，只允许条数下降；上升即视为 bug |

回滚：三个字段有 serde 默认值，删除字段与两条判据改动即可恢复；`settings` 的 12 条阈值对旧消费方仍是「按 key 取」。
