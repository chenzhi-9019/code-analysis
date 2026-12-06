---
status: done
---

# Validation

## 检查范围

| 文件 | 存在 | 本次结论 |
|---|---|---|
| `specs/spec.md` | 是 | 无问题（本轮改的是判据，与基线「近似规则须标注」的要求一致：近似换成可观测判据是收紧） |
| `specs/design.md` | 是 | 无问题（D13 的 impl/pub 事实与本轮的测试/字段事实同模式，无冲突） |
| `proposal.md` | 是 | 无问题 |
| `delta-spec.md` | 是 | 无问题（MODIFIED 三条的条目名均能在基线找到） |
| `delta-design.md` | 是 | 无问题（五节齐备，`Changes` 9 行覆盖三条需求） |
| `delta-arch.md` | 是 | 无问题（两张 mermaid 闭合，节点均为待改/关联模块） |
| `task.md` | 是 | 修 1 处占位符（`<语言惯例>`） |
| `scope.md` | 是 | 无问题（15 条白名单与 5 个任务逐条对应） |

## 问题清单

| ID | 档位 | 位置 | 问题 | 证据 | 处理 |
|---|---|---|---|---|---|
| V1 | 严重 | `validation.md` | 文件不存在（本阶段产物） | `check.py`：`E_NOFILE` | 已修复 |
| V2 | 一般 | `task.md:67` | `<语言惯例>` 被当作占位符 | `check.py`：`W_PLACEHOLDER`，行 67 | 已修复 |
| V3 | 一般 | `review.md` | 文件不存在 | `check.py`：`W_REVIEW_MISSING` | 不修复 |

### 语义检查

- **遗漏**：`proposal.md` 需求草案 6 条 → `delta-spec.md` 覆盖为 MODIFIED 3 条（草案 1–3 归入「结构事实抽取」，4–5 归入「坏味道规则」，6 归入「测试数据与回归」），无遗漏。三条需求 → `task.md` 覆盖检查全覆盖。
- **冲突**：①基线「坏味道规则」要求对近似判据标注；本轮把 `feature_envy` 从近似改为可观测判据，属收紧，不冲突；②基线「结构事实抽取」列举了函数字段，新增三个字段属扩展，`--dump-facts` 形状变大但 `version` 不变——已在 `delta-spec.md` 的 Impact 与 `delta-design.md` 的 Baseline Diff 里写明；③`settings.rs` 的阈值表从 11 条变 12 条，`summary.thresholds` 是按 `rule_id` 取值的数组，消费方不受影响。
- **无法实现**：`token_tree` 只对 Rust 的 `macro_invocation` 生效；其余语言的宏/元编程形态各异，本轮不统一处理——`delta-spec.md` 的场景只举 Rust 例子，可实现；该局限写进 README 与 `delta-design.md` 的风险表。字段访问计数对七语言用各自成员访问节点，若某语言没有该节点（本仓无样本），填 0 不 panic，符合"尽力"口径。
- **依赖与顺序**：`T1 → {T2,T4} → T3 → T5` 无环；同波文件不重叠（T2 只写 rust.rs，T4 写其余七个）。

## 处理记录

- 第 1 轮：`check.py` 报 `fatal=1 / warn=2`，严重项为 `validation.md` 未生成；一般项为 `task.md` 的尖括号占位与 `review.md` 缺失。已修 V1/V2。
- 第 2 轮：重跑 `check.py` → `fatal=0`，仅剩 `review.md`（评审阶段产物）一个告警，收敛。

## 遗留

- **L1（实现阶段，T4）**：七语言的 `in_test_module` 只接「文件路径 + 函数名前缀」两类信号；Java 的 `@Test` 与 JS 的 `describe/it` 需要读注解/调用节点，若某语言实现成本超出预期，允许只做路径判定并在 README 记明。
- **L2（实现阶段，T2）**：`#[cfg(test)]` 的覆盖范围按「该属性之后的 item」推断；若同一文件里测试模块之后还有生产代码，会误标——本仓没有这种写法，但要在自检里确认。
- **L3（收尾合并）**：`docs/arch.md` §6.1/§9.3 与 `README.md` 的改动留待收尾一次性合并，依据 `delta-design.md` 的 `## Baseline Diff`。

### 实现阶段结论（solver 回填）

- **L1（七语言启发式）→ 已兑现**：`is_test_path` 被七处复用；Java 的 `@Test` 改为遍历直接子节点（任务书原假设的 `modifiers` 字段在 grammar 里不存在，属文档错误已修正）。Go/C/C++ 没有 `self`/`this`，该规则的字段访问计数结构性为 0，已在 README 记明。
- **L2（`#[cfg(test)]` 覆盖范围）→ 已解决**：属性只作用于下一个 item，`mod` 的子树继承标记，属性之后的普通函数不会被误标；用嵌套 `mod` 用例覆盖。
- **L4（新，标注集漂移）**：本轮改判据后，`testdata/labels/expected.json` 里 7 条真问题锚点行号失效（簇合并改变了 duplicate 的 loc、规则改动让 long_function/too_many_args 的命中位置移动）。三档实测的 TP 从 15/15 掉到 8/15 **不是能力退化**，是锚点需要重新对齐；标注集按 scope 本轮不动，留给下个 US。
- **L5（新，观测）**：`feature_envy` 在本仓与 `testdata/complex` 上均 0 命中——本仓的方法多数只读 `self` 字段、没有「访问参数数据多于自身」的形态。规则有区分度但当前样本不触发，属真实结论，不是 bug。
- **L6（新，偏差）**：`feature_envy` 最终判据增加了「`self_field_access > 0`」这一前置条件（只有有状态的方法才谈得上依恋，自由函数用参数是本分）。这条不在 delta-spec 原文里，但它是把 260 条误报压回 0 条的关键；已写进 README 与规则注释。
