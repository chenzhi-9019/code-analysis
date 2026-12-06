---
status: done
---

# 噪声源治理 Design Delta

## Context

`delta-spec.md` 的三条 MODIFIED 都要落在「事实层 + 规则层」：`Func` 补三个字段，八个 extractor 负责填，`rules.rs` 只改两条判据。架构分层（`cli → lang → core`）与报告 schema 都不动；上一轮刚定稿的 `settings.rs` 完全不碰。

现有事实（实读代码）：`facts.rs` 的 `Func` 有 11 个字段（含上一轮加的 `in_trait_impl`/`is_public`）；`extractor/mod.rs` 已有 `walk`/`text`/`collect_tokens_with`/`collect_calls`/`score_complexity`/`count_params` 六个公共函数；`rules.rs` 的 `unused_abstraction` 走 `facts.calls`，`feature_envy` 走 `facts.refers` 的跨模块占比。

## Scope

按 `delta-spec.md` 的三条 MODIFIED 推进：事实层加字段、extractor 填值、规则改判据、回归加硬指标。不改阈值表（`settings.rs` 只增一个 `feature_envy.min_accesses` 键，默认 3）。

## Changes

| 实现单元 | 新增/修改 | 内容 | 对应需求 |
|---|---|---|---|
| `crates/core/src/facts.rs` | 修改 | `Func` 增加 `in_test_module: bool`、`self_field_access: u32`、`other_field_access: u32`，均 `#[serde(default)]` | 结构事实抽取 |
| `crates/lang/src/extractor/mod.rs` | 修改 | 新增 `is_test_path(path) -> bool`（文件名含 `test`/`spec`）、`count_field_access(node, src, test_ctx) -> (u32,u32)` 两个公共函数；`collect_calls` 增加 `token_tree` 内的 identifier 收集 | 结构事实抽取 |
| `crates/lang/src/extractor/rust.rs` | 修改 | `#[cfg(test)]` 覆盖 item 标 `in_test_module`；`field_expression` 按接收者 `self` 前缀分自他 | 结构事实抽取 |
| `crates/lang/src/extractor/{c,cpp,go,java,js,python,ts}.rs` | 修改 | 填 `in_test_module`（文件路径 + 语言惯例）与字段访问计数（各自成员访问节点） | 结构事实抽取 |
| `crates/core/src/settings.rs` | 修改 | 新增键 `feature_envy.min_accesses`（三段 2/3/5） | 坏味道规则 |
| `crates/core/src/rules.rs` | 修改 | `unused_abstraction` 增加 `in_test_module` 豁免；`feature_envy` 改为 `other > self && total >= min_accesses` | 坏味道规则 |
| `crates/cli/tests/integration.rs` | 修改 | 新增「本仓 unused_abstraction ≤20」的端到端回归 | 测试数据与回归 |
| `testdata/golden/*` | 修改 | 重生（两条规则条数变化） | 测试数据与回归 |
| `README.md` | 修改 | 能力边界补三条：宏内 identifier 计入 calls 会掩盖真死代码、非 Rust 的测试/字段启发式、字段访问只记最外层 | 结构事实抽取 / 坏味道规则 |

### df-simple 简化拷问

| 构件 | 删掉后失败的验收判据 | 结论 |
|---|---|---|
| `in_test_module` 字段 | 「测试函数不报死代码」与「本仓 ≤20 条」两个场景 | 保留；没有它只能靠文件名，而本仓的内联测试不在独立文件里 |
| 两个字段访问计数 | 「特性依恋要求字段级证据」 | 保留；只用一个「差值」会丢 evidence 里的双方数字 |
| `is_test_path` 公共函数 | 七个语言的 `in_test_module` 要各写一遍同样的路径判定 | 保留；这是唯一被八处复用的判定 |
| `settings` 新增 `feature_envy.min_accesses` 键 | 「≥3 次」若写死，就违背上一轮「阈值不许散落」的纪律 | 保留；三段端点 2/3/5，0.5 正好是 3 |
| `collect_calls` 里的 token_tree 分支 | 「宏里用到的函数不报死代码」 | 保留；这是 14 条误报的直接来源 |

净减少 0；净新增 3 字段 + 2 公共函数 + 1 阈值键，每个都能指到判据。

## Baseline Diff

| 基线文件 | 章节 | 变成什么 |
|---|---|---|
| `specs/spec.md` | 结构事实抽取 / 坏味道规则 / 测试数据与回归 | 用 delta 的三节替换对应 Requirement 正文与场景 |
| `specs/design.md` | Decisions | 新增 D14（测试模块与字段访问作为事实，不引入类型推断）、D15（宏内 identifier 计为「被提到」，代价是真死代码可能被掩盖） |
| `docs/arch.md` | §6.1 核心实体 | `FUNC` 增加三个属性 |
| `docs/arch.md` | §9.3 技术债台账 | 划掉「宏 token tree 抽不到」「测试模块未识别」两条；`feature_envy` 条目改为「字段归属按 self/this 前缀判断」 |
| `README.md` | 能力边界 | 补三条局限（宏掩盖死代码、非 Rust 启发式、链式只记最外层） |

## Risks / Rollback

| 风险 | 触发 | 应对 |
|---|---|---|
| 宏内 identifier 掩盖真死代码 | 名字在宏里被提到的私有函数不再报 | README 明写这条取舍；需要严格模式时可后续加 `--no-macro-refs` 开关（本轮不做） |
| 字段归属误判 | 接收者是局部变量别名（`let s = self; s.x`）时被算成「他人」 | 只按文本前缀判断，误判率写在 README；真值需要类型推断，明确不做 |
| 七语言改动面大 | 六个 extractor 各加启发式，容易写出不一致的口径 | 路径判定集中在 `is_test_path`；每语言只填「文件路径 + 函数名前缀」两类信号，不做语法级判定 |
| golden 全红 | 两条规则条数变化 | 重生后逐份 diff；`# 条数下降` 是预期，若某份上升要查原因 |

回滚：删三个字段与两条判据改动，`is_test_path`/`count_field_access` 一并删除即可回到上一轮；字段带 serde 默认值，旧 JSON 双向可读。
