---
status: done
---

# 多语言代码分析 Specification

## Purpose

给需要评估陌生代码库的开发者一个可跑的静态分析器：输入一个目录，输出坏味道与架构缺陷清单，覆盖 C/C++/Python/Java/Rust/Go/JS/TS 八种语言，让"这段代码哪里有问题"从主观印象变成可复现、可回归的清单。

## Requirements

### Requirement: 语言识别

扫描器 SHALL 按扩展名把文件分派到八种语言之一，并把未知扩展名计入统计。

#### Scenario: 未知扩展名被跳过

- **WHEN** 目录里存在 `.kt` 文件
- **THEN** 该文件不出现在任何语言的文件数里，且在 `summary.unknown_files` 中计数

### Requirement: 扫描范围

扫描器 SHALL 跳过构建产物与依赖目录（`target`/`node_modules`/`vendor`/`build`/`dist`/`.git`），且不跟随符号链接。

#### Scenario: 跳过 target

- **WHEN** 目录下有 `target/debug/build/x.rs`
- **THEN** 该文件不被解析，`summary.skipped_files` 增加 1

### Requirement: 并行确定性

分析器 SHALL 用 `worker_num` 个线程并行解析，且相同输入在不同 `worker_num` 下产生逐字节相同的 JSON。

#### Scenario: 单线程与多线程一致

- **WHEN** 同一目录分别以 `--worker-num 1` 与 `--worker-num 4` 运行
- **THEN** 两次 stdout 的 JSON 完全一致（findings 按 file/line/rule 稳定排序）

### Requirement: 结构事实抽取

分析器 SHALL 为每个函数、类型与模块产出结构事实，含文件、起止行、参数数、分支数、认知复杂度、token 数，以及是否属于测试代码（`in_test_module`）与访问自身/他人字段的次数（`self_field_access` / `other_field_access`）；八种语言按各自惯例填值，无法识别的语言填 0。

#### Scenario: 函数事实可查

- **WHEN** 解析一个含 3 个函数的 Rust 文件
- **THEN** 输出里能查到 3 条函数事实，每条带 loc、branches 与 cognitive_complexity

#### Scenario: 测试模块被标记

- **WHEN** 某 Rust 函数位于 `#[cfg(test)]` 覆盖的模块内
- **THEN** 该函数的 `in_test_module` 为 true

#### Scenario: 字段访问被计数

- **WHEN** 某方法体里出现 `self.total += other.amount`，且 `other` 是形参
- **THEN** 该方法的 `self_field_access` ≥1、`other_field_access` ≥1；局部变量上的字段访问不计入 `other_field_access`

#### Scenario: 宏内引用不丢

- **WHEN** 某函数只被 `format!("{}", helper())` 这样的宏调用使用
- **THEN** `helper` 出现在 `facts.calls` 里（来自 `token_tree` 的标识符）

### Requirement: 轻量符号解析

分析器 SHALL 为八种语言建立导入表与定义索引，把引用归属为「模块 + 名字」，并把未解析引用计入统计；**只有目标模块里存在同名定义时才判定为已解析**，导入本身不作为解析证据。

#### Scenario: 跨文件引用被归属

- **WHEN** `a.go` 调用了 `b` 包里的 `Foo`，且 `b` 包里能查到 `Foo` 的定义
- **THEN** 该调用被记为 `refer(from=a, to=b, name=Foo, resolved=true)`

#### Scenario: 未解析引用被计数

- **WHEN** 某 Python 文件 `import` 了仓库里不存在的模块
- **THEN** `summary.unresolved_refs` 增加，且该引用不参与架构缺陷计算

### Requirement: 灵敏度参数

分析器 SHALL 接受 `--sensitivity` 参数（浮点，取值 0.0–1.0，默认 0.5），并把越界值与非数字交给参数层拒绝。

#### Scenario: 默认值

- **WHEN** 不传 `--sensitivity`
- **THEN** 生效值为 0.5，输出与显式传 `--sensitivity 0.5` 逐字节一致

#### Scenario: 越界被拒绝

- **WHEN** 传 `--sensitivity 1.5`、`--sensitivity -0.1` 或非数字
- **THEN** 进程以退出码 2 结束，stderr 指出取值范围

### Requirement: 阈值随灵敏度插值

分析器 SHALL 为每条带阈值的规则声明「分位数端点」与「绝对下限端点」，按灵敏度三段线性插值得到本次生效阈值；0.0 取最松端（P80 + 最小下限），0.5 与首版常量逐一相等，1.0 取最紧端（P99 + 高下限）。

#### Scenario: 最松端

- **WHEN** 以 `--sensitivity 0.0` 运行
- **THEN** 分位数取 P80、绝对下限取两端中的最小值，命中的 finding 数不少于 0.5 档

#### Scenario: 最紧端

- **WHEN** 以 `--sensitivity 1.0` 运行
- **THEN** 分位数取 P99 且绝对下限取最高端，命中的 finding 数不多于 0.5 档

### Requirement: 坏味道规则

分析器 SHALL 输出带 `rule_id`、位置、证据与置信度的坏味道 finding，规则集覆盖参数过多、过长函数、过大类型、重复代码、过度设计、特性依恋与数据泥团，并对无法可靠判定的规则显式标注为近似；每条规则的阈值随 `--sensitivity` 在端点之间插值，`evidence.threshold` 须写明本次生效值与所用分位数/下限。`unused_abstraction` 豁免测试模块、trait 实现、`pub` 可见与单行函数；`feature_envy` 采用字段级判据。

#### Scenario: 参数过多

- **WHEN** 某函数有 8 个参数
- **THEN** 输出 `too_many_args` finding，evidence 带参数个数与所用阈值（仓库分位数）

#### Scenario: 测试函数不报死代码

- **WHEN** 某测试模块里的函数在生产代码里零调用
- **THEN** 不输出 `unused_abstraction`

#### Scenario: 宏里用到的函数不报死代码

- **WHEN** 某函数只在 `assert_eq!`/`format!` 的实参里被调用
- **THEN** 不输出 `unused_abstraction`

#### Scenario: 特性依恋要求字段级证据

- **WHEN** 某方法访问参数上的字段 5 次、访问自身字段 1 次
- **THEN** 输出 `feature_envy`，`evidence.detail` 写明 `other_field=5`、`self_field=1`

#### Scenario: 只读自身字段不报

- **WHEN** 某方法只访问自身字段
- **THEN** 不输出 `feature_envy`

### Requirement: 重复检测

分析器 SHALL 在函数级归一化 token 后比较，按 `identical`/`renamed`/`modified` 分档输出候选重复；同一函数参与的多对重复按簇合并为一条 finding，`loc` 指向簇内按 `(file, start)` 最小的一处，`evidence` 列出其余位置（最多 8 个，超出注明「另有 N 处」）与簇内最高档位；归一化后完全一致时，函数名相同记 `identical`、不同记 `renamed`。

#### Scenario: 改名克隆

- **WHEN** 两个函数的归一化 token 序列完全一致、函数名不同
- **THEN** 输出一条档位为 `renamed` 的候选，带两侧位置与相似度分数

#### Scenario: 一个函数只报一条

- **WHEN** 函数 `f` 与另外 3 个函数各构成一对重复
- **THEN** 输出恰好一条 `duplicate` finding，`loc` 指向这 4 个函数中位置最小的一处，`evidence` 里出现其余 3 个位置

### Requirement: 架构缺陷

分析器 SHALL 在模块依赖图上检测循环依赖、不稳定依赖、hub 与神组件，阈值取仓库内分位数。

#### Scenario: 循环依赖

- **WHEN** 模块 `a` 与 `b` 互相 import
- **THEN** 输出 `cyclic_dependency` finding，evidence 带环路径

#### Scenario: 不稳定依赖

- **WHEN** 模块 `a` 的 `I=0.2` 却依赖了 `I=0.9` 的 `b`
- **THEN** 输出 `unstable_dependency` finding，evidence 带两侧 I 值

### Requirement: 报告输出

分析器 SHALL 把结果以固定 schema 的 JSON（`version` 为 2，`summary` 含 `sensitivity` 与每规则一条的 `thresholds`）写到 stdout，把人读摘要写到 stderr，并按是否发现问题决定退出码。

#### Scenario: 无发现时退出码为 0

- **WHEN** 目录里没有命中任何规则
- **THEN** stdout 是合法 JSON 且 `findings` 为空数组，退出码 0

#### Scenario: 有发现时可按严重度卡门

- **WHEN** 以 `--fail-on high` 运行且存在 high 级 finding
- **THEN** 退出码为 1

#### Scenario: 结构事实可导出

- **WHEN** 以 `--dump-facts` 运行
- **THEN** stdout 的 JSON 里除 `version`/`summary`/`findings` 外还包含 `facts`，其中有函数、类型、模块、引用与调用点五类事实

#### Scenario: 阈值可追溯

- **WHEN** 以 `--sensitivity 0.7` 运行
- **THEN** `summary.sensitivity` 为 0.7，`summary.thresholds` 里每条规则的 `effective` 落在该规则的端点区间内

### Requirement: 测试数据与回归

分析器 SHALL 在 `testdata` 下提供八语言样例、一个跨语言复杂工程与一份人工标注集（`testdata/labels/expected.json`，真问题与误报各 ≥15 条），并用 golden JSON 与标注集做回归。

#### Scenario: golden 回归

- **WHEN** 运行 `cargo test`
- **THEN** `testdata` 每个样例的实际输出与 golden JSON 逐字段一致

#### Scenario: 复杂工程验收

- **WHEN** 对 `testdata/complex` 运行分析
- **THEN** 至少检出 2 条架构缺陷与 8 条以上坏味道，且解析失败文件数为 0

#### Scenario: 三档对比可复现

- **WHEN** 运行 `python scripts/compare_sensitivity.py`
- **THEN** 脚本打印 0.0/0.5/1.0 三档的 finding 条数与对标注集的命中，退出码 0

#### Scenario: 死代码噪声预算

- **WHEN** 对 `crates/` 以 `--sensitivity 0.5` 运行分析
- **THEN** `unused_abstraction` 的 finding 数不超过 20

