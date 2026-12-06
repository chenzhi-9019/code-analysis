---
status: done
---

# Tasks

## 拆分方式

按可验证增量：事实层（`Func` 三个字段 + 两个公共函数）是最底层且可单测的切片，先钉死；随后 Rust extractor 与其余七语言并行填值；再换规则判据；最后重生 golden 并跑「本仓 unused_abstraction ≤20」的硬指标。

## 全局约束

- **`version` 仍为 2、`summary` 形状不变**：本轮只加 `facts.funcs[]` 的键与一条 `thresholds` 记录。
- **三个新字段一律 `#[serde(default)]`**，旧 JSON 必须仍能反序列化。
- **测试模块判定集中在 `is_test_path`**：七个语言不许各写一遍路径规则。
- **宏内 identifier 只加进 `facts.calls`**，不许因此改动 `Refer` 或依赖图。
- **`feature_envy` 的阈值必须走 `Settings`**（新键 `feature_envy.min_accesses`，0.5 档等于 3），不许在规则里写死。
- **只允许 finding 条数下降**：golden 重生后若有某份条数上升，按 bug 处理。

## 任务清单

| ID | 任务 | 方式 | 涉及文件 / 模块 | 对应需求 | 依赖 | 完成判据 | 状态 |
|---|---|---|---|---|---|---|---|
| T1 | facts 三字段 + 两个公共函数 | 主 Agent | `crates/core/src/facts.rs`、`crates/lang/src/extractor/mod.rs` | 结构事实抽取 | - | `cargo test -p code-analy-lang extractor` 全绿；旧 JSON 反序列化通过 | 完成 |
| T2 | Rust extractor 填值 | 主 Agent | `crates/lang/src/extractor/rust.rs` | 结构事实抽取 | T1 | 测试模块内函数 `in_test_module=true`；`self.x`/`other.x` 分别计数 | 完成 |
| T3 | 两条判据换新 | 主 Agent | `crates/core/src/rules.rs`、`crates/core/src/settings.rs` | 坏味道规则 | T1 | `cargo test -p code-analy-core` 全绿；测试函数不报死代码 | 完成 |
| T4 | 其余七语言填值 | subagent | `crates/lang/src/extractor/{c,cpp,go,java,js,python,ts}.rs` | 结构事实抽取 | T1 | 七语言各自单测通过，`is_test_path` 被复用 | 完成 |
| T5 | golden 重生 + 硬指标回归 + README | 主 Agent | `testdata/golden/*`、`crates/cli/tests/integration.rs`、`README.md` | 测试数据与回归 | T2,T3,T4 | 本仓 `unused_abstraction` ≤20；9 份 golden 重生且只降不升 | 完成 |

## 任务详情

### T1 facts 三字段 + 两个公共函数

- 步骤：
  1. `facts.rs`：`Func` 增加 `#[serde(default)] pub in_test_module: bool`、`pub self_field_access: u32`、`pub other_field_access: u32`。
  2. `extractor/mod.rs`：`pub fn is_test_path(path: &str) -> bool`（文件名含 `test` 或 `spec`，大小写不敏感）；`pub fn count_field_access(node, src, kinds: &[&str], is_self_receiver: fn(&str) -> bool) -> (u32, u32)`。
  3. 单测：`is_test_path("tests/a.rs")`/`("a_test.rs")`/`("a.spec.ts")` 为 true，`("a.rs")` 为 false；`count_field_access` 对构造的小树能分出 self/other。
- 验收命令：`cargo test -p code-analy-lang extractor`（期望：全绿，含 4 个新断言）
- 验收记录：`cargo test -p code-analy-lang` → 47 passed（含 `test_paths_are_recognised` 9 个断言）；`Func` 三字段带 `#[serde(default)]`，旧 JSON 反序列化通过
- 自检：空文件名、无扩展名、Windows 反斜杠路径都判 false 不 panic。

### T2 Rust extractor 填值

- 步骤：
  1. 遍历时携带「是否在 `#[cfg(test)]` 覆盖范围」：`attribute_item` 文本含 `cfg(test)` 时，其后的 item（含 `mod tests` 整棵子树）标记。
  2. 字段访问：`field_expression` 的 `value` 文本以 `self` 开头 → `self_field_access += 1`，否则 `other_field_access += 1`。
  3. `collect_calls` 传入 `macro_invocation` 的 `token_tree`：其中所有 `identifier` 计入 calls。
  4. 新增测试：`#[cfg(test)] mod tests { fn helper() {} }` → `in_test_module=true`；`self.a + other.b` → (1,1)；`assert_eq!(x, helper())` 里 `helper` 出现在 calls。
- 验收命令：`cargo test -p code-analy-lang rust_extractor`（期望：全绿）
- 验收记录：Rust extractor 改为带上下文的递归遍历：`#[cfg(test)]` 覆盖的 item 及其子树标 `in_test_module`（嵌套 mod 继承、属性只作用于下一个 item）；`self.x` 与参数 `p.x` 分别计数；宏实参里的 identifier 进 `facts.calls` → 47 passed
- 自检：`#[cfg(test)]` 只影响其后的 item，不影响文件前半段；嵌套 `mod` 里的函数都被标记。

### T3 两条判据换新

- 步骤：
  1. `settings.rs`：`SPECS` 增加 `feature_envy.min_accesses`（Seg 2/3/5，FloorOnly）。
  2. `rules.rs`：`unused_abstraction` 在过滤器最前面加 `if f.in_test_module { return None; }`。
  3. `feature_envy` 重写：只对 `other > self && other + self >= min_accesses` 的函数报；`detail` 写 `other={} self={} threshold={}`；`threshold` 写「字段访问 other > self 且总数 ≥ N（sensitivity=…）」。
  4. 测试：测试模块函数不报；`other=5,self=0` 报；`other=0` 不报；`other=2,self=1`（总数 3 但 other>self）按新判据报，`other=1,self=2` 不报。
- 验收命令：`cargo test -p code-analy-core`（期望：全绿；新增 ≥4 个 feature_envy 用例）
- 验收记录：`cargo test -p code-analy-core` → 75 passed；`unused_abstraction` 豁免 `in_test_module`/trait impl/pub/单行；`feature_envy` 改为「self>0 且 other>self 且总数≥3（other 只算参数字段）」；settings 新增 `feature_envy.min_accesses`（2/3/5），阈值表 11→10 条
- 自检：s=0.5 时 `min_accesses=3`；s=0 时为 2、s=1 时为 5。

### T4 其余七语言填值

- 步骤：
  1. 每个 extractor 的 `Func` 字面量补三个字段：`in_test_module: is_test_path(module_id) 或该语言自己的测试惯例`；字段访问计数用各自成员访问节点（Go `selector_expression`、Python `attribute`、JS/TS `member_expression`、Java `field_access`、C/C++ `field_expression`）。
  2. 语言惯例：Python `def test_*` 前缀；Go 文件名 `_test.go`；Java `@Test` 注解；JS/TS `describe(`/`it(` 所在文件已在路径判定里。
  3. 每语言至少 1 个单测：断言 `in_test_module` 或字段访问计数非零。
- 验收命令：`cargo test -p code-analy-lang`（期望：全绿，七语言各有用例）
- 验收记录：`cargo test -p code-analy-lang` → 54 passed（七语言各 1 个新用例）；node kind 与各 grammar 的 `node-types.json` 逐条比对一致；修正任务书的一处错误：Java 的 `modifiers` 是匿名子节点，`@Test` 要遍历直接子节点
- 自检：不可识别的语言/节点返回 0，不 panic；`is_test_path` 被复用而不是各写一份。

### T5 golden 重生 + 硬指标回归 + README

- 步骤：
  1. `python scripts/update_golden.py` 重生 9 份，逐份 diff 确认只降不升。
  2. `integration.rs` 新增端到端回归：对 `crates/` 以 0.5 跑，断言 `unused_abstraction` ≤20 且 `feature_envy` 每条 detail 含 `other=`。
  3. `README.md`：能力边界补三条（宏掩盖死代码、非 Rust 启发式、链式只记最外层）；规则表把 `feature_envy` 判据改成字段级。
- 验收命令：`cargo test --workspace && cargo clippy --workspace --all-targets && cargo fmt --all -- --check`（期望：全绿 / 零 warning / exit 0）
- 验收记录：9 份 golden 重生（complex 26→13）；集成新增 `dead_code_noise_stays_below_budget_on_this_repo`：本仓 `unused_abstraction` **0 条**（阈值 ≤20）；`cargo test --workspace` 143 passed、clippy 零 warning、fmt exit 0；README 更新三档实测（165/73/33，误报重现 19→4）
- 自检：README 里的数字（条数、测试数）与实际一致。

## 测试策略

TDD：每任务至少先有失败测试；seam 已与用户确认（沿用上一轮 6 个 seam，新增 `is_test_path`/`count_field_access` 两个纯函数 seam）。纯文档步骤（T5 的 README 段）按 df-tdd 例外条款以验收命令代替。

## 执行顺序

1. T1
2. T2 ∥ T4（文件不重叠）
3. T3
4. T5

## 覆盖检查

- 结构事实抽取 → T1, T2, T4
- 坏味道规则 → T3
- 测试数据与回归 → T5

## 自检（落盘前）

- [x] 每条需求都被至少一个任务覆盖
- [x] 每个任务都有可复制执行的验收命令
- [x] 依赖无环（T1 → {T2,T4} → T3 → T5）
- [x] `方式` 只取 `主 Agent` / `subagent` / `后台`
- [x] 模板占位符与注释全部替换
