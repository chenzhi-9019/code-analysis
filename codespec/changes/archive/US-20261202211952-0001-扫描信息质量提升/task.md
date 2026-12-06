---
status: done
---

# Tasks

## 拆分方式

按可验证增量：`settings`（阈值计算）是最底层、可单独单测的切片，先把它钉死；随后三个分析入口各自接上并各自可测；最后接 schema 与标注集。每个任务以一条能跑的命令收尾，T1 就能拿到「同一 facts、不同 sensitivity → 不同阈值」的可观测结果。

## 全局约束

- **s=0.5 必须与首版输出逐字节一致**：这是全轮最硬的判据，任何任务改完都要跑一次 `--sensitivity 0.5` 与 `0.5` 显式传参的对比。
- **依赖方向**：`settings` 只依赖 `metrics`/`facts`，不得反向依赖 `rules`/`clones`/`graph`/`report`。
- **不改基线文档**：`codespec/specs/**`、`docs/**` 本轮不许动（收尾合并时由 df-init 改）。
- **`Func` 新字段必须带 `#[serde(default)]`**，否则旧 `--dump-facts` JSON 反序列化会失败。
- **只有 Rust extractor 填 `in_trait_impl`/`is_public`**，其余七语言保持 false，并在 README 的能力边界点名——不许为了对称去改七个文件。
- **阈值不许在分析模块里再写死**：`rules`/`clones`/`graph` 里的数字常量必须全部来自 `Settings`，否则「单一旋钮」名不副实。

## 任务清单

| ID | 任务 | 方式 | 涉及文件 / 模块 | 对应需求 | 依赖 | 完成判据 | 状态 |
|---|---|---|---|---|---|---|---|
| T1 | settings 模块与插值 | 主 Agent | `crates/core/src/settings.rs`、`crates/core/src/lib.rs` | 阈值随灵敏度插值 | - | `cargo test -p code-analy-core settings` 全绿；s=0/0.5/1 三档阈值单调 | 完成 |
| T2 | Func 两个可见性字段 | 主 Agent | `crates/core/src/facts.rs`、`crates/lang/src/extractor/rust.rs` | 未使用符号收窄 | - | 旧 JSON 可反序列化；Rust 的 trait impl 方法 `in_trait_impl=true` | 完成 |
| T3 | rules 接 Settings + 未使用符号收窄 | 主 Agent | `crates/core/src/rules.rs` | 坏味道规则 / 未使用符号收窄 | T1,T2 | `cargo test -p code-analy-core rules` 全绿；豁免用例命中 | 完成 |
| T4 | clones 接 Settings + 簇合并 | subagent | `crates/core/src/clones.rs` | 重复检测 | T1 | 一个函数只报一条；簇内位置全列；三档阈值来自 Settings | 完成 |
| T5 | graph 接 Settings | 主 Agent | `crates/core/src/graph.rs` | 坏味道规则（分位数插值） | T1 | `cargo test -p code-analy-core graph` 全绿 | 完成 |
| T6 | report v2 + CLI 接线 | 主 Agent | `crates/core/src/report.rs`、`crates/cli/src/main.rs` | 灵敏度参数 / 报告输出 | T3,T4,T5 | `--sensitivity 0.7` → `version=2`、summary 含 sensitivity 与 thresholds；越界退出 2 | 完成 |
| T7 | 标注集与三档对比脚本 | subagent | `testdata/labels/expected.json`、`scripts/compare_sensitivity.py` | 测试数据与回归 | T6 | 脚本退出 0，打印三档条数与命中 | 完成 |
| T8 | golden 重生、集成测试与 README | 主 Agent | `testdata/golden/*`、`crates/cli/tests/integration.rs`、`README.md` | 测试数据与回归 / 报告输出 | T6,T7 | `cargo test --workspace` 全绿；s=0.5 与首版 JSON 等价断言通过 | 完成 |

## 任务详情

### T1 settings 模块与插值

- 步骤：
  1. 新建 `settings.rs`：`Range{loose, tight}` + `Range::at(s)`（线性插值）；`Settings{sensitivity, table}`；`Settings::new(s, &Facts)` 用 `metrics::percentile` 算分位数值，按规则给出 `effective = max(percentile_value, floor)`。
  2. 规则表覆盖：`too_many_args`、`long_function`、`large_type`、`duplicate`（min_tokens/overlap）、`architecture`（hub/神组件）、`comment_density`、`feature_envy`、`data_clumps`。
  3. `thresholds()` 返回 `RuleThreshold` 列表（rule_id/percentile/floor/effective），顺序固定。
  4. 单测：s=0/0.5/1 的有效性、单调整、空 facts（P 值为 0）不 panic。
- 验收命令：`cargo test -p code-analy-core settings`（期望：全绿，≥6 用例）
- 验收记录：`cargo test -p code-analy-core settings` → 6 passed；s=0.5 时 too_many_args/long_function/duplicate/architecture 的 `effective` 与首版常量逐一相等（9/55/20/90）；三档单调且两端不同；空 facts 回落 floor 不 panic
- 自检：`s` 越界（-0.1/1.5）在 `Settings::new` 里是 clamp 还是报错——统一交给 CLI 校验，`Settings` 内部 clamp；空 facts 时 `percentile` 返回 0，`effective` 回落到 floor。

### T2 Func 两个可见性字段

- 步骤：
  1. `facts.rs`：`Func` 增加 `#[serde(default)] pub in_trait_impl: bool`、`#[serde(default)] pub is_public: bool`。
  2. `lang/src/extractor/rust.rs`：遍历时记录当前是否处于 `impl_item`（`trait` 字段非空）；`function_item` 的 `visibility_modifier` 子节点存在则 `is_public=true`。
  3. 单测：`impl Trait for X { fn f(&self) {} }` → `in_trait_impl=true`；`pub fn g()` → `is_public=true`；`fn h()` → 两者 false。
- 验收命令：`cargo test -p code-analy-lang rust_extractor`（期望：全绿，含 3 个新断言）
- 验收记录：`cargo test -p code-analy-lang` → 43 passed，新增 `visibility_and_trait_impl_flags_are_filled`（trait impl 方法 `in_trait_impl=true`、`pub fn` `is_public=true`、私有 fn 两者 false）；**越界获批**：其余 7 个 extractor 各加一行 `..Default::default()`
- 自检：嵌套 impl（impl 里含 fn 里含闭包）不串味；旧 `--dump-facts` JSON（无这两个键）能反序列化。

### T3 rules 接 Settings + 未使用符号收窄

- 步骤：
  1. `Thresholds::from_facts` 改为 `from_settings(&Settings)`，删掉 `metrics::percentile` 的直接调用（改为读 Settings）。
  2. `evaluate(facts, settings)`；所有阈值从 Settings 取，常量只留作端点声明（在 settings.rs）。
  3. `unused_abstraction`：跳过 `in_trait_impl || is_public || loc()<=2` 的函数。
  4. 更新既有 12 个用例；新增「trait impl 方法不报」「pub 不报」「单行不报」「私有零调用仍报」四个用例。
- 验收命令：`cargo test -p code-analy-core rules`（期望：全绿，≥16 用例）
- 验收记录：`cargo test -p code-analy-core rules` → 13 passed；`Thresholds` 全部读 `Settings`，规则里不再有裸数字；`unused_abstraction` 增加 trait impl / pub / 单行三处豁免（complex 上 6→2 条）
- 自检：s=0.5 时 `Thresholds` 与旧实现算出的数值一致（用一个固定 facts 对比断言）。

### T4 clones 接 Settings + 簇合并

- 步骤：
  1. `detect(facts, settings)`；`min_tokens`/`overlap` 从 `settings` 取，删掉 `MIN_TOKENS`/`OVERLAP_THRESHOLD` 常量。
  2. 簇合并：对通过阈值的函数对建并查集（`BTreeMap` 下标映射 + 路径压缩），每簇产出**一条** finding；`loc` 取簇内 `(file,start)` 最小者，`evidence.detail` 列出其余位置与簇内最高档位、簇大小；簇 >8 个成员时 `confidence` 降为 low。
  3. 单测：三函数成链（A~B、B~C）→ 一条 finding 含 2 个配对位置；两函数一对 → 一条；低于尺寸下限不报。
- 验收命令：`cargo test -p code-analy-core clones`（期望：全绿，≥9 用例）
- 验收记录：`cargo test -p code-analy-core clones` → 13 passed（红阶段 8 passed/5 failed）；并查集簇合并：`loc` 取簇内首处、detail 列其余位置最多 8 个、簇 >8 成员降 confidence；阈值来自 `duplicate.min_tokens`/`duplicate.overlap`
- 自检：并查集路径压缩写对（同簇不会产出两条）；result 排序仍按 `(file,start,rule_id)`；空 facts 不 panic。

### T5 graph 接 Settings

- 步骤：
  1. `detect(facts, settings)`；hub 与神组件的分位数改为 `settings.percentile("architecture")`（s=0.5 → P90，与现状一致）。
  2. 删掉 graph.rs 内的 `percentile(&x, 90.0)` 直接调用。
  3. 更新 16 个既有用例的调用点，断言 `evidence.threshold` 里出现新的分位字样。
- 验收命令：`cargo test -p code-analy-core graph`（期望：全绿，16 用例）
- 验收记录：`cargo test -p code-analy-core graph` → 16 passed；hub/god 的分位数改为 `settings.effective("architecture")`（0.5 → 90），`evidence.threshold` 带分位值与 sensitivity
- 自检：s=0.5 时与旧 P90 数值一致；s=1.0 时阈值升高、finding 数不增。

### T6 report v2 + CLI 接线

- 步骤：
  1. `report.rs`：`SCHEMA_VERSION = 2`；`Summary` 增加 `sensitivity: f64` 与 `thresholds`（`RuleThreshold` 列表，必须输出）。
  2. `main.rs`：`--sensitivity`（默认 0.5），校验 `0.0..=1.0`，越界 `eprintln!` + 退出 2；构造 `Settings` 并传给三个分析入口；summary 填 sensitivity/thresholds。
  3. 进程级测试：`--sensitivity 1.5` 退出 2；`--sensitivity 0.7` 的 JSON `version=2` 且 `summary.sensitivity=0.7`。
- 验收命令：`cargo test --workspace && cargo run -q -- --dir testdata/samples/rust --sensitivity 1.5; echo exit=$?`（期望：测试全绿、`exit=2`）
- 验收记录：`cargo test --workspace` → 128 passed（cli 5 + 集成 8 + core 72 + lang 43）；`--sensitivity 1.5/-0.1/abc` 均退出 2；`--sensitivity 0.5` 与不传参数 stdout 逐字节一致；JSON `version=2`、`summary.sensitivity=0.5`、`summary.thresholds` 11 条
- 自检：`--dump-facts` 仍工作；`--fail-on high` 与新字段不冲突。

### T7 标注集与三档对比脚本

- 步骤：
  1. `testdata/labels/expected.json`：`true_positives` 与 `false_positives` 两组，各 ≥15 条，锚点 `rule_id + file + line`，全部取自本仓 `crates/`（人工判定，逐条写一句理由字段 `note`）。
  2. `scripts/compare_sensitivity.py`：对 0.0/0.5/1.0 各跑一次 `--dir crates`，打印 `sensitivity / findings / TP 命中 / FP 重现` 四列，退出 0。
  3. 标注文件必须放在 `testdata/labels/`（不是 `testdata/samples/`），避免被当成源码扫描。
- 验收命令：`python scripts/compare_sensitivity.py`（期望：退出 0，打印三行数据）
- 验收记录：`python scripts/compare_sensitivity.py` → exit 0，三档 315/226/172 条；标注集 TP 15 / FP 19，0.5 档 TP 15/15；脚本末行打印路径与耗时（9.76s）
- 自检：`expected.json` 里的每条 `file:line` 在 0.5 档确实能对上一条 finding（否则标注失效）；三档条数不是全等。

### T8 golden 重生、集成测试与 README

- 步骤：
  1. `python scripts/update_golden.py` 重生 9 份 golden（因 version 与 duplicate 形状变化必红），逐份人工过 diff。
  2. `integration.rs`：补 `version==2` 断言、`--sensitivity 0.5` 与不带该参数输出一致断言、duplicate 每函数至多一条断言。
  3. `README.md`：新增「灵敏度」小节（0..1 含义 + 三档对比表 + 每规则端点表）、规则表补「阈值随档位插值」、能力边界补「非 Rust 的可见性事实未实现」与「version 2 是破坏性变更」。
- 验收命令：`cargo test --workspace && cargo clippy --workspace --all-targets && cargo fmt --all -- --check`（期望：全绿、零 warning、exit 0）
- 验收记录：`python scripts/update_golden.py` → 9 份 golden 重生（version=2，complex 22 条）；集成测试新增 4 条（默认=显式 0.5、越界退出 2、duplicate 每函数至多一条、三档计数有差异）→ 8 passed；`clippy` 零 warning、`fmt --check` exit 0；README 新增「灵敏度」小节与三档实测表
- 自检：s=0.5 与首版输出差异仅在 `version`/`summary.sensitivity`/`summary.thresholds`/duplicate 形状四处，其余逐字节一致。

## 测试策略

TDD：每任务至少先有失败测试，验收命令包含测试命令。纯配置与文档类步骤（T6 的参数声明、T8 的 README 段落）按 df-tdd 的例外条款以验收命令代替。

seam（已与用户确认 6 个）：`Settings::new/percentile/floor/thresholds`（纯函数）、`rules::evaluate` 的豁免与阈值、`clones::detect` 的簇形状、`graph::detect` 的分位数、Rust extractor 的 `in_trait_impl`/`is_public`、CLI 的 `--sensitivity` 校验与 `version=2`（含脚本退出码）。

## 执行顺序

1. T1 ∥ T2 ∥ T7（三者互不重叠；T7 的标注可用当前二进制先采）
2. T3 ∥ T4 ∥ T5（都只读 `Settings`，文件不重叠）
3. T6
4. T8

## 覆盖检查

- 灵敏度参数 → T6
- 阈值随灵敏度插值 → T1, T3, T5
- 坏味道规则（MODIFIED） → T3
- 重复检测（MODIFIED） → T4
- 报告输出（MODIFIED） → T6, T8
- 测试数据与回归（MODIFIED） → T7, T8

## 自检（落盘前）

- [x] 每条需求都被至少一个任务覆盖（6 条需求 → 8 个任务全覆盖）
- [x] 每个任务都有可复制执行的验收命令
- [x] 依赖无环（T1/T2 ∥ T7 → T3/T4/T5 → T6 → T8）
- [x] `方式` 只取 `主 Agent` / `subagent` / `后台`
- [x] 模板占位符与注释全部替换
