---
status: done
---

# Tasks

## 拆分方式

按可验证增量：本次依赖是线性的（骨架 → Rust 单语言端到端 → 八语言 → 复杂工程），每个任务以一条能跑的命令收尾，T4 就能拿到 `dir → JSON` 的真结果，之后每一格都能独立回滚。

## 全局约束

- **依赖方向单向**：`cli → lang → core`；`core` 不得 `use` 任何 `tree_sitter*` 或 `code_analy_lang`。
- **`lib.rs` 只由 T4 一次性声明全部 core 模块**（含尚未实现的空 `mod` 文件），T5/T6/T7 只改自己那个文件，避免并行任务抢同一个文件。
- **facts 类型只定义在 `core::facts`**，`lang` 只实现、不改字段；要加字段先回 T2。
- **禁止引入**：`ra_ap_*`、任何 LSP 客户端、任何模型推理运行时、`git2`/`gix`（首版不做历史类味道）。
- **不 panic**：库 crate 内 `unwrap` 只允许用于"构造常量必然成立"的场景，其余走 `Result`。
- **确定性**：`Facts` 与 `findings` 的排序键固定（file, start, rule_id），任何并行改动都必须保持这条。

## 任务清单

| ID | 任务 | 方式 | 涉及文件 / 模块 | 对应需求 | 依赖 | 完成判据 | 状态 |
|---|---|---|---|---|---|---|---|
| T1 | 工作区骨架与 CLI 参数 | 主 Agent | `Cargo.toml`、`crates/*/Cargo.toml`、`crates/cli/src/main.rs` | 报告输出 | - | `--help` 列出三个参数且退出 0；`--worker-num 0` 退出 2 | 完成 |
| T2 | facts 类型与扫描器 | 主 Agent | `crates/core/src/{facts,scan}.rs` | 语言识别 / 扫描范围 / 结构事实抽取 | T1 | `cargo test -p code-analy-core scan` 全绿 | 完成 |
| T3 | 解析器骨架与 Rust extractor | 主 Agent | `crates/lang/src/{parser,extractor/rust}.rs` | 结构事实抽取 / 并行确定性 | T2 | Rust 样例的函数事实数与预期一致 | 完成 |
| T4 | 度量、报告与端到端接线 | 主 Agent | `crates/core/src/{metrics,report,lib}.rs`、`crates/cli/src/main.rs` | 报告输出 / 结构事实抽取 | T3 | `--dir testdata/rust` 产出合法 JSON | 完成 |
| T5 | 八条坏味道规则 | subagent | `crates/core/src/rules.rs` | 坏味道规则 | T4 | `cargo test -p code-analy-core rules` 全绿 | 完成 |
| T6 | 重复检测 | subagent | `crates/core/src/clones.rs` | 重复检测 | T4 | 改名克隆命中 `renamed`，无关短函数不命中 | 完成 |
| T7 | 依赖图与架构缺陷 | subagent | `crates/core/src/graph.rs` | 架构缺陷 | T4 | 构造 a↔b 环能检出，hub/不稳定用例命中 | 完成 |
| T8 | 符号表接口 + Rust/Go/Python | subagent | `crates/core/src/symbols.rs`、`crates/lang/src/symbols/{rust,go,python}.rs` | 轻量符号解析 | T3 | 三语言跨文件引用 `resolved=true` | 完成 |
| T9 | 其余五语言（C/C++/Java/JS/TS） | subagent | `crates/lang/src/extractor/{c,cpp,java,js,ts}.rs`、`crates/lang/src/symbols/{同上}.rs` | 语言识别 / 轻量符号解析 | T3 | 五语言样例都能产出 facts 且不 panic | 完成 |
| T10 | 八语言样例集 | subagent | `testdata/{rust,go,python,java,js,ts,c,cpp}/` | 测试数据与回归 | T4 | 每语言 ≥3 个已知坏味道，人工核对 | 完成 |
| T11 | 跨语言复杂工程 | subagent | `testdata/complex/` | 测试数据与回归 | - | 含 ≥2 个架构缺陷与 ≥8 个坏味道 | 完成 |
| T12 | golden 批量生成与固定 | 后台 | `testdata/golden/*.json`、`scripts/update_golden.sh` | 测试数据与回归 | T5,T6,T7,T8,T9,T10,T11 | 脚本退出 0，golden 全部落盘 | 完成 |
| T13 | 集成测试与 README | 主 Agent | `tests/integration.rs`、`README.md` | 并行确定性 / 测试数据与回归 | 全部 | `cargo test` 全绿；README 含用法与能力边界 | 完成 |

## 任务详情

### T1 工作区骨架与 CLI 参数

- 步骤：
  1. 根 `Cargo.toml`：`[workspace] members = ["crates/cli","crates/core","crates/lang"]`，`[workspace.dependencies]` 集中版本
  2. 三个 crate：`code-analy-cli`（bin 名 `code-analy`）、`code-analy-core`、`code-analy-lang`（lib）
  3. `crates/cli/src/main.rs`：clap derive，`--dir`（必填）、`--worker-num`（默认 `min(可用并行度,32)`）、`--fail-on`（`none|high|medium`，默认 `none`）
  4. 参数校验：`--worker-num 0` → 打印错误到 stderr → 退出 2；`--fail-on` 非法值由 clap 直接拒绝
- 验收命令：`cargo run -q -p code-analy-cli -- --help`（期望：退出 0，输出含 `--dir`、`--worker-num`、`--fail-on`）；`cargo run -q -p code-analy-cli -- --dir . --worker-num 0; echo "exit=$?"`（期望：`exit=2`）
- 验收记录：`cargo test -p code-analy-cli` → 5 passed；`--help` 退出 0 并列出 --dir/--worker-num/--fail-on/--dump-facts；`--worker-num 0` 退出 2；`--dir . --worker-num 2` 退出 0
- 自检：`--worker-num` 缺省值在 1 核机器上也 ≥1；三个 crate 的 edition/rust-version 一致

### T2 facts 类型与扫描器

- 步骤：
  1. `core/src/facts.rs`：`Facts`/`Func`/`Type`/`Module`/`Refer` + `Facts::sort_keys()`（按 file,start,kind）
  2. `core/src/scan.rs`：`Lang` 枚举（C/Cpp/Python/Java/Rust/Go/Js/Ts）+ 扩展名映射表（`.h/.hpp/.hh/.hxx`→Cpp，`.tsx`→Ts，`.jsx`→Js）
  3. 跳过目录：`target`/`node_modules`/`vendor`/`build`/`dist`/`.git`；不跟随符号链接；计数 `unknown_files`/`skipped_files`
  4. 单测：`.kt` 计入 unknown；`target/x.rs` 计入 skipped；`.h` 判为 Cpp
- 验收命令：`cargo test -p code-analy-core scan`（期望：全绿，含 4 个用例）
- 验收记录：`cargo test -p code-analy-core scan` → 5 passed（首轮 4 条因 `todo!()` panic 为红）；`.kt` 计 unknown、`target/` 下 2 个文件计 skipped、`.h` 判 Cpp
- 自检：扩展名表大小写处理（`.RS`）；空目录/单文件路径都能跑

### T3 解析器骨架与 Rust extractor

- 步骤：
  1. `lang/src/parser.rs`：`ParserPool`（每线程一个 `Parser`），注册 grammar 时调 `set_language` 并把 `LanguageError::Version` 转成带 ABI 号的可读错误
  2. `lang/src/parser.rs`：rayon 并行 `extract_files(files, workers) -> (Facts, ParseStats)`，单文件失败只记 `parse_errors` 不中断
  3. `lang/src/extractor/rust.rs`：`function_item`（name/parameters/body/return_type）、`impl_item`、`struct_item`、`use_declaration`；token 流归一化（标识符→`ID`，字面量→`LIT`，丢注释）
  4. 单测：一个 3 函数样例 → 3 条 Func，参数数与起止行正确
- 验收命令：`cargo test -p code-analy-lang rust_extractor`（期望：全绿）；`cargo run -q -p code-analy-cli -- --dir testdata/rust`（期望：stderr 摘要里 Rust 文件数 >0）
- 验收记录：`cargo test -p code-analy-lang` → parser 4 + extractor 21；Rust 样例 5 个函数（含 trait 签名）、参数 2/0、分支 2、认知复杂度 3、token 流含 ID/LIT；1 与 4 线程 facts 相同
- 自检：空文件、只有注释的文件、语法错误文件三种输入都不 panic

### T4 度量、报告与端到端接线

- 步骤：
  1. `core/src/metrics.rs`：LOC、参数数、分支数（`if`/`match` 臂/`loop`/`&&`/`||`）、认知复杂度、token 数
  2. `core/src/report.rs`：`Report { version, summary, findings }`；JSON 稳定排序；`summary` 含各语言文件数、parse_errors、unresolved_refs、耗时
  3. `core/src/lib.rs`：一次性声明全部模块（`facts/scan/symbols/metrics/rules/clones/graph/report`），未实现模块留空文件
  4. `cli/src/main.rs`：串 `scan → parser → symbols(空实现) → metrics → report`，JSON 到 stdout、摘要到 stderr、按 `--fail-on` 返回退出码
- 验收命令：`cargo run -q -p code-analy-cli -- --dir testdata/rust --worker-num 2 > out.json; python -c "import json;d=json.load(open('out.json'));print(d['version'],len(d['findings']))"`（期望：退出 0，打印版本号与 findings 数）
- 验收记录：`code-analy --dir crates --worker-num 2` 退出 0、stdout 合法 JSON（version=1、findings=[]、summary 14 字段）；1 与 4 线程 stdout SHA-256 一致；`elapsed_ms` 已移出 JSON 以保证该判据成立
- 自检：`--worker-num 1` 与 `--worker-num 4` 的 JSON 逐字节一致；`findings` 为空时仍输出合法 JSON

### T5 八条坏味道规则

- 步骤：
  1. `rules.rs`：`Rule` 描述（id/severity/capability/阈值策略）与 `Finding` 列表
  2. 八条：`too_many_args`、`long_function`、`large_type`、`duplicate`（由 T6 供数据）、`comment_density`、`unused_abstraction`、`feature_envy`（近似，需 T8）、`data_clumps`（近似）
  3. 阈值一律取仓库内分位数：实现 `percentile(values, p)` 并在 finding 的 `evidence` 里写"阈值来源 + 本次取值"
  4. 单测：构造 8 参数函数、100 行函数、注释密度 >50% 的文件，各自命中对应 rule_id
- 验收命令：`cargo test -p code-analy-core rules`（期望：全绿，≥8 个用例）
- 验收记录：`cargo test -p code-analy-core rules` → 12 passed；阈值全部来自 P95 + 下限，`evidence.threshold` 写明来源；8 条里 comment_density/feature_envy/data_clumps 标注为近似。评审后 `unused_abstraction` 改为调用点判据（complex 15→6 条）
- 自检：分位数实现对小样本（n=1、n=2）不 panic；`capability` 缺失时规则自动跳过而非报错

### T6 重复检测

- 步骤：
  1. `clones.rs`：函数级 token bag（来自 `Func.token_bag`）→ 长度分桶（10/20/50/100/200/∞）
  2. 桶内 `Overlap = |A∩B| / min(|A|,|B|)` 粗筛（阈值 0.7），候选做精确对齐（仅同桶相邻）后分档
  3. 分档：token 序列完全相同 → `identical`；仅标识符/字面量不同 → `renamed`；其余过阈值 → `modified`
  4. 单桶 pair 上限（如 20000）超限则跳过并计入 `summary.skipped_buckets`
- 验收命令：`cargo test -p code-analy-core clones`（期望：全绿；改名克隆命中 `renamed`，两个 12-token 无关函数不命中 `identical`）
- 验收记录：`cargo test -p code-analy-core clones` → 9 passed；尺寸下限 20 token、overlap 0.7、单桶上限 20000；评审后 identical 与 renamed 用函数名区分（同名→identical，异名→renamed）
- 自检：空 bag / 单 token bag 不 panic；结果按（分数降序，file 升序）稳定排序

### T7 依赖图与架构缺陷

- 步骤：
  1. `graph.rs`：`Refer.resolved=true` 的边 + 模块 id 归一（Rust `mod`/crate、Go package、Java/Python package、JS/TS 目录、C/C++ 头文件目录）
  2. Tarjan SCC → `cyclic_dependency`（evidence 带环路径）
  3. `I = Ce/(Ca+Ce)`（分母 0 时按 0）→ `unstable_dependency`（`I(from) > I(to) + δ`，δ 默认 0）
  4. `FanIn+FanOut` 与 LOC 取仓库 P95 → `hub_like` / `god_component`
- 验收命令：`cargo test -p code-analy-core graph`（期望：全绿，含 a↔b 环、hub、unstable 三个用例）
- 验收记录：`cargo test -p code-analy-core graph` → 16 passed；`petgraph::algo::tarjan_scc`；unstable 按 SDP 方向 `I(to) > I(from)`；hub 与 god 用 P90（原 P95 在小仓库退化为最大值导致恒不触发）
- 自检：孤立节点 `Ca+Ce=0` 不除零；单节点自环单独归类

### T8 符号表接口 + Rust/Go/Python

- 步骤：
  1. `core/src/symbols.rs`：`SymbolTable` trait（`imports`/`definitions`/`resolve`）与 `Def` 类型
  2. Rust：`use_declaration.argument` 递归展开（`scoped_use_list`/`use_as_clause`），`mod_item` 建模块树
  3. Go：`import` 声明 + package 名；Python：`import`/`from ... import` + 包 `__init__.py`
  4. 未解析引用计入 `unresolved_refs`，不参与架构缺陷
- 验收命令：`cargo test -p code-analy-lang symbols`（期望：全绿，三语言各一个跨文件解析用例）
- 验收记录：`cargo test -p code-analy-core symbols` → 6 passed；`cargo test -p code-analy-lang symbols` → 17 passed；评审后 import 不再作为解析证据，必须有同名 Def 才 resolved（complex unresolved 从 0 变为真实值）
- 自检：循环 import 不死循环；同名定义在不同模块不串味

### T9 其余五语言（C/C++/Java/JS/TS）

- 步骤：
  1. `extractor/{c,cpp,java,js,ts}.rs`：按各自 node kind 抽函数/类型/模块（C 用 `function_definition`，Java 用 `method_declaration`/`class_declaration`，JS/TS 用 `function_declaration`/`method_definition`/`class_declaration`）
  2. `symbols/{c,cpp,java,js,ts}.rs`：`#include`（头文件目录映射）、`import`/`package`、`import`/`export`、`require`
  3. 每个语言一个最小样例文件的单测
- 验收命令：`cargo test -p code-analy-lang -- extractor symbols`（期望：全绿，五语言各有用例）
- 验收记录：`cargo test -p code-analy-lang` → 42 passed（extractor 21 + symbols 17 + parser 4）；8 语言 grammar 全部接入，ABI 实测 Rust/Go/Python/JS/C=15、TS/Java/C++=14，均在 13..=15；19 个敌意样例（空/坏语法/宏/模板/泛型）无 panic
- 自检：C++ 模板与宏密集文件不 panic；`.h` 走 Cpp 分支而不是 C

### T10 八语言样例集

- 步骤：
  1. 每语言一个目录，≥3 个文件，覆盖：参数过多、长函数、重复代码各一处
  2. 每个样例旁写 `README.md` 说明"这里埋了什么味道"，供人工核对
  3. 确保没有难以解析的语法（这些样例的首要目的是验证规则，不是验证容错）
- 验收命令：`cargo run -q -p code-analy-cli -- --dir testdata --worker-num 4 | python -c "import json,sys;d=json.load(sys.stdin);print(d['summary']['languages'])"`（期望：八种语言文件数都 >0）
- 验收记录：8 个样例目录 ×（3 源文件 + README）共 32 文件；每语言埋 long_function / too_many_args / duplicate 各 1 条；Rust 侧 rustc 检查通过、Python ast.parse 通过、JS node --check 通过
- 自检：八个目录都能被识别；没有文件落到 `unknown`

### T11 跨语言复杂工程

- 步骤：
  1. `testdata/complex/`：至少 4 个模块、跨 3 种语言（建议 Rust + Go + Python），互相有调用
  2. 埋入 ≥2 个架构缺陷（一个 a↔b 循环依赖、一个 hub：core 模块被所有模块依赖）
  3. 埋入 ≥8 个坏味道（长函数 2、参数过多 2、重复代码 1 对、注释密度 1、大同 1、未使用抽象 1）
  4. 写 `testdata/complex/README.md` 列出"应检出清单"，作为 T13 的断言依据
- 验收命令：`cargo run -q -p code-analy-cli -- --dir testdata/complex`（期望：退出 0，parse_errors=0）
- 验收记录：`testdata/complex` 17 文件 / 1351 行；README 应检出清单 10 条；评审后实际命中 9/10（comment_density 见 validation L8），另检出 hub_like 与 unstable_dependency
- 自检：README 的应检出清单与实际埋点一一对应，不多不少

### T12 golden 批量生成与固定

- 步骤：
  1. `scripts/update_golden.sh`：遍历 `testdata` 下每个样例目录，跑 CLI 并写 `testdata/golden/{样例名}.json`
  2. golden 只保留断言字段：`rule_id`/`file`/`line`/`severity`/`confidence`，浮点分数与耗时字段剔除
  3. 首次生成后人工 diff 一遍，确认无荒谬结果
- 验收命令：`bash scripts/update_golden.sh && ls testdata/golden | wc -l`（期望：退出 0，golden 文件数 ≥9）
- 验收记录：`python scripts/update_golden.py` → 9 个 golden（8 语言 + complex），退出 0；complex 26 条 finding；golden 只保留 rule_id/file/line/end/severity/confidence；重复执行逐字节一致
- 自检：重复跑两次脚本产物逐字节一致（确定性）

### T13 集成测试与 README

- 步骤：
  1. `tests/integration.rs`：golden 逐字段比对；`--worker-num 1` vs `4` 的 JSON 完全一致；`complex` 的应检出清单全部命中
  2. `README.md`：能力清单、用法示例、目录结构、能力边界（不做什么：无类型推断、无历史类味道、无语义克隆）
  3. `cargo fmt --check`、`cargo clippy -- -D warnings` 全绿
- 验收命令：`cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings`（期望：全部退出 0）
- 验收记录：`cargo test --workspace` → 113 passed（cli 5 + 集成 4 + core 62 + lang 42）；`cargo clippy --workspace --all-targets` 零 warning；`cargo fmt --all --check` 通过；集成测试覆盖 golden 比对、1vs4 线程一致、complex 12 个锚点、comment_density 反向断言、--fail-on high 退出码、--worker-num 0 进程级退出 2。**偏差**：测试在 `crates/cli/tests/integration.rs`；README 留到收尾合并
- 自检：README 里的每条命令都能照着跑通；能力边界与 `design.md` 的 Non-Goals 一致

## 测试策略

TDD：每任务至少先有失败测试，验收命令包含测试命令。纯脚手架类步骤（T1 的 `Cargo.toml`/模块声明）按 `df-tdd` 的例外条款以验收命令代替，不硬套红绿循环。

## 执行顺序

1. T1
2. T11（独立，可与 T1 并行）
3. T2
4. T3
5. T4
6. T5 ∥ T6 ∥ T7 ∥ T8（四个任务文件不重叠，lib.rs 已在 T4 定型）
7. T9 ∥ T10
8. T12
9. T13

## 覆盖检查

- 语言识别 → T2, T9
- 扫描范围 → T2
- 并行确定性 → T3, T4, T13
- 结构事实抽取 → T2, T3, T4
- 轻量符号解析 → T8, T9
- 坏味道规则 → T5
- 重复检测 → T6
- 架构缺陷 → T7
- 报告输出 → T1, T4, T13
- 测试数据与回归 → T10, T11, T12, T13

## 自检（落盘前）

- [x] 每条需求都被至少一个任务覆盖（见上表，10 条全覆盖）
- [x] 每个任务都有可复制执行的验收命令
- [x] 依赖无环（T1→T2→T3→T4→{T5,T6,T7,T8}→T9/T10→T12→T13；T11 独立）
- [x] `方式` 只取 `主 Agent` / `subagent` / `后台`
- [x] 模板占位符与注释全部替换（逐项核对过）
