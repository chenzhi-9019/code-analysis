---
status: done
---

# Scope

## 目标范围

把写死的阈值换成一个 0~1 的灵敏度旋钮（每规则两端插值）、重复检测按簇合并、未使用符号判据收窄、报告 schema 升到 v2，并补一份人工标注集与三档对比脚本。边界由 `delta-spec.md` 的 ADDED 2 条 + MODIFIED 4 条驱动，任务清单见 `task.md`。

## 可改（白名单）

- `crates/core/src/settings.rs`
- `crates/core/src/lib.rs`
- `crates/core/src/facts.rs`
- `crates/core/src/rules.rs`
- `crates/core/src/clones.rs`
- `crates/core/src/graph.rs`
- `crates/core/src/report.rs`
- `crates/cli/src/main.rs`
- `crates/cli/tests/integration.rs`
- `crates/lang/src/extractor/rust.rs`
- `testdata/labels/**`
- `testdata/golden/**`
- `scripts/compare_sensitivity.py`
- `README.md`

## 明确不动

- `codespec/**`（基线与本 change 的产物由各阶段 skill 维护；执行阶段只读）
- `docs/**`（`docs/arch.md` 由收尾合并改）
- `.agents/**`（skill 与模板）
- `tmp/**`（调研产物与证据底稿）
- `Cargo.toml`、`Cargo.lock`（本轮不新增依赖）
- `crates/lang/src/extractor/{c,cpp,go,java,js,python,ts}.rs`、`crates/lang/src/parser.rs`、`crates/lang/src/symbols/**`、`crates/core/src/{metrics,symbols,scan}.rs`（直接关联但本轮不动，见 `delta-arch.md` 的「直接关联模块」表）

## 越界处置

停手，报「需要改 X，因为 Y，对应 Z 需求」（X 为路径、Y 为理由、Z 为需求名），拿到用户确认后才扩范围；不许先改了再解释。

## 与任务的一致性

| 任务 | 涉及文件 | 命中白名单 |
|---|---|---|
| T1 | `crates/core/src/settings.rs`、`crates/core/src/lib.rs` | 前两行 |
| T2 | `crates/core/src/facts.rs`、`crates/lang/src/extractor/rust.rs` | 第 3、10 行 |
| T3 | `crates/core/src/rules.rs` | 第 4 行 |
| T4 | `crates/core/src/clones.rs` | 第 5 行 |
| T5 | `crates/core/src/graph.rs` | 第 6 行 |
| T6 | `crates/core/src/report.rs`、`crates/cli/src/main.rs` | 第 7–8 行 |
| T7 | `testdata/labels/expected.json`、`scripts/compare_sensitivity.py` | 第 11、13 行 |
| T8 | `testdata/golden/*`、`crates/cli/tests/integration.rs`、`README.md` | 第 12、9、14 行 |

白名单与任务清单一一对应，无多出项（`Cargo.lock` 本轮不新增依赖，故不列入）。
