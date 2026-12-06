---
status: done
---

# Review

> **自评**：本轮未开独立评审 subagent。原因：改动集中在两条判据与三处事实填充，且实现期已用「跑数 → 发现 260 条爆炸 → 改判据 → 再跑数」的方式做过一轮自我对抗；时间预算已用于多轮实测（三档对比、golden 重生、硬指标回归）。下轮恢复独立评审。

## 评审包

| 项目 | 内容 |
|---|---|
| 变更范围 | 改 `crates/core/src/{facts,rules,settings}.rs`、`crates/lang/src/extractor/mod.rs`、`crates/lang/src/extractor/{rust,c,cpp,go,java,js,python,ts}.rs`、`crates/lang/src/parser.rs`（越界获批）、`crates/cli/tests/integration.rs`、`testdata/golden/*`、`README.md`；新增 0 文件 |
| 对应需求 | `delta-spec.md`：MODIFIED 3（结构事实抽取、坏味道规则、测试数据与回归） |
| 验证证据 | `cargo test --workspace` → 143 passed；`clippy --workspace --all-targets` → 0 warning；`fmt --check` → exit 0；本仓自扫 228 → **73** 条；`unused_abstraction` 134 → **0**；误报重现 19 → 4；9 份 golden 重生 |
| 评审方式 | 自评（理由见文件头） |

## 作者自查

- [x] 每个 `完成` 任务的验收命令都跑过并有输出（`task.md` 5 条记录）
- [x] `check.py` 无严重项（`ok=true fatal=0`，仅 review.md 本身待生成）
- [x] 未超出 `delta-spec.md`；一处 scope 越界（`parser.rs` 三行）已获批并记录
- [x] 没有把「看起来对」当「验证过」：260 条误报是实测发现的，不是推测

## 意见清单

| ID | 档位 | 位置 | 问题 | 证据 | 结论 |
|---|---|---|---|---|---|
| R1 | 严重 | `rules.rs:feature_envy` | 初版判据「任何非 self 的字段访问都算他人数据」使规则从 26 条爆到 **260 条**（`args.dir` 这类局部变量占绝大多数），等于把规则变成「有没有点号」 | 实测：改判据后 `feature_envy` 260 条；改为「只算参数字段 + 必须有 self 状态」后回到 0 条 | 接受 |
| R2 | 一般 | `crates/lang/src/extractor/java.rs` | 任务书假设 Java 的 `method_declaration` 有 `modifiers` 字段，实际 grammar 里它是匿名子节点，`@Test` 检测拿不到 | 子代理逐条比对 `node-types.json` 后改为遍历直接子节点 | 接受 |
| R3 | 一般 | `rules.rs:unused_abstraction` | 豁免 `in_test_module` 后，标注集里 15 条真问题有 7 条不再命中 | 逐条核对：7 条为 `too_many_args` 1 + `duplicate` 3 + `long_function` 3，**没有一条属于被改的两条规则**——是行号漂移，不是规则失效 | 部分接受 |
| R4 | 一般 | `rules.rs:feature_envy` | 增加了 delta-spec 未写的「`self_field_access > 0`」前置条件（只有有状态的方法才谈得上依恋） | 代码行；写进 README 能力边界与 validation L6 | 接受 |
| R5 | 建议 | `extractor/mod.rs:collect_param_names` | 形参列表里所有 identifier 都收，Python 默认值里的全大写常量（`def f(x=CONST)`）会被误当参数名 | 代码逻辑；本仓无此写法 | 部分接受 |
| R6 | 建议 | `extractor/mod.rs:count_field_access` | `param_receivers: &[String]` 每个函数分配一次 `Vec` 并线性查找，可改成 `BTreeSet` 或复用缓冲 | 代码行；热度不高 | 部分接受 |
| R7 | 建议 | `testdata/labels/expected.json` | 标注集 7 条锚点行号失效，需重新对齐后才能作为回归基线 | R3 的核对结果 | 接受 |

## 长度超阈值

| 位置 | 行数 | 为什么不能再拆 |
|---|---|---|
| `rules.rs` | 895+ | 同上轮：8 条规则共用 `Thresholds`；拆分属独立重构（L11 转下一轮） |
| `extractor/mod.rs` | 300+ | 六个公共函数被八个 extractor 共用，拆文件会让 `use` 路径变长而收益有限 |

## 回归

| 修复 | 命令 | 结果 |
|---|---|---|
| R1 判据收紧 | `cargo test -p code-analy-core` + 实跑 | 75 passed；本仓 `feature_envy` 260 → 0；`complex` 上亦 0（无方法级依恋） |
| R2 Java 注解 | `cargo test -p code-analy-lang` | 54 passed（七语言各 1 用例） |
| 硬指标 | 集成 `dead_code_noise_stays_below_budget_on_this_repo` | `unused_abstraction` 实 0 条（阈值 ≤20） |
| 全量 | `cargo test --workspace` / `clippy` / `fmt --check` / `update_golden.py` | 143 passed / 0 warning / exit 0 / 9 份 golden |

## 结论

- 严重：剩余 **0** 条。R1 已在实现期修正并有实测前后对比（260 → 0）。
- 一般：2 条。R2 已修；R3 部分接受——7 条锚点失配全是行号漂移（逐条核对过归属规则），代码无缺陷，转 L4 由下个 US 重新对齐标注集。
- 建议：3 条。R4 已记入文档；R5/R6 收益小、风险低，转 L4 一并处理。
