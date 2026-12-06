---
status: done
---

# Review

## 评审包

| 项目 | 内容 |
|---|---|
| 变更范围 | 新增 `crates/core/src/settings.rs`、`testdata/labels/expected.json`、`scripts/compare_sensitivity.py`；改 `crates/core/src/{lib,facts,rules,clones,graph,report}.rs`、`crates/cli/src/main.rs`、`crates/cli/tests/integration.rs`、`crates/lang/src/extractor/rust.rs`、`README.md`；7 个语言 extractor 各 1 行（越界获批）。仓库非 git 仓库，范围按 mtime 窗口（21:53–22:47）+ 内容取证判定 |
| 对应需求 | `delta-spec.md`：ADDED 2（灵敏度参数、阈值随灵敏度插值）+ MODIFIED 4（坏味道规则、重复检测、报告输出、测试数据与回归） |
| 验证证据 | `cargo test --workspace` → 129 passed；`clippy` → 0 warning；`fmt --check` → exit 0；`compare_sensitivity.py` → 315/226/172 条、TP 15/15、FP 19/19；`--sensitivity 0.5` 与不传参数 stdout SHA256 相同；`--sensitivity -0.1` → exit 2 且 stderr 带范围 |
| 评审方式 | 独立 subagent 评审（只给评审包与规范，不给实现思路）；本文件结论由作者逐条复跑后定 |

## 作者自查

- [x] 每个 `完成` 任务的验收命令都跑过并有输出（`task.md` 8 条记录）
- [x] `check.py` 无严重项（`ok=true fatal=0`，仅 review.md 待生成）
- [x] 变更未超出 `delta-spec.md` 范围（一处越界已获批并记录）
- [x] 没有把「看起来对」当「验证过」：两条严重项均由实跑复现（`下限 0`、负值提示）

## 意见清单

| ID | 档位 | 位置 | 问题 | 证据 | 结论 |
|---|---|---|---|---|---|
| R1 | 严重 | `rules.rs:65` | `effective("too_many_args.floor")` 引用不存在的键，`effective()` 对未知键静默返回 0 → 每条 finding 的 `evidence.threshold` 写「下限 0」且不带分位数 | 实测输出 `params >= 7（sensitivity=0.50，下限 0）`；`SPECS` 只注册 `too_many_args`/`long_function` 两个键 | 接受 |
| R2 | 严重 | `delta-spec.md:20`、`delta-design.md:24`、`README.md:52`、`task.md:13` | 「s=0.5 与首版逐字节一致」不成立（`version:2`、新增两个 summary 字段、duplicate 形状、规则收窄都改变了输出）；只在同一代码路径上验证了「默认=显式 0.5」 | 两档 hash 同，但 379 条→226 条、duplicate 208→41、unused 122→133 | 部分接受 |
| R3 | 一般 | `main.rs:32` | `--sensitivity -0.1` 被 clap 当未知参数（提示无取值范围），与 ADDED 场景要求不符 | `error: unexpected argument '-0' found` | 接受 |
| R4 | 一般 | `settings.rs:210`、`clones.rs:122` | `summary.thresholds.effective` 与 evidence 数值不一致（16.8 vs 16；0.6599 vs 0.66） | `--sensitivity 0.3` 实测 | 接受 |
| R5 | 一般 | `clones.rs:43` | MODIFIED 要求 evidence 列「全部位置」，实现截断到 8 个 | `MAX_LISTED_POSITIONS=8` | 部分接受 |
| R6 | 一般 | `settings.rs:45` | `skip_serializing_if` 让 7/11 条 thresholds 没有 `percentile` 键 | JSON 实测 | 部分接受 |
| R7 | 一般 | `rules.rs:301` | `unused_abstraction` 收窄没触及真噪声：133 条里 122 条是 `#[cfg(test)]` 模块里的测试函数 | 按 cfg(test) 行号区间统计 | 接受 |
| R8 | 一般 | `rules.rs:314` | 三个新豁免没有规则级测试；`task.md` 记的「13 passed」含 1 条 settings 用例 | `cargo test -p code-analy-core rules -- --list` | 接受 |
| R9 | 一般 | `scope.md:35` | 白名单「明确不动」的 7 个 extractor 被改，scope 未回填 | 7 文件各 1 行 `..Default::default()` | 接受 |
| R10 | 一般 | `delta-spec.md:87`、`README.md:26` | Impact 自称 dump-facts 形状不变，与实现矛盾；README 输出契约仍写 `version: 1` 与 `p95 of loc=48` | facts 实测含两个新字段 | 部分接受 |
| R11 | 一般 | `rules.rs:287` | `unused_abstraction` 文档注释仍是旧 `refers` 判据；注释里任务号错位 | 实现只看 `facts.calls` | 接受 |
| R12 | 一般 | `delta-design.md:30`、`delta-arch.md:42` | 设计写 `Range`（两段）+ `percentile()`/`floor()`，代码是 `Seg`（三段） + `effective()` | grep 0 命中 `Range`/`percentile(` | 部分接受 |
| R13 | 一般 | `settings.rs:247` | 端点表只钉死 `mid`，loose/tight 改错无测试能抓到；两处重言式测试 | 断言行 | 部分接受 |
| A1 | 建议 | `rules.rs:62` | `from_settings(settings, facts)` 的 `facts` 参数没人读，靠 `let _ = facts;` 消警告 | 代码行 | 接受 |
| A2 | 建议 | `main.rs:92` | 三层 clamp，且 `validate_sensitivity` 的 `Ok` 值被丢弃、仍传裸值 | 代码行 | 部分接受 |
| A3 | 建议 | `lib.rs:17` | 导出/派生面过宽（`RuleThreshold` 只有 report 用、`Seg` 全私有使用） | grep | 部分接受 |
| A4 | 建议 | `settings.rs:103` | `comment_density` 的「floor」实际是上限；`architecture` 的 `floor=0` 是占位仍输出 | JSON 实测 | 部分接受 |
| A5 | 建议 | `README.md:19` | 测试数 113（实 129）、stderr 示例 `findings=590`（实 226）、「31 个文件」（实 32） | 实测 | 接受 |
| A6 | 建议 | `scripts/compare_sensitivity.py:28` | ±2 行容差判命中、命中率低也 exit 0；`clones.rs:423` 有无触发路径的 `unwrap_or` | 代码行 | 部分接受 |

## 长度超阈值

| 位置 | 行数 | 为什么不能再拆 |
|---|---|---|
| `rules.rs` | 895（测试 300+） | 8 条规则共用一份 `Thresholds`；拆分与端点表解耦是独立重构，转 L11 |
| `graph.rs` | 843（测试 360+） | 建图 + 四类检测共用 `DepGraph` 与一次分位数计算；拆 `build` 要新增中间类型 |
| `clones.rs` | 752 | 簇合并的 `cluster_findings` + `cluster_finding` 合计 107 行，可按「建簇/渲染」再切一刀（转 L11） |
| `cli/main.rs` `run` | 86 | 一次装配 scan → parse → resolve → settings → 三分析 → report；拆开要把 5 个中间产物打包成新结构 |
| `settings.rs` `Settings::new` | 44 | 四段 f64 向量收集 + 7 次取值，可抽 `Thresholds` 构造（转 L11） |

## 回归

| 修复 | 命令 | 结果 |
|---|---|---|
| R1 下限 0 | `cargo test -p code-analy-core rules` + 实跑 | 73 passed（新增 `evidence_reports_real_floor_and_not_zero`）；输出改为 `loc >= 42（sensitivity=0.50，下限 40）` |
| R3 负值提示 | `cargo test -p code-analy-cli --test integration` + 实跑 | 8 passed（集成补负值用例）；`--sensitivity -0.1` → exit 2 + `must be within 0.0..=1.0, got -0.1` |
| R4 数值一致性 | 实跑 `--sensitivity 0.3` | `summary` 的 `min_tokens` 取整、`overlap` 保留两位，与 evidence 同值 |
| A1 无用参数 | `cargo test --workspace` | 全绿，`from_settings` 不再收 `facts` |
| R11 旧注释 | 代码检查 | `unused_abstraction` 文档改为 calls 判据并写明宏 token tree 局限 |
| 全量回归 | `cargo test --workspace` / `clippy` / `fmt --check` / `update_golden.py` | 129 passed / 0 warning / exit 0 / 9 份 golden |

## 结论

- 严重：剩余 **0** 条。R1 已修并有回归测试；R2 为**部分接受**——「与首版逐字节一致」这句表述确实不成立，但代码没有缺陷，修法是把验收判据改成可验证形式（「默认 = 显式 0.5」+「阈值与首版常量逐一相等」），属基线文档改动，转 L7 由收尾合并处理。
- 一般：11 条。已修 R3/R4/R9/R11；R1 关联的 R8 部分修（新增 floors 测试，豁免用例转 L11）；R5/R6/R10/R12/R13 转 L7–L13。
- 建议：6 条。A1 已修；其余转 L12/L13 或在收尾合并时就地改写。
