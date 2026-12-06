---
status: done
---

# 噪声源治理 Proposal

## 背景

上一轮把「判多严」做成了可调旋钮，但实测结论是：**噪声不在阈值上，在判据上**。本仓自扫（`--sensitivity 0.5`）228 条 finding 里：

- `unused_abstraction` 134 条，其中 **123 条落在 `#[cfg(test)]` 之后**（测试函数本来就不会被生产代码调用），另有 14 条在别处被提到却抽不到调用点——因为 `format!`/`assert_eq!`/`vec!` 的实参在 `token_tree` 里，extractor 不进去看。
- `feature_envy` 26 条，**全部是 100% 跨模块 import 占比**，没有任何区分度：这条规则实际在报「import 多」，不是「依恋别人」。
- `duplicate` 已从 208 条降到 42 条（上轮簇合并生效），不再是主要噪声源。

调旋钮能把 228 压到 172，但会同时丢掉 6/15 条真问题（上轮标注集实测），所以这一轮改判据、不改阈值。

## 目标

- `unused_abstraction` 从 134 条降到 **≤20 条**，且标注集里 5 条宏误报全部消失。
- `feature_envy` 改成「访问他人字段次数 > 访问自身字段次数」的真判据，本仓命中的条数应显著少于 26 且每条带字段名。
- 测试代码不再产生 `unused_abstraction`（八种语言都按各自惯例识别测试模块）。
- 除这两条规则外，其它规则的输出不变（同输入下逐条一致）。

## 范围

**做：**

- `Func` 增加 `in_test_module`、`self_field_access`、`other_field_access` 三个字段
- 八个 extractor 各自填 `in_test_module`（Rust：`#[cfg(test)]` 覆盖的 item；Python：`def test_*` 或文件名 `test_*.py`；Go：`*_test.go`；Java：`@Test`/`*Test.java`；JS/TS：`*.test.*`/`*.spec.*` 或 `describe/it` 调用块；C/C++：文件名含 `test`）
- Rust extractor 在 `token_tree` 里把所有 `identifier` 计入 `facts.calls`
- 八个 extractor 填字段访问计数（用各自语法的成员访问节点；无该节点形态的语言填 0 并在 README 记局限）
- `unused_abstraction` 豁免 `in_test_module`；`feature_envy` 改用两个计数字段

**不做：**

- 改灵敏度旋钮与阈值（上轮刚定稿）
- 改重复检测、报告 schema（`version` 仍为 2；新增字段走 `facts`/`Func`，属于向后兼容的扩展）
- 做类型推断来判断「他人」到底是谁（按接收者文本是否以 `self`/`this` 开头区分）
- 修 `comment_density`（需要注释行数字段，独立 US）

## 需求草案

1. 测试模块事实：每个函数带 `in_test_module`，八语言按各自惯例识别；规则据此豁免死代码判定。
2. 宏内调用点：Rust 的 `macro_invocation` 的 `token_tree` 里所有标识符计入「名字被提到」，与普通调用点合并去重。
3. 字段访问事实：每个函数带「访问自身字段次数」与「访问他人字段次数」，八语言按成员访问节点统计。
4. 死代码判据：不再把测试模块里的函数、以及名字在宏里出现过的函数报成 `unused_abstraction`。
5. 特性依恋判据：从「跨模块 import 占比」改为「他人字段访问 > 自身字段访问」，且至少 3 次访问才判定；`evidence` 带双方计数。
6. 回归：标注集 5 条宏误报应消失；其余 14 条真问题仍应命中；新增「测试函数不报」的规则级用例。

## 关键取舍

| 取舍 | 选择 | 否掉 | 理由 |
|---|---|---|---|
| 测试模块识别 | 八语言各自启发式，Rust 用 `#[cfg(test)]` 精确标记 | 只做 Rust / 只按文件名 | 用户要求七语言一起做；文件名规则对内联测试无效（本仓 123 条全在内联） |
| 宏内调用点 | `token_tree` 里所有 identifier 都算「被提到」 | 只认 `ident!`/`ident(` 形态 / 不处理 | 宁可漏报死代码，也不要继续把宏里的函数误判成没人用 |
| 特性依恋判据 | `other_field_access > self_field_access` 且 ≥3 次 | 删除规则 / 保留近似降置信 | 用户要这个维度；现状零区分度，删了可惜、留着是噪声 |
| 字段归属 | 按接收者文本是否以 `self`/`this`/`&self` 开头判断 | 类型推断 | 无类型系统时这是唯一低成本信号；局限写进 README |
| 事实存放 | `Func` 上三个标量字段 | 独立事实表 | 与既有 `in_trait_impl` 同模式，规则无需 join；`--dump-facts` 变大但兼容 |

## 与基线的冲突

- 基线「坏味道规则」要求对不可靠判据标注近似；本轮把 `feature_envy` 从近似升级为**可观测判据**，是增强，不冲突，收尾时替换该条描述。
- 基线「结构事实抽取」列举了函数字段；新增三个字段属扩展，不破坏既有契约，收尾时补一行。
- 报告 schema 不变（`version` 仍为 2），`facts` 内部字段增加，`--dump-facts` 的消费者需容忍新键——已在 README 能力边界记一条。

## 假设

- 假设 1：`in_test_module` 的八语言启发式覆盖率不等，Go/Java/JS 的文件名规则在本仓无样本，只能靠夹具验证。
- 假设 2：字段访问计数只统计成员访问节点，链式调用（`a.b().c()`）只记最外层一次。
- 假设 3：宏内 identifier 计入 calls 后，某些真死代码会被掩盖——这是有意的取舍，记进 README 的「能力边界」。
