---
status: done
---

# 多语言代码分析 CLI（首版基线）Proposal

## 背景

仓库当前只有 `tmp/analy.md` 与 `tmp/research/` 两份调研产物，没有任何实现代码。调研给出了方法选型（规则/度量/图/历史四路、余弦只做召回、tree-sitter 做语法层、阈值按分位数标定），但没有任何可运行的东西可供验证。

本次把这些结论落成一个可跑的 Rust workspace 工具：扫一个目录，识别八种语言，交出院线内的坏味道与架构缺陷清单，并用 testdata 证明它真的能分析成功。

## 目标

- 按扩展名识别并分派 C/C++/Python/Java/Rust/Go/JS/TS 八种语言，未知扩展名跳过并计数。
- 八语言共用一套 facts（函数/类型/模块/引用）与轻量符号表，支撑跨文件引用归属。
- `--dir` + `--worker-num` 的 CLI，线程池并行，输出对并行度不敏感。
- 产出坏味道与架构缺陷两类 finding，带位置、证据与置信度。
- testdata 提供八语言样例与一个跨语言复杂工程，golden JSON 回归。

## 范围

**做：**

- Cargo workspace（cli / core / lang 三个 crate）与 CLI 骨架
- 八语言 grammar 接入、扩展名识别、跳过目录规则
- facts 抽取 + 轻量符号表（导入表、定义索引、局部作用域）
- 度量与规则：L1/L2 九条坏味道 + 复杂度/规模度量
- 重复检测：token 归一化 + 长度分桶 + Overlap 粗筛 + 分档
- 模块依赖图 + 四个架构缺陷（循环/不稳定/hub/神组件）
- JSON 输出（stdout）+ 人读摘要（stderr）
- testdata：八语言单文件样例 + `testdata/complex` 复杂工程 + golden

**不做：**

- Type-4 语义克隆、LLM 参与的判定、git 历史类味道（发散式变化/霰弹式修改）
- 类型推断、宏展开、跨语言符号解析
- 增量缓存、SARIF、LSP/IDE 集成、Markdown 报告渲染
- 八语言之外的语言识别（Kotlin/Swift/Scala 等）

## 需求草案

1. 目录扫描：按扩展名映射识别语言，跳过 `target`/`node_modules`/`vendor`/`build`/`dist`/`.git`，统计跳过与未知文件数。
2. 并行解析：`worker_num` 控制线程数，同一输入在 1 与 N 线程下输出一致（排序稳定）。
3. facts 抽取：每个函数记录文件/起止行/参数数/分支数/认知复杂度/token 数；类型记录方法数/字段数；模块记录父子关系与 LOC。
4. 符号表：每语言建立导入表与定义索引，把引用解析到"模块 + 名字"，未解析项计入统计。
5. 坏味道规则：参数过多、过长函数、过大类型、重复代码、注释密度、过度设计、特性依恋（近似）、数据泥团（近似）。
6. 架构缺陷：模块依赖图上的环（SCC）、不稳定依赖（`I=Ce/(Ca+Ce)`）、hub（FanIn+FanOut 分位数）、神组件（LOC 分位数）。
7. 重复检测：函数级 token 归一化后分桶比较，输出 `identical`/`renamed`/`modified` 三档候选对。
8. 输出：固定 JSON schema（version/summary/findings），摘要含各语言文件数、解析失败数、finding 计数与 Top 项。
9. testdata 与 golden：八语言样例各覆盖至少 3 个已知坏味道；`complex` 工程含跨语言模块与至少 2 个架构缺陷；golden 断言 finding 集合。

## 关键取舍

| 取舍 | 选择 | 否掉 | 理由 |
|---|---|---|---|
| 名称解析 | 自建轻量符号表（导入表+定义索引+局部作用域），不做类型推断 | LSP 编排 / ra_ap+libclang 混合 / 只做 import | 类型推断不可控；LSP 让 CLI 依赖 6 套外部工具链；只做 import 交不出特性依恋 |
| 并行模型 | rayon 线程池，`worker_num` = 线程数 | 进程池 / `--mode` 双模 | CPU-bound、无 IO 等待；跨进程序列化只会更慢 |
| 组件边界 | 语言原生模块系统 | 文件级 / build 清单包级 | 文件级太碎（环检测全是噪声）、包级对散装 C 代码不可用 |
| 输出 | JSON(stdout) + 摘要(stderr) | Markdown 报告 / SARIF | 首版要机读回归，不要渲染器 |
| 阈值 | 仓库内分位数 | 出厂固定阈值 | Arcan 与 EMSE 2016 都证明固定阈值不可移植 |

## 与基线的冲突

无。绿地项目，`codespec/specs/` 此前为空。

## 假设

- 假设 1：`.h` 一律归 C++，`.hpp`/`.hh`/`.hxx` 同理；`.tsx` 归 TS、`.jsx` 归 JS。
- 假设 2：`--worker-num` 默认 `min(逻辑核数, 32)`；传 0 视为非法参数并报错。
- 假设 3：golden 文件首次人工复核后固定，后续只允许显式 `--update-golden` 更新。
