---
status: done
---

# Design

> 完整的项目级架构（上下文、分层、时序、UML）由 `df-arch` 成文并并入 `docs/arch.md`；本文件只写决策、风险，以及本次确定下来的组件骨架。

## Context

尚未实现。本工程从零开始，当前的 `codespec/` 是唯一产物；`tmp/analy.md` 是方法选型结论，`tmp/research/` 是证据底稿，仓库内没有任何源码、`Cargo.toml` 或 ADR。

既有约束（来自调研，均已核实）：

- tree-sitter 运行时 0.27.2 接受 ABI `13..=15`；`tree-sitter-rust` 0.24.2 的 grammar 恰好是 15（顶格，上界无余量）。
- `QueryCursor::matches` 自 0.24.0 起返回 `StreamingIterator`，text 参数只接受 `&[u8]`。
- 八个语言 grammar crate 全部 MIT，均为 tree-sitter org 官方维护。
- 单机 CLI：无服务端、无网络、不依赖外部工具链（这是否掉 LSP 方案的前提）。

## Goals / Non-Goals

**Goals:**

- 一次扫描交出院线内两类结果：坏味道清单 + 架构缺陷清单。
- 八语言共用一套 facts 与规则，语言差异只在 extractor 与符号表。
- 并行度不影响输出，可作 golden 回归。
- testdata 能在 CI 里证明「分析成功」，不靠人眼看。

**Non-Goals:**

- 不做类型推断、宏展开、跨语言符号解析。
- 不做 git 历史类味道（发散式变化/霰弹式修改）、不做 Type-4 语义克隆、不接 LLM。
- 不做增量缓存、SARIF、Markdown 报告、LSP/IDE 集成。
- 不对全世界的代码承诺精确率，只承诺在 testdata 与自建标注集上可度量。

## Decisions

### D1 三 crate workspace：cli / core / lang

- 选择：`crates/cli`（参数与输出）、`crates/core`（facts 类型 + 度量/规则/克隆/图/报告）、`crates/lang`（八 grammar、extractor、符号表），依赖方向 `cli → lang → core`。
- 理由：八个 grammar 是重依赖且编译慢，隔离后 core 的单测不必拖 grammar 一起编；facts 类型放在 core，逼着 extractor 保持语言无关。
- 否掉的替代：单 crate —— 任何一次 core 测试都要编 8 个 grammar；`lang` 依赖 `cli` —— 反向依赖会让 CLI 无法独立替换输出格式。

组件骨架（完整版在 `docs/arch.md`）：

```mermaid
flowchart LR
  A["cli: --dir / --worker-num"] --> B["core::scan"]
  B --> C["lang: parse + extract facts"]
  C --> D["core::symbols"]
  D --> E["core::metrics + rules"]
  D --> F["core::clones"]
  D --> G["core::graph"]
  E --> H["core::report (JSON + stderr summary)"]
  F --> H
  G --> H
```

crate 依赖方向（无环）：

```mermaid
flowchart TD
  cli --> lang
  cli --> core
  lang --> core
```

### D2 八语言统一在「AST + 轻量符号表」这一层

- 选择：每语言一个 extractor + 一个符号表（导入表、定义索引、局部作用域），不做类型推断。
- 理由：类型推断是 rust-analyzer/clangd/pyright 的活，八语言各做一遍不现实；而「这个字段属于谁」靠导入表 + 定义索引就够。
- 否掉的替代：LSP 编排 —— CLI 变成外部工具链安装器，CI 与测试都依赖外部进程；`ra_ap_*`+libclang 混合 —— 三套异构技术栈、三份编译时间与错误模型。

### D3 并行用 rayon 线程池

- 选择：`--worker-num` 映射到 rayon 线程池大小；文件级并行，单文件内串行。
- 理由：解析与相似度都是 CPU-bound，几乎没有 IO 等待；`Tree` 不跨线程共享的约束只在单文件内。
- 否掉的替代：进程池 —— 跨进程传 facts 要序列化，首版复杂度高一个量级；`--mode` 双模 —— 两套调度都要测。

### D4 组件边界 = 语言原生模块系统

- 选择：Rust `mod`/crate、Go package、Java package、Python package、JS/TS 文件+目录、C/C++ 头文件目录，统一映射到 module id。
- 理由：架构坏味道需要「组件」粒度；文件级图会让环检测全是噪声。
- 否掉的替代：文件级依赖图 —— 上千节点、hub 全是叶子；build 清单包级 —— 散装 C 代码拿不到构建清单。

### D5 输出 JSON(stdout) + 摘要(stderr)

- 选择：固定 schema（`version`/`summary`/`findings`），findings 按 file/line/rule 稳定排序。
- 理由：golden 回归与 CI 断言需要机读输出，摘要给人看；两者分流才不互相污染。
- 否掉的替代：Markdown 报告 —— 多一个渲染模块与模板；SARIF —— 规则元数据与 schema 是另一块工作量。

### D6 阈值一律取仓库内分位数

- 选择：规则只声明策略（如 `percentile: 95`；hub 与神组件用 `percentile: 90`），报告头打印本次阈值与本仓库 P50/P90/P95。分位数与绝对下限都随 `--sensitivity` 在三段端点间插值，`0.5` 与首版常量逐一相等。
- 理由：Arcan 官方放弃了固定 LOC 阈值，采用「系统阈值 + 基准语料阈值」；EMSE 2016 指出检测器结果因定义主观而互不一致；固定阈值跨仓库不可移植。**实现修正**：最近秩 P95 在模块数 ≤19 时等于最大值，`>` 比较永不触发，因此 hub/神组件降到 P90。
- 否掉的替代：出厂固定阈值（如 WMC>50、方法>100 行）。

### D8 解析只认定义，不认导入

- 选择：`Refer.resolved` 的唯一依据是「目标模块里存在同名 `Def`」；导入表只用于建立模块边，不作为「名字存在」的证据。
- 理由：把「命中自己的 import 边」当证据会让任何 import 都 resolved，`unresolved_refs` 恒为 0（评审 R2 的复现证据）。
- 否掉的替代：import 前缀匹配 —— 构造上恒真，等于没判。

### D9 调用点单独成事实（`Call`），不进 `Refer`

- 选择：`Facts.calls` 记录「某文件调用过某名字」，与 `Refer`（模块间导入边）分开；`unused_abstraction` 与 `feature_envy` 改用 `calls`。
- 理由：没有类型系统时 `a.foo()` 无法归到具体模块，硬塞进 `Refer` 会制造假边。分开后各自诚实：`Refer` 回答「谁依赖谁」，`Call` 回答「这个名字被用过吗」。
- 否掉的替代：调用也塞进 `Refer` 并给 `to_module` 填猜测值 —— 污染依赖图与架构缺陷。

### D10 模块事实由函数事实派生

- 选择：`Facts.modules` 由「函数所在文件」聚合（模块 id = 文件级模块 id，`parent` = 上级目录，`loc` = 该文件函数行数之和）。
- 理由：没有名称解析就拿不到语言原生 package/`mod` 边界；先用目录层级，保证 `modules` 不为空且可解释。
- 否掉的替代：让每种语言的 extractor 各自落 modules —— 收益与成本不匹配，列为后续 US。

### D11 单一灵敏度旋钮 + 三段插值

- 选择：`--sensitivity`（0..1，默认 0.5）是唯一调参入口；每规则在 `settings.rs` 的 `SPECS` 里声明 `loose`/`mid`/`tight` 三段（`Seg`），`[0,0.5]` 走 `loose→mid`、`[0.5,1]` 走 `mid→tight`。`mid` 必须等于首版常量，因此 0.5 与首版判定口径一致。
- 理由：用户要的是「一个能解释的旋钮」，不是十来个别名参数；三段插值能让 0.5 精确复现旧行为，同时保证两端单调。
- 否掉的替代：三档预设（无法连续调节）、逐规则 CLI 参数（用户明确否决）、只扫分位数（小仓库调不动）。

### D12 重复按簇合并，`loc` 指簇内首处

- 选择：通过的函数对进并查集（`BTreeMap` 下标映射 + 路径压缩），每簇一条 finding；`loc` 取簇内 `(file, start)` 最小者，detail 列其余位置（最多 8 个），档位取簇内最高，成员 >8 时 confidence 降为 low。
- 理由：成对罗列时 208 条配对淹没了其余 171 条结果；按簇报能把「一段逻辑散落 5 处」变成一条可行动的结论。
- 否掉的替代：保留成对（噪声）、每簇只留一对（丢证据）、要求簇内两两相似（贪心 clique 是 NP 难，成本不匹配）。

### D13 `Func` 携带 impl/pub 两个可见性事实

- 选择：`Func` 增加 `in_trait_impl`/`is_public`（`#[serde(default)]`），只有 Rust extractor 填值，其余七语言恒 false。
- 理由：`unused_abstraction` 要靠它豁免 trait 实现与公开 API；靠命名猜（`new`/`fmt`/首字母大写）误伤率不可控。
- 否掉的替代：Facts 侧表（要多一次 join，且 dump-facts 形状更绕）、命名启发式（不可验证）。已知局限：非 Rust 语言无此信息。

### D14 测试模块与字段访问作为事实，不引入类型推断

- 选择：`Func` 增加 `in_test_module`（Rust 用 `#[cfg(test)]` 精确标记，其余语言按路径与命名惯例）与 `self_field_access`/`other_field_access`（只统计**参数**上的字段访问，接收者按 `self`/`this` 前缀区分归属）。
- 理由：`unused_abstraction` 的 134 条里 123 条是测试函数；`feature_envy` 需要「访问了谁的字段」，而类型推断不可得。局限：别名（`let s = self`）与局部变量会被漏计/误计，已写进 README。
- 否掉的替代：按文件名过滤测试（本仓测试全内联，无效）、规则里读源文件（破坏纯函数分层）、类型推断（成本不可控）。

### D15 宏内 identifier 计为「被提到」

- 选择：Rust 的 `macro_invocation` 的 `token_tree` 里所有 `identifier` 都进 `facts.calls`。
- 理由：`format!`/`assert_eq!`/`vec!` 的实参在语法树里不是调用节点，不处理就会把只在这些宏里用到的函数判成死代码（标注集 5/19 条误报源）。
- 否掉的替代：只认 `ident!`/`ident(` 形态（漏嵌套调用）、不处理（继续误报）。代价：真死代码若只出现在宏实参里会漏报，已写进 README。

### D7 重复检测用 Overlap 粗筛 + 分档

- 选择：token 归一化（标识符→`ID`、字面量→`LIT`、丢注释）→ 长度分桶 → Overlap/containment 粗筛 → 候选精排 → `identical`/`renamed`/`modified` 分档。
- 理由：小函数被整体抄进大函数时余弦被长度惩罚会漏，Overlap 的不对称性正好对齐「被包含」的重复；改名克隆在归一化后余弦恰好为 1.0（本机实测）。
- 否掉的替代：纯余弦 —— 短函数上 0.81 的误报已实测复现；纯编辑距离 —— O(n²) 且对改名敏感。

## Risks / Trade-offs

- **八语言符号表是最大成本块**：每语言 300–800 行，C/C++ 的 `#include` 语义最脏（头文件找不到就整片未解析）。缓解：把「未解析率」当一级指标输出，超过 30% 的仓库降级为模块级近似并在摘要里说明，而不是静默给低质量结果。
- **ABI 顶格风险**：grammar 一旦升到 ABI 16 而运行时没跟上，`set_language` 直接失败。缓解：Cargo.lock 锁死 + 启动自检并打印 ABI 号。
- **规则精确率不可对外承诺**：只在 testdata 与自建标注集上报 precision@K，不写「准确率 95%」这类无标定的数字。
- **golden 维护成本**：任何规则调整都会让 golden 变红。缓解：`--update-golden` 必须人工复核 diff 后才提交。
- **桶内仍是 O(n²)**：首版不做 SimHash，用「单桶 pair 数上限 + 超限跳过并告警」兜住，明确记为技术债而不是假装已解决。
