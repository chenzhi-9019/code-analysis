# testdata/complex — 跨语言「复杂工程」夹具

供代码分析器回归使用：3 种语言、15 个模块节点、2 个架构缺陷、8 个坏味道。
本目录**不是**可构建工程（无 `Cargo.toml` / `go.mod` / `pyproject.toml`），只用于解析与规则命中。
下表是后续集成测试的断言依据，`文件:行` 均为最终文件的行号（1-based），指向定义/语句的首行。

## 目录与模块

| 语言 | 模块 | 文件 | 角色 |
|---|---|---|---|
| Rust | `lib` | `rust/src/lib.rs` | crate 入口：`run()` 先校验再结算 |
| Rust | `domain` | `rust/src/domain.rs` | 共享词汇；被 `alpha` 与 `beta` 同时 `use crate::domain::…` |
| Rust | `alpha` | `rust/src/alpha.rs` | 结算阶段；`use crate::beta::validate_order` |
| Rust | `beta` | `rust/src/beta.rs` | 校验阶段；`use crate::alpha::settle_one`（回边） |
| Go | `core` | `go/core/core.go` | 共享 `Order` / `Validate` / `ChannelWeight` |
| Go | `pipeline` | `go/pipeline/pipeline.go` | 结算主流程（`Run`） |
| Go | `adjust` | `go/adjust/adjust.go` | 促销折算（重复代码 A 处） |
| Go | `report` | `go/report/report.go` | 报表渲染（重复代码 B 处），`import "complex/go/core"` |
| Python | `core` | `python/core.py` | hub：被其余 6 个 Python 模块 `from python.core import …` |
| Python | `rules` | `python/rules.py` | 定价规则，被 `pipeline` import |
| Python | `audit` | `python/audit.py` | 审计行与签名，被 `report` import |
| Python | `pipeline` | `python/pipeline.py` | 结算 worker，import `core` + `rules` |
| Python | `report` | `python/report.py` | 报表渲染，import `core` + `audit` |
| Python | `legacy_report` | `python/legacy_report.py` | 旧版报表渲染，import `core`，被 `cli` 调用 |
| Python | `cli` | `python/cli.py` | 入口，串起 `core` / `pipeline` / `report` / `legacy_report` |

本夹具内可解析的 import 边（实测口径）：

- Rust：`lib → {alpha, beta, domain}`、`alpha → {beta, domain}`、`beta → {alpha, domain}`。
  调用链真实存在：`alpha::settle_batch` 调 `beta::validate_order`；`beta::validate_batch` 调
  `alpha::settle_one` 取单笔报价。
- Go：`pipeline → {core, adjust, report}`、`report → core`。
  `pipeline.Run` 调 `core.Validate`、`adjust.ApplyPromotions`、`report.Build`。
- Python：`cli → {core, pipeline, report, legacy_report}`、`pipeline → {core, rules}`、
  `report → {core, audit}`、`rules/audit/legacy_report → core`。

跨语言之间没有可解析的 import 边（分析器不做跨语言符号解析），三种语言各自成一张模块图；
hub 判定与环路判定都发生在单张图内。

## 应检出清单

| # | rule_id | 语言 | 文件:行 | 为什么该被检出 |
|---|---|---|---|---|
| 1 | `long_function` | Rust | `rust/src/alpha.rs:79` | `settle_batch` 函数体 176 行，其中 148 行代码语句、32 处 `if`/`match`/`for` 分支，远超 100 行 |
| 2 | `long_function` | Go | `go/pipeline/pipeline.go:33` | `Run` 函数体 192 行，其中 169 行代码语句、50 处 `if`/`switch`/`for` 分支 |
| 3 | `too_many_args` | Rust | `rust/src/alpha.rs:27` | `build_order_from_parts` 收 10 个入参（阈值 8） |
| 4 | `too_many_args` | Python | `python/pipeline.py:9` | `run_batch` 收 9 个入参（阈值 8） |
| 5 | `duplicate` | Go | `go/adjust/adjust.go:6` ↔ `go/report/report.go:14` | `ApplyPromotions` 与 `computeSurcharges` 函数体各 24 行，token 序列逐条对应（改名克隆，应判 `renamed`） |
| 6 | `comment_density` | Python | `python/legacy_report.py:8` | `build_legacy_summary` 内 17 行注释 + 11 行代码，注释密度 61%（>50%） |
| 7 | `large_type` | Rust | `rust/src/domain.rs:53` | `struct Order` 16 个字段，`impl Order` 11 个方法（阈值 15 字段 / 10 方法） |
| 8 | `unused_abstraction` | Python | `python/core.py:89` | 私有函数 `_coerce_legacy_channel` 全夹具只出现 1 次（定义本身），无调用点 |
| 9 | `cyclic_dependency` | Rust | `rust/src/alpha.rs:7` ↔ `rust/src/beta.rs:7` | `alpha` 用 `crate::beta::validate_order`，`beta` 用 `crate::alpha::settle_one`；Tarjan SCC 恰为 `{alpha, beta}` |
| 10 | `hub_like` | Python | `python/core.py:1` | 被 `cli`/`pipeline`/`rules`/`report`/`audit`/`legacy_report` 共 6 个模块 import，全夹具 fan-in 最高（其余模块 fan-in ≤ 3） |

每行对应一个独立埋点，互不复用：1/2 是两个不同语言的函数，3/4 是两个不同语言的签名，
5 是一对克隆算一条，6/7/8 各自只有一个候选，9 只由 Rust 一对 `use` 构成，10 只由 `python/core.py` 构成。

## 断言口径

- 上表只约束这 8 条坏味道与 2 条架构缺陷。若分析器同时报出 `unstable_dependency` 等本表之外的
  `rule_id`，不影响本夹具的断言；但上述 10 个 `rule_id` 在本夹具内**各只应命中表中这一处**
  （`long_function` / `too_many_args` 各 2 处，其余各 1 处）。
- 不存在未被列出的同规则候选：除表中 1/2 两处外最长函数 44 行；除表中 3/4 两处外参数最多 3 个；
  其余类型最多 14 字段且最多 3 个方法（`go/core/core.go` 的 `Order`、`python/core.py` 的 `Order`），
  达不到 `large_type` 的 15 字段 + 10 方法；没有任何模块的顶层函数达到 20 个（最多 13 个，
  `rust/src/domain.rs`）。
- Python 的 import 以夹具根 `testdata/complex` 为包根，`from python.core import …` 对应
  `python/core.py`；Go 的 import 路径 `complex/go/core` 对应 `go/core/` 目录。

## 当前实现核对（2026-12-02）

上表是**设计意图**；下表是 `code-analy` 首版的实际检出结果，两者不一致处以实际为准。

| # | rule_id | 期望位置 | 实际 | 说明 |
|---|---|---|---|---|
| 1 | `long_function` | rust/src/alpha | ✅ 命中（另有 go/pipeline、python/pipeline 各一条） | 阈值 `max(P95, 40)` |
| 2 | `long_function` | go/pipeline | ✅ 命中 | |
| 3 | `too_many_args` | rust/src/alpha | ✅ 命中 | 阈值 `max(P95, 7)` |
| 4 | `too_many_args` | python/pipeline | ✅ 命中 | |
| 5 | `duplicate` | go/adjust ↔ go/report | ✅ 命中（落在 go/report:14） | 档位 `renamed`（函数名不同、归一化体相同） |
| 6 | `comment_density` | python/legacy_report | ❌ 未命中 | 判据退化为 `tokens/loc`（注释不进 token 流），见 validation L8 |
| 7 | `large_type` | rust/src/domain | ✅ 命中 | 固定 15 字段 / 10 方法 |
| 8 | `unused_abstraction` | python/core | ✅ 命中（`_coerce_legacy_channel`） | 评审后改为「调用点 0 命中」判据 |
| 9 | `cyclic_dependency` | rust/src/alpha ↔ beta | ✅ 命中（路径 `rust/src/alpha -> rust/src/beta -> rust/src/alpha`） | 依赖 basename 回退把 `use crate::beta` 接到文件 |
| 10 | `hub_like` | python/core | ⚠️ 命中 `rust/src/beta` 而非 `python/core` | 阈值从 P95 改为 P90；模块粒度按目录，fan-in 统计口径不同 |

另有 `unstable_dependency`（`rust/src/beta`）与 `god_component`（`rust/src/alpha`）被检出——不在本表设计意图内，属实现附加信号。
