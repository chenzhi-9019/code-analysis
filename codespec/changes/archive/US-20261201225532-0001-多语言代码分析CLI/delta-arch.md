---
status: done
---

# 多语言代码分析 CLI 增量架构分析

## 变更背景

首版从零建立 code-analy：三个 crate 的 workspace、八语言解析与轻量符号表、四类分析（度量/规则/克隆/图）与 JSON 报告，外加 testdata 回归资产。需求见 `delta-spec.md`（`Skipped`，基线十条需求即本次范围），实现单元见 `delta-design.md` 的 `## Changes`。

**事实源说明**：本次是绿地，仓库内没有源码可供实读。下表的模块路径、接口与依赖方向均取自 `docs/arch.md`（§4.1 分层图、§5.1 时序图、§6.1 实体图）与 `delta-design.md`（`## Changes` 十四行），不凭推测补行。实现落地后按 `delta-design.md` 的 `## Baseline Diff` 校正 `docs/arch.md`。

## 待修改模块

| 模块 | 现有职责 | 本次改动 | 影响面 |
|---|---|---|---|
| `crates/cli`（新增） | 无 | 参数 `--dir`/`--worker-num`/`--fail-on`；JSON→stdout、摘要→stderr；退出码 0/1/2 | 进程边界，无上游调用方 |
| `crates/core::scan`（新增） | 无 | 扩展名→语言映射、跳过目录、`unknown_files`/`skipped_files` 计数 | 只被 `cli` 调用 |
| `crates/core::facts`（新增） | 无 | `Facts`/`Func`/`Type`/`Module`/`Refer` 与排序键 | 被 `lang` 与全部分析模块引用 |
| `crates/core::symbols`（新增） | 无 | 导入表/定义索引/作用域接口（语言无关部分） | 被 `rules`/`clones`/`graph` 调用 |
| `crates/core::metrics`（新增） | 无 | LOC、参数数、分支数、认知复杂度、token 数 | 被 `rules`、`graph`（LOC 分位数）、`report` 调用 |
| `crates/core::rules`（新增） | 无 | 八条规则 + 分位数策略 → `Finding` | 被 `report` 消费 |
| `crates/core::clones`（新增） | 无 | 归一化→长度分桶→Overlap 粗筛→精排→三档 | 被 `report` 消费 |
| `crates/core::graph`（新增） | 无 | 模块依赖图、Tarjan SCC、`I=Ce/(Ca+Ce)`、四类缺陷 | 被 `report` 消费 |
| `crates/core::report`（新增） | 无 | JSON schema（`version`/`summary`/`findings`）、稳定排序、摘要渲染 | 唯一出口，被 `cli` 调用 |
| `crates/lang::parser`（新增） | 无 | 八 grammar 注册、ABI 自检、rayon 并行解析、`parse_errors` | 被 `cli` 间接调用 |
| `crates/lang::extractor`（八份，新增） | 无 | AST→`Facts`；token 归一化 | 实现 `core::facts` 的输入契约 |
| `crates/lang::symbols`（八份，新增） | 无 | 每语言导入表、定义索引、局部作用域栈 | 实现 `core::symbols` 的接口 |
| `testdata`（新增） | 无 | 八语言样例、`testdata/complex`、`golden/` | 被集成测试读取，不进生产二进制 |
| `tests`（新增） | 无 | golden 比对、单/多线程一致性、complex 验收 | 只依赖 `cli` 的公开行为 |

## 直接关联模块

绿地，一跳内没有既有源码模块。与待改模块有直接调用关系的只有外部依赖 crate：

| 模块 | 与待改模块的关系 | 本次是否要动 | 理由 |
|---|---|---|---|
| `tree-sitter`（0.27.2）+ 八个 grammar crate | 被 `lang::parser` 调用 | 否 | 固定版本并锁 Cargo.lock；ABI 区间 `13..=15`，`tree-sitter-rust` 为 15 |
| `rayon` | 被 `lang::parser` 调用 | 否 | 只用到线程池与 `par_iter` |
| `petgraph` | 被 `core::graph` 调用 | 否 | 只用到 SCC 与度统计 |
| `serde`/`serde_json` | 被 `core::report` 与 golden 测试调用 | 否 | schema 由本次定义，库本身不动 |
| `ignore` | 被 `core::scan` 调用 | 否 | `.gitignore` 语义 |
| `clap` | 被 `crates/cli` 调用 | 否 | derive 风格 |

## 接口与依赖变化

全部为新增，无改动与删除：

| 接口 | 形态 | 谁实现 | 谁调用 |
|---|---|---|---|
| `core::facts::Facts` | 结构体（四个集合：Func / Type / Module / Refer） | `lang::extractor` 产出 | 全部分析模块 |
| `lang::extractor::Extractor` | trait：`lang()` / `extract(path, src) -> FileFacts` | 八份语言实现 | `lang::parser` |
| `core::symbols::SymbolTable` | trait：`imports()` / `definitions()` / `resolve(refer)` 返回可空的 `Def` | `lang::symbols` 八份 | `rules`/`clones`/`graph` |
| `core::report::Report` | 结构体：`version`/`summary`/`findings` | `report` | `cli` 序列化到 stdout |
| CLI 契约 | `--dir PATH`（必填）、`--worker-num N`（默认 min(核数,32)）、`--fail-on none\|high\|medium` | `cli` | 用户 / CI |

依赖方向：`cli → lang → core`，`core` 不依赖 `lang`（facts 与 SymbolTable 接口定义在 core，由 lang 实现）。**无环**。

## 时序图（必需）

```mermaid
sequenceDiagram
    participant U as 用户/CI
    participant CLI as crates/cli
    participant SCAN as core::scan
    participant PAR as lang::parser
    participant EX as lang::extractor
    participant SYM as core::symbols
    participant AN as core::rules/clones/graph/metrics
    participant REP as core::report
    U->>CLI: code-analy --dir R --worker-num N
    CLI->>SCAN: 枚举 R 并分派语言
    SCAN-->>CLI: 文件列表 + unknown/skipped 计数
    CLI->>PAR: parse(files, N 线程)
    PAR->>EX: extract(path, src)（并行）
    EX-->>PAR: FileFacts（含 token 流）
    PAR-->>CLI: Facts + parse_errors
    CLI->>SYM: 建导入表与定义索引
    SYM-->>AN: 带 resolved 的 Facts
    AN-->>REP: Finding 列表
    REP-->>U: stdout JSON + stderr 摘要 + 退出码
```

## UML 图（必需）

```mermaid
classDiagram
    class Facts {
        +Vec~Func~ funcs
        +Vec~Type~ tys
        +Vec~Module~ modules
        +Vec~Refer~ refers
        +sort_keys()
    }
    class Func {
        +String file
        +usize start
        +usize end
        +u32 params
        +u32 branches
        +u32 cog_complexity
        +u32 tokens
        +Vec~String~ token_bag
    }
    class Module {
        +String id
        +Option~String~ parent
        +u32 loc
        +u32 fan_in
        +u32 fan_out
        +f64 instability()
    }
    class Refer {
        +String from_module
        +String to_module
        +String name
        +bool resolved
    }
    class Finding {
        +String rule_id
        +String severity
        +String confidence
        +Location loc
        +Evidence evidence
    }
    Facts *-- Func
    Facts *-- Module
    Facts *-- Refer
    Finding --> Location
```

## 其他视图（按需）

本次新增三个 crate，组件结构确实发生变化，组件图保留：

```mermaid
flowchart LR
    subgraph CLI["crates/cli"]
        ARGS["args"]
        EMIT["emit + exit code"]
    end
    subgraph LANG["crates/lang"]
        REG["parser: grammar 注册 + 并行"]
        EXT["extractor ×8"]
        ST["symbols ×8"]
    end
    subgraph CORE["crates/core"]
        SCAN["scan"]
        FACTS["facts"]
        SYM["symbols 接口"]
        AN["metrics/rules/clones/graph"]
        REP["report"]
    end
    ARGS --> SCAN --> REG --> EXT --> FACTS
    ST --> SYM
    FACTS --> SYM --> AN --> REP --> EMIT
```

## 对整体架构的影响

- **分层**：确立三层（cli / lang / core），`lang` 是唯一接触 tree-sitter 的地方。
- **依赖方向**：单向 `cli → lang → core`，无环；`core` 不感知具体语言（八语言只出现在 `lang`）。
- **部署形态**：无变化，仍是单机 CLI，无服务、无网络、无外部工具链。
- **对 `docs/arch.md` 的影响**：§4.1 的模块图由「目标形态」落为「真实文件路径」；§6.1 的 `DEF` 实体若在实现中被合并进 `Refer`，需删掉该实体（见 `delta-design.md` 的 `## Baseline Diff`）。

## 风险与回滚

| 风险 | 连带影响 | 应对 |
|---|---|---|
| 八份 extractor + 八份 symbols 的重复结构 | `lang` crate 内文件暴增，改一处语言要记得改同类 | 提取 `Extractor`/`SymbolTable` 两个 trait 固定形状；每个语言一个目录 |
| C/C++ `#include` 未解析率高 | `graph` 的模块边缺失，架构缺陷漏报 | 未解析率进 `summary`，超 30% 时在摘要显式降级 |
| ABI 顶格（grammar 15 / 运行时上限 15） | 升 grammar 即加载失败 | Cargo.lock 锁死 + `parser` 启动自检 |
| golden 随规则调整变红 | 回归噪声掩盖真实回归 | 只断言 `rule_id`/`file`/`line`/`severity`，浮点分数不进 golden |

回滚：本次全部为新增文件（三个 crate、`testdata`、`tests`），删除即回到空仓库；无数据迁移、无对外接口、无部署变更。`docs/arch.md` 的回滚只需恢复本次提交前的版本。
