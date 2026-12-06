---
name: df-improve-code
description: 只读扫描代码库找优化点——先定位工程与扫描范围，再交给扫描、分析、报告三个子 skill，产出 HTML 报告后结束；不改代码、不进 df_stage。
---

# df-improve-code

一条**只读**的扫描链路：定位工程 → 选范围 → 扫描 → 分析 → 出 HTML 报告，结束。它不改被测代码，也不参与 `df_stage`。

## 变量

| 变量 | 来源 | 说明 |
|---|---|---|
| `df_proj_dir` | `df-env` | 重要!!，禁止丢弃 |
| `df_report_path` | 派生 | `{df_proj_dir}/tmp/report-code-improve.html` |

## 步骤

### 0. 读配置（.df.json）

读当前目录的 `.df.json`，只看 `df-simple` 这一项：

- `true`：本次分析加载 `df-simple`，把开关传给 `df-improve-analyze`，由它逐候选拷问
- `false`：不加载，后续也不提这个 skill
- 文件缺失、键缺失或值不是布尔：问用户一次（加载 / 不加载）；回答后把补全的 JSON 片段给他保存，不自动写盘

### 1. 定位工程

调 `df-env` 取 `df_proj_dir`。变量已定时只校验目录存在，不重新提问。

### 2. 选扫描范围

出一张提问卡，三选一：

- **模块**：用户给了模块路径或名字，以它为中心
- **git 改动**：工作区未提交改动 + 最近若干提交涉及的文件
- **全量**：整个工程

用户已经在话里点名了模块，就直接用，不再问这一题。

### 3. 扫描

调用 `df-improve-scan`，把范围与 `df_proj_dir` 传过去。它回候选清单。

### 4. 分析

调用 `df-improve-analyze`，把候选清单传过去。它回 findings，内部会调 `df-code-smell` 取坏味道。

### 5. 生成报告

调用 `df-improve-report`，把 findings 与 `df_report_path` 传过去。

### 6. 结束

给用户三件事：报告绝对路径、候选条数、Top recommendation。**到此为止**——不调用任何阶段 skill，不动 `codespec/`。

## 边界

- **只读**：不改被测代码、不建分支、不跑构建（读取与检索命令除外）。
- **不写 `codespec/`**：这条链路与 delta / task / validation 无关。
- **不进 `df_stage`**、**不推进任何阶段**。
- **报告路径固定**：`{df_proj_dir}/tmp/report-code-improve.html`，每次覆盖，不另建目录。
- **扫描范围不许悄悄扩大**：用户选了模块就只在模块与一跳关联里找；要扩先问。
- **提问只用 AskUserQuestion**。
- **宿主没有 AskUserQuestion 时**：退回编号列表提问，不跳过提问。
