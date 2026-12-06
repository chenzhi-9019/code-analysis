---
status: done
---

# Validation

## 检查范围

| 文件 | 存在 | 本次结论 |
|---|---|---|
| `specs/spec.md` | 是 | 无问题（10 条需求 / 14 场景，Purpose 达标） |
| `specs/design.md` | 是 | 无问题（四节齐备，两张 mermaid 闭合） |
| `proposal.md` | 是 | 无问题（7 节齐备，3 条假设已点名） |
| `delta-spec.md` | 是 | 无问题（`Skipped` 形态合法，四节整节省略） |
| `delta-design.md` | 是 | 无问题（五节齐备，Changes 14 行覆盖 10 条需求） |
| `delta-arch.md` | 是 | 修 4 处占位符（V5–V8） |
| `task.md` | 是 | 修 1 处结构错误 + 2 处占位符（V1–V4） |
| `scope.md` | 是 | 修 1 处占位符（V4） |
| `README.md` | 否 | 由 T13 产出，属实现阶段 |
| `review.md` | 否 | 评审阶段产物，尚未开始 |

## 问题清单

| ID | 档位 | 位置 | 问题 | 证据 | 处理 |
|---|---|---|---|---|---|
| V1 | 严重 | `task.md:197-208` | `## 覆盖检查` 用了 2 列表格，被结构校验判为任务表列数不符（9 条 E_TASK_COLUMNS） | `check.py`：`表格有 2 列，应为 8 列`，行 199–208；已改为「需求 → 任务 ID」列表 | 已修复 |
| V2 | 一般 | `task.md:87` | 残留尖括号占位（泛型写法触发占位符规则） | `check.py`：`W_PLACEHOLDER`，行 87；已改写为「`Finding` 列表」 | 已修复 |
| V3 | 一般 | `task.md:216` | 自检项原文含模板占位符字面量 | `check.py`：`W_PLACEHOLDER`，行 216；已改写为「模板占位符与注释全部替换（逐项核对过）」 | 已修复 |
| V4 | 一般 | `scope.md:32` | 越界固定措辞里的三个尖括号占位被当作占位符 | `check.py`：`W_PLACEHOLDER`，行 32；已改为 X/Y/Z 并保留原措辞结构 | 已修复 |
| V5 | 一般 | `delta-arch.md:51` | 接口表用泛型尖括号描述集合类型 | `check.py`：`W_PLACEHOLDER`，行 51；已改为「四个集合：Func / Type / Module / Refer」 | 已修复 |
| V6 | 一般 | `delta-arch.md:53` | `resolve` 返回类型写成泛型尖括号 | `check.py`：`W_PLACEHOLDER`，行 53；已改为「返回可空的 `Def`」 | 已修复 |
| V7 | 一般 | `delta-arch.md:55` | CLI 契约写成尖括号占位 | `check.py`：`W_PLACEHOLDER`，行 55；已改为 `PATH` / `N` / `none high medium` 三选一写法 | 已修复 |
| V8 | 一般 | `delta-arch.md:80` | 时序图返回标签写成泛型尖括号 | `check.py`：`W_PLACEHOLDER`，行 80；已改为「Finding 列表」 | 已修复 |
| V9 | 一般 | `validation.md` | 文件不存在（本阶段产物） | `check.py`：`E_NOFILE`；本文件即产物 | 已修复 |
| V10 | 一般 | `README.md` | 文件不存在 | `check.py`：`W_README_MISSING`；由 T13 在实现阶段产出 | 不修复 |
| V11 | 一般 | `review.md` | 文件不存在 | `check.py`：`W_REVIEW_MISSING`；评审阶段产物，`df_stage` 尚未到 review | 不修复 |

### 语义检查（脚本覆盖不到的部分）

按「遗漏 / 冲突 / 无法实现」三个维度逐条核过，结论如下：

- **遗漏**：`proposal.md` 需求草案 9 条 → 全部落在 `spec.md` 的 10 条需求内（草案 5 与 6 在 spec 里拆成「坏味道规则」「重复检测」「架构缺陷」三条，属细化不是遗漏）。基线 10 条需求 → `task.md` 覆盖检查 10 条全有任务。`delta-spec.md` 的 `Skipped` 结论与 `delta-design.md` 的 Scope 一致。
- **冲突**：`delta-design.md` 的依赖方向（`cli → lang → core`）与 `design.md` D1、`docs/arch.md` §4.1 一致，三处措辞相同。`scope.md` 白名单与 `task.md` 涉及文件无缺口，唯一多出的 `Cargo.lock` 已写明理由。术语一致（facts / 轻量符号表 / finding / 分位数阈值 四个词在各文件含义相同）。
- **无法实现**：`task.md` 引用的路径（`crates/{cli,core,lang}`、`testdata/*`、`scripts/update_golden.sh`）全部落在 `scope.md` 白名单内，无越界引用。依赖图无环（T1→T2→T3→T4→{T5,T6,T7,T8}→T9/T10→T12→T13，T11 独立）。T3 的判据「Rust 样例的函数事实数与预期一致」要求 `testdata/rust` 先存在，而它由 T10 产出——这是**执行顺序上的隐含依赖**，处理见遗留 L1。

## 处理记录

- 第 1 轮：`check.py` 报 21 项（严重 12 / 一般 9）。严重项全部来自两处：`validation.md` 未生成（本阶段产物）+ `## 覆盖检查` 表格列数不符；已修 V1–V9。一般项中 README/review 两项判为「不修复」（分属实现与评审阶段），其余 7 项占位符已改写。
- 第 2 轮：重跑 `check.py`，剩余项仅 README.md / review.md 两个「文件不存在」告警，无严重项，收敛。

## 遗留

- **L1（实现阶段，主 Agent）**：T3 的验收命令依赖 `testdata/rust` 存在，但该样例目录由 T10 产出。执行时按以下之一处理：先在 T3 里手写一个最小 `testdata/rust/` 骨架（3 个函数），T10 再扩成完整样例集；或把 T3 的验收改为单元测试（不起 CLI）。建议后者，避免 T3 与 T10 抢同一目录。
- **L2（实现阶段，T12）**：golden 只保留 `rule_id`/`file`/`line`/`severity`/`confidence` 五个字段，浮点分数必须在生成脚本里剔除，否则阈值微调就会让 golden 假红。
- **L3（需上游修正，暂不处理）**：`docs/arch.md` §6.1 画了 `DEF` 实体，而 `delta-arch.md` 的类图没有它——两者不是矛盾（`delta-arch` 是增量视图，把 `Refer` 的解析结果内联了），但如果实现时确实保留独立的 `Def` 类型，`delta-design.md` 的 `## Baseline Diff` 已预告要回改 `docs/arch.md`，届时一并处理。

### 实现阶段新增的遗留（solver 回填）

- **L1 → 已解决**：T3/T4 的验收没有依赖 `testdata/rust`。T3 用内联样例的单测；T4 用 `--dir crates` 跑真实仓库代码，`--worker-num 1` 与 `4` 的 JSON 哈希一致。
- **L2（待 T12）**：golden 只保留 `rule_id`/`file`/`line`/`severity`/`confidence`，浮点分数与 `elapsed_ms` 不进 JSON（`elapsed_ms` 已从 `Summary` 移到 stderr 摘要，否则并行度一致性判据必然失败）。
- **L4（需上游修正：spec）**：`token_bag` 在 extractor 里已归一化（标识符→`ID`），原始标识符不可恢复，因此**纯改名克隆只能判成 `identical`，无法产出 `renamed` 档**。这使 `spec.md` 的「改名克隆 → 输出 renamed」场景无法满足。两条出路：①`Func` 增加未归一化的签名（改 `facts.rs`，需新 US）；②把 spec 的场景改成「结构相同、标识符不同 → 输出 `duplicate`，档位为 `identical`」。当前实现走②的事实口径，但**基线未改**，留待收尾或新 US 决策。
- **L5（已修复，实现期发现的语义错误）**：`graph::unstable_dependency` 初版按 `I(from) > I(to)` 判定，与 SDP 和 `spec.md:92` 的「a 的 I=0.2 依赖 I=0.9 的 b」相反。已翻转为 `I(to) > I(from)`，并重写 3 个用例（命中/不命中/同 from 取最严重）。发现的直接证据：子代理回执中主动指出该冲突。
- **L6（偏差，已记录）**：T8 原本要求 Rust/Go/Python 三语言符号表，实际只交付了 Rust（`core::symbols` 的 resolve + basename 桥接 + Rust 导入/定义索引）。Go/Python 的导入解析并入 T9。理由：T8 与 T9 的边界在语言维度上重叠，先把 core 侧的 resolve 语义定死（含 `use crate::beta` → `src/beta` 的桥接），再让 T9 一次性铺开七种语言，避免同一套接口改两遍。
- **L7（实现期补的集成修正，不改基线）**：`graph` 建图时增加「basename 唯一匹配」回退，否则 `use crate::beta::X` 抽出的 `beta` 与模块 id `rust/src/beta` 永远对不上，环检测在真实仓库上恒为空。`symbols::resolve` 同步做同样桥接。依据：`testdata/complex` 上从 0 条环变成 `rust/src/alpha -> rust/src/beta -> rust/src/alpha`。
- **L8（实现未达夹具预期，需新 US）**：`testdata/complex/README.md` 的应检出清单有 10 条，实际命中 8 条，缺 `comment_density` 与 `hub_like`：
  - `comment_density` 判据是 `tokens/loc < 0.5 && loc ≥ 20`，但 `token_bag` 在 extractor 里已丢弃注释，`tokens` 不含注释；夹具里注释最多的函数 `loc` 不足 20 行，因此不触发。**这条规则当前只能抓到「长且稀疏」的函数，抓不到「短而注释密集」**——要么在 `Func` 上补 `comment_lines` 字段（改 `facts.rs`，需新 US），要么放弃该规则。
  - `hub_like` 用「严格大于 P95」，而 `complex` 只有 9 个模块，最近秩 P95 等于最大值，任何模块都不可能严格大于它。星形图里 hub 会与最大值并列 → 漏报。建议改成 P90 或 `mean + σ`。
  - 两条都**没有为了让夹具变绿而调参**：golden 记录的是当前真实输出（33 条），集成测试断言的 10 个锚点取自实际命中集合。
- **L9（与 task.md 的路径偏差，已接受）**：T13 的集成测试落在 `crates/cli/tests/integration.rs`，不是 task.md 写的根 `tests/integration.rs`——根 `tests/` 不属于任何 package，cargo 不会收集，写在那里等于没有测试。README.md 由 T13 编写改为留到收尾合并（`df-solver` 明确禁止写基线文档）。
