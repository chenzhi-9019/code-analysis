---
status: done
---

# 扫描信息质量提升 Spec Delta

## Purpose

首版把阈值写死在代码里，用户既不能放宽也不能收紧；重复检测按对罗列，208 条配对淹没了其余 171 条结果；`unused_abstraction` 把 trait 实现与公开 API 也算成「没人用」。本次给「判多严」一个 0~1 的旋钮，把重复按簇合并，并收窄未使用符号的判据——目标是让同一份扫描结果从「12.2 条/文件读不下去」变成「调一档就能读」。

## ADDED Requirements

### Requirement: 灵敏度参数

分析器 SHALL 接受 `--sensitivity` 参数（浮点，取值 0.0–1.0，默认 0.5），并把越界值与非数字交给参数层拒绝。

#### Scenario: 默认值

- **WHEN** 不传 `--sensitivity`
- **THEN** 生效值为 0.5，且输出与首版（未引入该参数时）逐字节一致

#### Scenario: 越界被拒绝

- **WHEN** 传 `--sensitivity 1.5` 或 `--sensitivity -0.1`
- **THEN** 进程以退出码 2 结束，stderr 指出取值范围

### Requirement: 阈值随灵敏度插值

分析器 SHALL 为每条带阈值的规则声明「分位数端点」与「绝对下限端点」，按灵敏度线性插值得到本次生效阈值；0.0 取最松端（分位数 P80 + 最小下限），1.0 取最紧端（P99 + 高下限）。

#### Scenario: 最松端

- **WHEN** 以 `--sensitivity 0.0` 运行
- **THEN** 分位数取 P80，长函数的绝对下限取两端中的最小值，命中的 finding 数不少于 0.5 档

#### Scenario: 最紧端

- **WHEN** 以 `--sensitivity 1.0` 运行
- **THEN** 分位数取 P99 且绝对下限取最高端，命中的 finding 数不多于 0.5 档

## MODIFIED Requirements

### Requirement: 坏味道规则

基线规定：阈值统一取「仓库内分位数 + 绝对下限」的固定组合（如 `max(P95, 7)`）。本次改为：组合不变，但**分位数与下限的取值随 `--sensitivity` 在两个端点之间插值**；`evidence.threshold` 里仍须写明本次生效值与所用分位数。

#### Scenario: 阈值随档位变化

- **WHEN** 同一函数（8 个参数）分别在 `--sensitivity 0.0` 与 `--sensitivity 1.0` 下扫描
- **THEN** 两次输出的 `evidence.threshold` 里生效值不同，且至少一档不再报 `too_many_args`

### Requirement: 重复检测

基线规定：按对输出候选重复（一条 finding 一对位置），三档 `identical`/`renamed`/`modified`。本次改为**按簇合并**：同一函数参与的多对重复合并为一条 finding，`loc` 指向簇内按 `(file, start)` 最小的一处，`evidence` 列出其余全部位置与簇内最高档位；档位语义不变。

#### Scenario: 一个函数只报一条

- **WHEN** 函数 `f` 与另外 3 个函数各构成一对重复
- **THEN** 输出恰好一条 `duplicate` finding，`loc` 指向这 4 个函数中位置最小的一处，`evidence` 里出现 3 个配对位置

### Requirement: 报告输出

基线规定：`version` 为 1，`summary` 含文件数、错误数、分布统计。本次改为：`version` 升到 **2**，`summary` 追加 `sensitivity`（本次生效值）与 `thresholds`（每规则一条，含 `percentile`、`floor`、`effective`）。

#### Scenario: 阈值可追溯

- **WHEN** 以 `--sensitivity 0.7` 运行
- **THEN** `summary.sensitivity` 为 0.7，`summary.thresholds` 里每条规则的 `effective` 落在该规则的 `[loose, tight]` 区间内

#### Scenario: 结构事实导出仍可用

- **WHEN** 以 `--dump-facts --sensitivity 0.5` 运行
- **THEN** JSON 仍包含 `facts`，且 `version` 为 2

### Requirement: 测试数据与回归

基线规定：`testdata` 提供八语言样例、复杂工程与 golden 回归。本次改为：额外提供 `testdata/labels/expected.json` 人工标注集（≥30 条，标注文件与源码夹具分目录），以及一个能把 0.0/0.5/1.0 三档结果与标注集对比的脚本。

#### Scenario: 三档对比可复现

- **WHEN** 运行 `python scripts/compare_sensitivity.py`
- **THEN** 脚本打印三档下的 finding 条数与对标注集的命中率，退出码 0

## Impact

- **兼容性**：`version` 从 1 升到 2 是**破坏性变更**——`summary` 新增两个字段、`findings[].evidence` 在 duplicate 上形状变了。下游若做严格 schema 校验需按版本号分支。`--sensitivity` 缺省时其余行为与首版一致。
- **基线其余部分不动**：语言识别、扫描范围、并行确定性、结构事实抽取、轻量符号解析、架构缺陷、`--dump-facts` 的形状（除 `version`）都保持不变。
- **golden 必须重生**：`version` 与 duplicate 形状都会变；9 份 golden 需在实现后重新生成并人工复核 diff。
- **假设**：每规则的 `[loose, tight]` 端点初值由实现给出并写进 README，数值本身不作为验收判据（只验「单调 + 三档有差异 + 0.5 等价」）。
