---
status: done
---

# 噪声源治理 Spec Delta

## Purpose

上一轮证明噪声不在阈值而在判据：134 条 `unused_abstraction` 里 123 条是测试函数、14 条是宏里用到的函数；26 条 `feature_envy` 全是「import 多」的同义反复。本轮只改判据与支撑事实，不动阈值、不动 schema。

## MODIFIED Requirements

### Requirement: 结构事实抽取

基线规定：每个函数记录文件、起止行、参数数、分支数、认知复杂度、token 数。本次改为：额外记录 `in_test_module`（是否属于测试代码）、`self_field_access` / `other_field_access`（访问自身/他人字段的次数）；八种语言按各自惯例填值，无法识别的语言填 0 并在 README 记为已知局限。

#### Scenario: 测试模块被标记

- **WHEN** 某 Rust 函数位于 `#[cfg(test)]` 覆盖的模块内
- **THEN** 该函数的 `in_test_module` 为 true

#### Scenario: 字段访问被计数

- **WHEN** 某函数体里出现 `self.total += other.amount`
- **THEN** 该函数的 `self_field_access` ≥1 且 `other_field_access` ≥1

#### Scenario: 宏内引用不丢

- **WHEN** 某函数只被 `format!("{}", helper())` 这样的宏调用使用
- **THEN** `helper` 出现在 `facts.calls` 里（来自 `token_tree` 的标识符）

### Requirement: 坏味道规则

基线规定：`unused_abstraction` 按「名字在所有调用点里 0 命中」判定，`feature_envy` 用「跨模块 import 占比」近似。本次改为：`unused_abstraction` 豁免 `in_test_module` 的函数；`feature_envy` 改用「访问他人字段次数 > 访问自身字段次数且总访问 ≥3 次」，`evidence` 带双方计数。

#### Scenario: 测试函数不报死代码

- **WHEN** 某测试模块里的函数在生产代码里零调用
- **THEN** 不输出 `unused_abstraction`

#### Scenario: 宏里用到的函数不报死代码

- **WHEN** 某函数只在 `assert_eq!`/`format!` 的实参里被调用
- **THEN** 不输出 `unused_abstraction`

#### Scenario: 特性依恋要求字段级证据

- **WHEN** 某方法的 `other_field_access` 为 5、`self_field_access` 为 0
- **THEN** 输出 `feature_envy`，`evidence.detail` 写明 `other=5`、`self=0`、阈值来源

#### Scenario: 只读自身字段不报

- **WHEN** 某方法的 `other_field_access` 为 0
- **THEN** 不输出 `feature_envy`

### Requirement: 测试数据与回归

基线规定：`testdata` 提供八语言样例、复杂工程与人工标注集。本次改为：标注集之外再固定一条回归判据——本仓自扫时 `unused_abstraction` 条数 ≤20，且标注集里的 5 条宏误报全部消失。

#### Scenario: 噪声条数回归

- **WHEN** 对 `crates/` 以 `--sensitivity 0.5` 运行分析
- **THEN** `unused_abstraction` 的 finding 数不超过 20

## Impact

- **兼容性**：报告 `version` 仍为 2，`summary` 形状不变；`--dump-facts` 的 `facts.funcs[]` 增加三个键，旧的消费方需容忍新字段（JSON 消费者天然容忍）。
- **基线其余部分不动**：语言识别、扫描范围、并行确定性、符号解析、报告输出、灵敏度与阈值插值都不变。
- **golden 需要重生**：`unused_abstraction` 与 `feature_envy` 的条数会变；golden 记录的是 finding 集合，因此必红一次。
- **假设**：八语言 `in_test_module` 的启发式覆盖率不等（Go/Java/JS 的文件名规则在本仓无样本），只承诺「Rust 精确、其余尽力」。
