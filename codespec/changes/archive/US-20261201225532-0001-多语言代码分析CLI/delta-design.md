---
status: done
---

# 多语言代码分析 Design Delta

## Context

`delta-spec.md` 声明了 `Skipped`：本次不涉及需求变更，基线十条需求就是本次要实现的东西。`docs/arch.md` 已建立（目标架构，首版实现前编写）。`design.md` 的 D1–D7 与本次同源，不需要新增决策。

因此本文件的职责是**把基线需求翻译成实现单元**，并预告实现完成后基线哪几节要按实际情况校正。

## Scope

本次不涉及需求变更。实现范围 = 基线 `spec.md` 十条需求的全部：

1. 语言识别（八语言，扩展名分派）
2. 扫描范围（跳过构建目录、不跟随符号链接）
3. 并行确定性（`worker_num` 不改变输出）
4. 结构事实抽取（函数/类型/模块 + 规模与复杂度）
5. 轻量符号解析（导入表、定义索引、局部作用域、未解析计数）
6. 坏味道规则（八条 + 证据与置信度）
7. 重复检测（归一化、分桶、三档输出）
8. 架构缺陷（环、不稳定、hub、神组件，分位数阈值）
9. 报告输出（JSON + 摘要 + 退出码）
10. 测试数据与回归（八语言样例、complex 工程、golden）

## Changes

| 实现单元 | 新增/修改 | 内容 | 对应基线需求 |
|---|---|---|---|
| 工作区根 `Cargo.toml` | 新增 | `[workspace] members = ["crates/cli","crates/core","crates/lang"]`，共享依赖版本 | 报告输出（可编译前提） |
| `crates/cli` | 新增 | `--dir`（必填）、`--worker-num`（默认 min(核数,32)）、`--fail-on`；JSON→stdout、摘要→stderr；退出码 0/1/2 | 报告输出 |
| `crates/core::scan` | 新增 | 扩展名→语言映射、跳过目录、`unknown_files`/`skipped_files` 计数 | 语言识别 / 扫描范围 |
| `crates/core::facts` | 新增 | `Facts`/`Func`/`Type`/`Module`/`Refer` 与排序键 | 结构事实抽取 |
| `crates/lang::parser` | 新增 | 八 grammar 注册、`set_language` ABI 自检、rayon 并行解析、`parse_errors` 计数 | 并行确定性 / 结构事实抽取 |
| `crates/lang::extractor`（八份） | 新增 | AST→facts；token 归一化（标识符→`ID`、字面量→`LIT`、丢注释） | 结构事实抽取 / 重复检测 |
| `crates/lang::symbols`（八份） | 新增 | 导入表、定义索引、局部作用域栈；`resolved` 与 `unresolved_refs` | 轻量符号解析 |
| `crates/core::metrics` | 新增 | LOC、参数数、分支数、认知复杂度、token 数 | 结构事实抽取 / 坏味道规则 |
| `crates/core::rules` | 新增 | 八条规则（`too_many_args`/`long_function`/`large_type`/`duplicate`/`comment_density`/`unused_abstraction`/`feature_envy`/`data_clumps`）+ 分位数策略 | 坏味道规则 |
| `crates/core::clones` | 新增 | 归一化 → 长度分桶 → Overlap 粗筛 → 精排 → 三档 | 重复检测 |
| `crates/core::graph` | 新增 | 模块依赖图、Tarjan SCC、`I=Ce/(Ca+Ce)`、度与 LOC 分位数、四类缺陷 | 架构缺陷 |
| `crates/core::report` | 新增 | JSON schema（`version`/`summary`/`findings`）、稳定排序、摘要渲染 | 报告输出 |
| `testdata/` | 新增 | 八语言样例各 ≥3 个已知坏味道；`testdata/complex` 跨语言工程；`golden/` | 测试数据与回归 |
| `tests/`（集成测试） | 新增 | golden 逐字段比对、单/多线程一致性、complex 验收 | 并行确定性 / 测试数据与回归 |

结构影响一句话：新增三个 crate，依赖方向 `cli → lang → core` 单向，无循环；`core` 不感知任何具体语言。

### df-simple 简化拷问结果

对每个新增构件问「删掉它，哪条验收判据会失败」：

| 构件 | 删掉后失败的判据 | 结论 |
|---|---|---|
| `crates/lang`（而非把 grammar 塞进 core） | core 的单测将被迫编译 8 个 grammar，CI 时间不可接受 | 保留，理由是可验证的编译成本 |
| `core::symbols` | 「轻量符号解析」两条场景全失败 | 保留 |
| `core::metrics` | 「结构事实抽取」场景失败 | 保留；曾考虑并入 `rules`，但 `graph`（LOC 分位数）与 `report` 也要用，合并会制造反向依赖 |
| `core::clones` | 「重复检测」场景失败 | 保留 |
| `core::graph` | 「架构缺陷」四条场景失败 | 保留 |
| `Finding.confidence` | 「坏味道规则」要求带置信度 | 保留 |
| 首版不做 facts 落库/缓存/SimHash | 无判据要求 | 已在 Non-Goals，不是"先放着以后用" |

净减少的概念数：0（没有可删构件）；净新增概念数：3 个 crate + 7 个 core 模块 + 8×2 语言实现，每一个都能指到一条判据。

## Baseline Diff

实现完成后，基线按下面的方式校正（本文件是合并的唯一依据）：

| 基线文件 | 章节 | 变成什么 |
|---|---|---|
| `specs/spec.md` | — | 不变。无需求差异 |
| `specs/design.md` | — | 不变。D1–D7 与实现同源 |
| `docs/arch.md` | §4.1 分层与模块架构图 | 把 `lang` 内部模块名落实为真实文件路径；`symbols` 拆成"语言侧实现 + core 侧接口"两段 |
| `docs/arch.md` | §5.1 时序图 | 按真实调用顺序校正（`metrics` 在 `rules` 之前还是之后，以实现为准） |
| `docs/arch.md` | §6.1 核心实体 | 以真实 struct 字段为准；若 `Refer→DEF` 被合并进 `Refer{to_module,to_name,resolved}`，删掉 `DEF` 实体 |
| `docs/arch.md` | §9.1 演进路线 | 把第 1 条标为「已落地」，补首版实测的未解析率 |
| `docs/arch.md` | §9.3 技术债务台账 | 按实现补充：C/C++ 宏未展开的实际影响、桶上限实测值 |
| `README.md` | 全文 | 首版完成后新建：能力清单、使用方式（`--dir`/`--worker-num`/`--fail-on` 示例）、目录结构、能力边界（不做什么） |

## Risks / Rollback

| 风险 | 触发条件 | 应对 |
|---|---|---|
| 八语言符号表工量超预期 | 第 4 个语言起开始重复实现导入解析 | 先落 Rust/Go/Python，其余语言允许 `unresolved_refs` 偏高并在摘要降级，不以牺牲确定性换覆盖 |
| C/C++ `#include` 语义脏 | 头文件不在扫描范围内 | 头文件目录参与模块映射；未解析率进 summary 并在超 30% 时降级 |
| golden 变红噪声 | 规则或阈值调整 | `--update-golden` 必须人工复核 diff；golden 只断言 finding 的关键字段（rule_id/file/line/severity），不断言浮点分数 |
| ABI 顶格 | grammar 升级到 16 | Cargo.lock 锁死；启动自检打印每个 grammar 的 ABI 号 |

回滚方式：本次全部是新增文件（三个 crate、testdata、tests、docs/arch.md），无数据迁移、无对外接口、无部署；删除新增目录即回到空仓库状态。`codespec/` 下的基线文档回滚只需恢复本次提交前的版本。
