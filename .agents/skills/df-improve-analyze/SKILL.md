---
name: df-improve-analyze
description: 对扫描清单做加深机会分析——用深模块词汇逐条给 finding（问题、证据、建议、删除测试、置信度、收益），并调用 df-code-smell 合并坏味道。
---

# df-improve-analyze

把候选清单变成 findings。词汇只用 `codebase-design` 那套：**module**、**interface**、**depth**、**seam**、**adapter**、**leverage**、**locality**。不写 component、service、API。

## 变量

| 变量 | 来源 | 说明 |
|---|---|---|
| `df_candidates` | `df-improve-scan` | 候选清单 |
| `df_smells` | `df-code-smell` | 坏味道清单，可为空 |

## 步骤

### 0. 按配置加载简化能力

`df-improve-code` 传来「是否加载 df-simple」：

- **要加载**：先加载 `df-simple`。第 3 步给每条候选写建议之前，先回答「删掉它哪条验收会失败」；答不上来就不建议新增构件
- **不加载**：跳过这一步，后续也不提这个 skill

### 1. 取坏味道与语言规范

调用 `df-code-smell`，把候选清单传过去，拿回带位置与置信度的坏味道；同时按文件扩展名取 `df-code-smell/references/<lang>.md`（c、cpp、java、python、go、rust、js、ts、html、css），逐条对照它的规范与安全条款。没收录的扩展名退到同族规范（如 `.kts` 退 JVM）并标「近似」，不假装精确。

### 2. 找加深机会

对着候选逐个问：

- 这个 module 的 interface 是不是和 implementation 一样复杂（**shallow**）？
- 理解一个概念要跨几个小模块来回跳（缺 **locality**）？
- seam 划在了不该划的地方，调用方被迫知道实现细节？
- 有没有只放了一个 adapter 的假 seam（**one adapter = hypothetical seam**）？

对每个怀疑对象做**删除测试**：删掉它，复杂度是集中了，还是只是搬到了调用方？「集中」才是候选。

### 3. 合并成 finding

每条 finding **九个字段**，缺一不可；后三项是给报告用的，必须能直接粘进卡片：

| 字段 | 要求 |
|---|---|
| 问题 | 一句话说清摩擦在哪 |
| 证据 | `文件:行`，必须能打开核对 |
| 建议 | 改成什么样，用 module / seam / depth 描述 |
| 删除测试 | 删掉是集中还是搬走，给结论 |
| 置信度 | 高 / 中 / 低，低置信度要写还缺什么证据 |
| 收益 | 对 leverage、locality 或可测性各有什么改善 |
| 原代码 | 问题所在的真实片段，≤20 行，带起止行号，缩进原样保留 |
| 改后代码 | 建议后的样子；能写成真代码就写，写不出就写伪代码并标 `# 伪代码` |
| 图示 | 不需要就写「无」；需要就写图类型（时序图 / 流程图）与要表达的链路，节点用真实模块名 |

原代码与改后代码要能左右对照：同一段逻辑、同一组命名，读者一眼看出改了哪。摘不出代码的候选（纯结构问题）在两项写「无代码片段」，用图示或文字表达。

同一条候选如果同时是坏味道与加深机会，合并成一条，在证据里写清两边的依据，**不重复计数**。

### 4. 排序

先按置信度分档，再在档内按收益排。**高收益的猜测不许压过小而有据的候选**。给每条一个推荐强度：`Strong` / `Worth exploring` / `Speculative`。

## 边界

- **只读**：不改代码。
- **不编证据**：行号对不上就标「未核实」，不许凑。
- **不引入新词汇**：component / service / API / boundary 一律不用。
- **不给没有删除测试结论的候选**。
- **提问只用 AskUserQuestion**。
- **宿主没有 AskUserQuestion 时**：退回编号列表提问，不跳过提问。
