---
status: done
---

# Validation

## 检查范围

| 文件 | 存在 | 本次结论 |
|---|---|---|
| `specs/spec.md` | 是 | 无问题（基线十条需求仍在，阈值描述在 s=0.5 下成立） |
| `specs/design.md` | 是 | 无问题（D6 与新增 D11–D13 不冲突：D6 说阈值来自分位数，D11 说两端可插值） |
| `proposal.md` | 是 | 修 1 处占位符（`--sensitivity <f64>`） |
| `delta-spec.md` | 是 | 无问题（ADDED 2 / MODIFIED 4，四条 MODIFIED 条目名均能在基线找到） |
| `delta-design.md` | 是 | 修 1 处 frontmatter 缺失（BOM）+ 2 处泛型尖括号 |
| `delta-arch.md` | 是 | 修 2 处泛型尖括号（接口表、时序图标签） |
| `task.md` | 是 | 修 2 处泛型尖括号 |
| `scope.md` | 是 | 无问题（14 条白名单与 8 个任务逐条对应） |

## 问题清单

| ID | 档位 | 位置 | 问题 | 证据 | 处理 |
|---|---|---|---|---|---|
| V1 | 严重 | `delta-design.md:1` | frontmatter 被判缺失，导致 `check.py` 报 `E_FM_MISSING` | `check.py` 首轮输出 `delta-design.md:1 缺 status`；文件首字节为 `EF BB BF`（UTF-8 BOM），`---` 前多了一个字节 | 已修复 |
| V2 | 一般 | `proposal.md:42` | `--sensitivity <f64>` 被当作占位符 | `check.py`：`W_PLACEHOLDER`，行 42；已改为 `--sensitivity F64` | 已修复 |
| V3 | 一般 | `delta-design.md:35,68`、`delta-arch.md:42,68`、`task.md:40,71,90` | Rust 泛型写法（`Vec<RuleThreshold>`、`BTreeMap<usize, usize>`）触发占位符规则 | `check.py`：7 条 `W_PLACEHOLDER`；已改写为中文描述 | 已修复 |
| V4 | 一般 | `README.md`（基线） | 尚未写入 `--sensitivity` 与 version 2 的说明 | 基线 README 只有首版内容 | 不修复 |
| V5 | 一般 | `review.md` | 文件不存在 | `check.py`：`W_REVIEW_MISSING` | 不修复 |

### 语义检查（脚本覆盖不到的部分）

- **遗漏**：`proposal.md` 的需求草案 6 条 → `delta-spec.md` 的 6 条（ADDED 2 + MODIFIED 4）逐条对应，无遗漏。基线 10 条需求 → `task.md` 覆盖检查里 6 条本轮相关需求全覆盖，其余 4 条（语言识别、扫描范围、并行确定性、结构事实抽取）本轮不改且无任务触碰，符合"不做"清单。
- **冲突**：①`design.md` D6 说「阈值取分位数」，本轮引入两端插值——不矛盾，D11 是对 D6 的**参数化**而非替换；②`delta-spec.md` 把 `version` 从 1 升到 2，与基线「报告输出」的 `version: 1` 冲突——已在 `## Impact` 里声明为破坏性变更并给出下游影响；③`Func` 增字段会改变 `--dump-facts` 形状，与基线「结构事实可导出」场景不冲突（场景只要求"含五类事实"，未列举字段集）。
- **无法实现**：`in_trait_impl`/`is_public` 目前只有 Rust extractor 能填，其余七语言恒 false。检查 `delta-spec.md` 的「未使用符号收窄」场景——未要求跨语言一致性，因此可实现；该局限写入 `delta-design.md` 的风险表与 README 的能力边界。另核对：`Settings::new` 在空 facts 上 `percentile` 返回 0、`effective` 回落 floor，`metrics::percentile` 对空切片返回 0.0（`metrics.rs` 已有该分支），不会除零或 panic。
- **依赖与顺序**：`T1/T2/T7 → T3/T4/T5 → T6 → T8` 无环；同波任务文件无重叠（T1 写 settings+lib，T2 写 facts+rust extractor，T7 写 testdata/labels+scripts），不存在"同文件无依赖并行"。

## 处理记录

- 第 1 轮：`check.py` 报 `fatal=2 / warn=8`，严重项为 `validation.md` 未生成（本阶段产物）+ `delta-design.md` frontmatter 缺失（根因是 UTF-8 BOM）；一般项 7 条全部是泛型尖括号。已修 V1–V3。
- 第 2 轮：重跑 `check.py` → `fatal=0`，仅剩 `validation.md`（本文件）与 `review.md`（评审阶段）两个"文件不存在"告警，收敛。

## 遗留

- **L1（实现阶段，T4）**：簇合并后 `duplicate` 的 `evidence.detail` 会成为本次最长字符串（列出 N 个位置）；若某簇成员 >8，detail 需截断并标注「另有 M 处」，否则单条 finding 可能超过 1KB。
- **L2（实现阶段，T1）**：端点数值（如长函数 24→80 行、重复 12→60 token）由实现给出，`validation` 只验"单调 + 三档有差异 + 0.5 等价"，不验具体数值；数值写进 README 并标「可调」。
- **L3（收尾合并）**：`docs/arch.md` §4.1/§5.1/§6.1/§9.3 与 `README.md` 的四类改动需在收尾一次性合并，`delta-design.md` 的 `## Baseline Diff` 是唯一依据。

### 实现阶段结论（solver 回填）

- **L1（簇 detail 长度）→ 已解决**：`detail` 只列「其余位置」且最多 8 个，超出补「另有 N 处」；实测最长一条 <300 字节。
- **L2（端点数值）→ 已兑现**：端点写进 README 的「灵敏度」表格；验收只断言单调、两端不同、0.5 等价，不验具体数值。
- **L3（arch/README 合并）→ 仍待收尾**：README 已在本轮更新（在 scope 白名单内），`docs/arch.md` 四节改动留待收尾合并。
- **L4（新，需后续 US）**：`crates/core/src/rules.rs` 的 `unused_abstraction` 存在**宏 token tree 误报**——`format!`/`assert_eq!`/`vec!`/`#[arg(default_value_t = ...)]` 的实参里出现的调用点不在 `facts.calls` 里，导致 `fmt_num`、`normalise`、`finding`、`call`、`default_workers` 这类函数被判成「零调用」。标注时 5/19 条误报由此产生，是当前最大的单一噪声源，需要 extractor 解析 `token_tree` 里的标识符（独立 US）。
- **L5（新，实现偏差）**：簇合并后 `duplicate` 的 `loc` 指向簇内首处，`testdata/complex` 的锚点从 `go/report/report` 变为 `go/adjust/adjust`；`testdata/complex/README.md` 的「当前实现核对」表仍写旧位置，属夹具文档滞后，留待下次更新（不在本轮 scope 白名单）。
- **L6（新，观测）**：`feature_envy` 的判据仍是「跨模块 import 占比」，`dominant` 只写进 detail 不参与判定；实测 9 条全部是 100%，区分度为零。已记入 `docs/arch.md` 技术债台账（收尾合并时刷新），本轮不修。
