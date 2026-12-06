---
name: df-improve-report
description: 把 df-improve-analyze 的 findings 渲染成单文件 HTML 报告——每个候选带 before/after、证据与推荐强度，末尾给 Top recommendation；零外网依赖。
---

# df-improve-report

把 findings 变成一份能直接看的 HTML。**单文件、零外网**：样式内联，图用 SVG 或 CSS，不引 CDN。

## 变量

| 变量 | 来源 | 说明 |
|---|---|---|
| `df_findings` | `df-improve-analyze` | 候选清单 |
| `df_report_path` | 派生 | `{df_proj_dir}/tmp/report-code-improve.html` |

## 步骤

### 1. 读模板

用 `templates/report.html` 作骨架，替换其中的 `{{...}}` 占位符。

### 2. 填五段

| 区块 | 内容 |
|---|---|
| 头部 | 扫描范围、文件数、候选数、生成时间、工程路径 |
| 摘要 | 强度分布（Strong / Worth exploring / Speculative 各几条）+ Top 3，一屏看完 |
| 目录 | 按强度分组的锚点列表，点一下跳到对应卡片 |
| 候选区 | 一条候选一张卡：编号、标题、强度徽章、问题、证据、建议、删除测试、置信度、收益、**代码对比**、**流程图** |
| 尾部 | Top recommendation：先做哪条、为什么 |

### 3. 代码对比

每张卡并排两栏，左「现在」右「建议」，用 `<pre><code>` 原样保留缩进：

- 各不超过 20 行，超了只截问题所在与改法，并在末尾加 `/* … */` 省略标记
- 左上角标注起止行号（如 `src/foo.ts:42-61`），让读者能回源文件核对
- 代码里的 `<`、`>`、`&` 必须转义，否则标签会被吞掉
- 没有任何代码片段时，这一栏写「无代码片段」，不要留空

### 4. 流程图

finding 的「图示」字段不是「无」时才画：

- 调用链用 `sequenceDiagram`，状态流转用 `flowchart LR`，数据流用 `flowchart TD`
- 节点名用真实模块 / 函数名，不许写「模块 A」这种占位
- 图放进 `<div class="mermaid">`，由页面底部的 Mermaid 脚本渲染
- 渲染依赖 CDN；断网时图区为空，但代码与结论必须照常可读

### 5. 推荐强度

三档徽章，颜色固定：`Strong` 深绿、`Worth exploring` 琥珀、`Speculative` 灰。徽章文字不许改。

### 6. 落盘并回报

写到 `{df_proj_dir}/tmp/report-code-improve.html`（目录不存在就建），回读确认文件存在且非空，再把绝对路径给用户。

## 边界

- **单文件**：除渲染图用的 Mermaid（CDN）外不引任何外部资源，样式与脚本全部内联；断网时只有图区为空。
- **代码必须转义并保留缩进**：报告里的代码要能直接复制回编辑器。
- **不编数据**：报告里的每条都来自 findings；findings 说「未核实」的，报告里照写。
- **路径固定**，每次覆盖。
- **不打开浏览器**（宿主不一定有 GUI），只给绝对路径。
- **提问只用 AskUserQuestion**。
- **宿主没有 AskUserQuestion 时**：退回编号列表提问，不跳过提问。
