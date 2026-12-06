---
status: done
---

# code-analy 系统架构设计文档

> 首版实现前编写，描述**目标架构**；实现落地后以代码为准更新本文件。方法选型依据见 `tmp/analy.md`。

## 变更记录

| 日期 | 变更 | 说明 |
|---|---|---|
| 2026-12-01 | 初版 | 随 `US-20261201225532-0001` 建立，绿地目标架构 |

## 1. 引言与背景

### 1.1 编写目的

固定 code-analy 的分层、组件边界与依赖方向，作为后续每次变更的架构基线。

### 1.2 业务背景

需要评估陌生代码库时，"哪里有问题"目前靠人读。本工具把这件事变成一次命令 + 一份可在 CI 里回归的清单。

### 1.3 核心目标

- 一次扫描输出两类结果：坏味道清单与架构缺陷清单。
- 八种语言（C/C++/Python/Java/Rust/Go/JS/TS）共用一套事实模型与规则。
- 并行度不影响输出，结果可 golden 回归。

### 1.4 术语表

| 术语 | 含义 |
|---|---|
| facts | 从源码抽出的结构事实：函数、类型、模块、引用、提交 |
| 轻量符号表 | 导入表 + 定义索引 + 局部作用域栈，不含类型推断 |
| finding | 一条带位置、证据与置信度的分析结果 |
| 分位数阈值 | 用被分析仓库自身的分布定阈值，不用出厂固定值 |

## 2. 架构设计原则与约束

### 2.1 设计原则

1. **facts 是一等公民**：先落结构事实，再在上面做查询；每个分析都是 facts 上的查询，不各自遍历 AST。
2. **语言差异只允许出现在 extractor 与符号表**：facts 类型、规则、度量、图算法全部语言无关。
3. **组件边界来自语言原生模块系统**：Rust `mod`/crate、Go package、Java/Python package、JS/TS 文件+目录、C/C++ 头文件目录。
4. **无外部进程依赖**：不调 LSP、不调编译器、不联网。

### 2.2 约束条件

| 约束 | 来源 | 影响 |
|---|---|---|
| tree-sitter 运行时 ABI 区间 `13..=15` | 0.27.2 的 `api.h` | `tree-sitter-rust` 0.24.2 的 grammar 恰为 15，顶格无余量；需锁 Cargo.lock + 启动自检 |
| `QueryCursor::matches` 返回 `StreamingIterator` | 0.24.0 起 | 必须 `use tree_sitter::StreamingIterator`；text 只收 `&[u8]` |
| 不做类型推断 | 选型结论 | 特性依恋/数据泥团只能给近似信号，输出须标置信度 |
| 单机 CLI | 选型结论 | 无服务端、无部署形态、无多租户 |

## 3. 业务架构与系统上下文

```mermaid
flowchart LR
  U["开发者 / CI"] -->|"--dir, --worker-num"| CLI["code-analy CLI"]
  CLI -->|"JSON (stdout)"| CI2["CI 断言 / 后续工具"]
  CLI -->|"摘要 (stderr)"| U
  CLI -.->|"读取"| REPO["被分析的代码仓库"]
  TD["testdata（样例 + complex 工程 + golden）"] -.->|"回归输入"| CLI
```

## 4. 逻辑架构与技术选型

### 4.1 分层与模块架构图

```mermaid
flowchart TD
  subgraph cli["crates/cli"]
    ARGS["参数解析 --dir / --worker-num / --fail-on"]
    OUT["输出与退出码"]
  end
  subgraph core["crates/core"]
    SCAN["scan：目录枚举与语言识别"]
    FACTS["facts：IR 类型与表"]
    SET["settings：灵敏度 → 每规则阈值"]
    SYM["symbols：导入表/定义索引/作用域"]
    MET["metrics：规模与复杂度"]
    RULES["rules：规则表与 finding"]
    CLONES["clones：归一化/分桶/相似度"]
    GRAPH["graph：依赖图/环/分位数阈值"]
    REPORT["report：JSON schema + 摘要"]
  end
  subgraph lang["crates/lang"]
    EX["extractor：8 语言 AST → facts"]
    ST["symbol table：8 语言符号表"]
    TS["tree-sitter 绑定与 grammar 注册"]
  end
  ARGS --> SCAN
  SCAN --> EX
  EX --> FACTS
  ST --> SYM
  FACTS --> SYM
  FACTS --> SET
  SET --> MET
  SET --> RULES
  SET --> CLONES
  SET --> GRAPH
  SYM --> MET
  SYM --> RULES
  SYM --> CLONES
  SYM --> GRAPH
  MET --> REPORT
  RULES --> REPORT
  CLONES --> REPORT
  GRAPH --> REPORT
  REPORT --> OUT
  TS --> EX
```

依赖方向单向：`cli → lang → core`，`core` 不反向依赖 `lang`（facts 类型定义在 core，extractor 实现它）。

### 4.2 核心技术栈选型表

| 层 | 选型 | 版本 | 理由 |
|---|---|---|---|
| 语法解析 | tree-sitter + 8 个 grammar crate | 0.27.2 / 各 grammar | 原生 Rust 绑定、增量、错误恢复、多语言同一套 API |
| 并行 | rayon | 1.x | CPU-bound，线程池即可，无进程序列化 |
| 图算法 | petgraph | 0.8 | Tarjan SCC 与度分布现成 |
| 目录遍历 | ignore | 0.4 | 尊重 `.gitignore`，与跳过规则叠加 |
| 序列化 | serde + serde_json | 1.x | JSON schema 与 golden 回归 |
| 参数解析 | clap | 4.x | derive 风格，子命令可留 |
| 错误 | thiserror（core/lang）/ anyhow（cli） | — | 库不 panic，应用层聚合上下文 |

### 4.3 关键架构决策与取舍

> 实现补充（2026-12-02）：`lang::extractor` 除 `Facts` 外还产出 `ImportEdge`/`Def`（符号表输入）与 `Call`（调用点事实）；
> `core::symbols::resolve` 只认「目标模块里存在同名 `Def`」，导入不作证据。详见 `design.md` D8–D10。

| 决策 | 选择 | 否掉的替代 | 详见 |
|---|---|---|---|
| 语言解析深度 | AST + 轻量符号表，不做类型推断 | LSP 编排 / ra_ap+libclang 混合 | `design.md` D2 |
| 并行模型 | rayon 线程池 | 进程池 / 双模 | `design.md` D3 |
| 组件边界 | 语言原生模块系统 | 文件级 / build 包级 | `design.md` D4 |
| 输出形态 | JSON(stdout) + 摘要(stderr) | Markdown 报告 / SARIF | `design.md` D5 |
| 阈值 | 仓库内分位数 | 出厂固定值 | `design.md` D6 |
| 重复检测 | Overlap 粗筛 + 按簇合并 | 纯余弦 / 成对罗列 | `design.md` D7、D12 |
| 判定灵敏度 | 单一 `--sensitivity` + 三段插值 | 三档预设 / 逐规则参数 | `design.md` D11 |

## 5. 核心业务流程

### 5.1 一次扫描的时序

```mermaid
sequenceDiagram
  participant U as 用户
  participant CLI as crates/cli
  participant SCAN as core::scan
  participant EX as lang::extractor
  participant SYM as core::symbols
  participant SET as core::settings
  participant AN as core::{metrics,rules,clones,graph}
  participant REP as core::report
  U->>CLI: code-analy --dir R --worker-num N
  CLI->>SCAN: 枚举 R（跳过 target/node_modules/vendor/build/dist/.git）
  SCAN->>SCAN: 按扩展名分派语言，统计未知/跳过
  SCAN->>EX: 文件列表（rayon 并行，N 线程）
  EX->>EX: tree-sitter 解析（has_error 计入 parse_errors）
  EX-->>SYM: facts（函数/类型/模块/引用/token 流）
  SYM->>SYM: 建导入表与定义索引，解析引用
  CLI->>SET: Settings::new(sensitivity, &facts)
  SET-->>CLI: 每规则阈值（percentile/floor/effective）
  SYM->>AN: 带解析结果的 facts + &Settings
  AN-->>REP: findings（rule_id/位置/证据/置信度）
  REP-->>U: stdout JSON + stderr 摘要 + 退出码
```

### 5.2 关键异常与降级

| 情况 | 处理 |
|---|---|
| 单文件语法错误 | 不丢弃该文件；计入 `summary.parse_errors`，其 facts 标 `partial: true` |
| 符号未解析率高（>30%） | 摘要给出告警，架构缺陷降级为模块级近似并标注 |
| 重复检测桶过大 | 超单桶 pair 上限则跳过该桶并计入 `summary.skipped_buckets` |
| `--worker-num` 非法（0 或超范围） | 参数错误，退出码 2，不启动扫描 |

## 6. 核心数据架构

### 6.1 核心实体

```mermaid
erDiagram
  MODULE ||--o{ MODULE : "父/子"
  MODULE ||--o{ FUNC : "包含"
  MODULE ||--o{ TYPE : "包含"
  FUNC ||--o{ REFER : "发出"
  FUNC ||--o{ CALL : "调用"
  REFER }o--|| DEF : "解析到"
  DEF ||--|| FUNC : "或"
  DEF ||--|| TYPE : "或"
  MODULE ||--o{ EDGE : "出边"
  EDGE }o--|| MODULE : "入边"
  FINDING }o--|| RULE : "由规则产生"
```

### 6.2 存储与流转

首版**不落库**：facts 只在内存中存在，随进程结束消失。理由：单次扫描的规模在十万文件以内时内存足够；落库（redb/sqlite）与增量缓存都是 Non-Goal。`golden` 文件是唯一的持久化形态。

### 6.3 数据一致性

无并发写入共享 facts 的场景：并行只发生在"文件 → 单文件 facts"这一段，收集后按文件路径排序再归并，保证输出确定性。

## 7. 物理部署与网络架构

不存在部署形态：单机 CLI 进程，无网络监听、无外部服务调用。分发方式为 `cargo install` 或直接分发二进制。

## 8. 非功能性需求设计

| 属性 | 设计 |
|---|---|
| 性能 | 文件级并行；复杂度度量 O(节点数)；重复检测受单桶 pair 上限约束 |
| 可靠性 | 解析失败不中断整体；单文件失败只影响该文件 |
| 可观测性 | `summary` 输出各语言文件数、parse_errors、unresolved_refs、skipped_buckets、耗时 |
| 安全 | 只读源码，不执行被分析代码；不跟随符号链接 |

## 9. 架构演进与风险评估

### 9.1 演进路线

1. **首版已落地（2026-12-02）**：八语言全部接入（ABI 实测 14/15 混合）；坏味道 7 条 + 重复三档 + 架构缺陷四类；113 个测试与 9 份 golden 通过。实测自噬：扫本仓 31 文件得 590 条 finding（`unused_abstraction` 与 `duplicate` 占多数），精度仍需 Top-K 收敛。
2. 增量：facts 落库 + 按文件哈希缓存。
3. 增量：SimHash 候选生成替代桶内全比较。
4. 可选：`--git` 接入历史类味道（发散式变化/霰弹式修改）。

### 9.2 潜在风险与应对

| 风险 | 影响 | 应对 |
|---|---|---|
| 八语言符号表工作量 | 首版工期 | 先做 Rust/Go/Python，其余三语言给"未解析率高"的降级路径 |
| C/C++ `#include` 语义 | 未解析率偏高 | 头文件目录映射 + 未解析率指标暴露 |
| grammar ABI 顶格 | 升级即失败 | Cargo.lock 锁死 + 启动自检 |
| golden 维护成本 | 每次规则改动都变红 | `--update-golden` 需人工复核 diff |

### 9.3 技术债务台账

| 债务 | 现状 | 计划 |
|---|---|---|
| 桶内 O(n²) 比较 | 首版用 pair 上限兜住，且**超限静默跳过、未计数**（评审 R24） | 补 `summary.skipped_buckets`，再用 SimHash 替换 |
| 无类型推断 | 特性依恋/数据泥团只给近似；`feature_envy` 退化为「import 密度」 | 长期不解决，靠置信度标注；需要精度时接 `ra_ap_*` |
| C/C++ 宏未展开 | token 流里只能看到 `token_tree` | 记录宏密度并提示 |
| `feature_envy` 判据依赖字段访问前缀 | 已改成字段级判据（D14），但 `self`/`this` 之外无法归属，Go/C/C++ 不触发 | 类型推断或语言特定判据（新 US） |
| `comment_density` 判据弱 | `token_bag` 丢弃注释，判据退化为 `tokens/loc`；标注集里仍有误伤（L8） | 在 `Func` 上补 `comment_lines` 字段（新 US） |
| 宏内 identifier 会掩盖真死代码 | 宏实参里出现的名字都算「被提到」，只被宏引用的私有无用函数不再被报（D15 的已知代价） | 需要严格模式时加 `--no-macro-refs` 开关（未做） |
| `feature_envy` 依赖 `self`/`this` 前缀 | 别名（`let s = self`）与 Go/C/C++（无 `self`）判定失真，后者结构性不触发 | 类型推断是另一个量级的工程；当前口径写进 README |
| 模块边界只有目录层级 | `Facts.modules` 由函数所在文件派生（D10） | 各语言原生 package/`mod` 识别（新 US） |
| 文件超 400 行 | `rules.rs`、`graph.rs`、`clones.rs` 都超 400 行（`settings.rs` 342 行） | 拆分规则表、图检测器与簇渲染（L11） |

## 10. UML 视图

### 10.1 类图（facts 与规则的核心类型）

```mermaid
classDiagram
  class Facts {
    +Vec~Func~ funcs
    +Vec~Type~ tys
    +Vec~Module~ modules
    +Vec~Refer~ refers
  }
  class Func {
    +String file
    +usize start
    +usize end
    +u32 params
    +u32 branches
    +u32 cog_complexity
    +u32 tokens
    +bool in_trait_impl
    +bool is_public
    +bool in_test_module
    +u32 self_field_access
    +u32 other_field_access
  }
  class Module {
    +String id
    +Option~String~ parent
    +u32 loc
    +f64 instability
  }
  class Finding {
    +String rule_id
    +String severity
    +String confidence
    +Location loc
    +Evidence evidence
  }
  Facts --> Func
  Facts --> Module
  Finding --> Location
```

### 10.2 组件图

```mermaid
flowchart LR
  cli["crates/cli"] --> lang["crates/lang"]
  cli --> core["crates/core"]
  lang --> core
  core --> serde["serde_json"]
  core --> petgraph["petgraph"]
  lang --> ts["tree-sitter + 8 grammars"]
  core --> ignore["ignore"]
```

## 附录

### A. 参考资料

- `tmp/analy.md`：方法选型与实测证据。
- `tmp/research/01-parsing.md`：tree-sitter 版本与 API 事实。
- `tmp/research/02-smells-similarity.md`：坏味道分级与相似度边界。
- `codespec/specs/spec.md`、`codespec/specs/design.md`：需求与决策基线。
