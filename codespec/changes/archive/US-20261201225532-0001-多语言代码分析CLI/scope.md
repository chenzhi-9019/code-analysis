---
status: done
---

# Scope

## 目标范围

本次是首版落地：从空仓库建立三 crate workspace、八语言解析与符号表、四类分析与 JSON 报告、testdata 回归资产。边界由基线 `spec.md` 十条需求（经 `delta-spec.md` 声明为 `Skipped`）驱动，任务清单见 `task.md`。

## 可改（白名单）

- `Cargo.toml`
- `Cargo.lock`
- `crates/cli/**`
- `crates/core/**`
- `crates/lang/**`
- `testdata/**`
- `tests/**`
- `scripts/**`
- `README.md`

## 明确不动

- `codespec/**`（基线与 change 产物由各阶段 skill 维护；执行阶段只读）
- `docs/**`（`docs/arch.md` 由收尾合并步骤修改，执行阶段不碰）
- `.agents/**`（skill 与模板）
- `tmp/**`（调研产物与证据底稿）

## 越界处置

停手，报「需要改 X，因为 Y，对应 Z 需求」（X 为路径、Y 为理由、Z 为需求名），拿到用户确认后才扩范围；不许先改了再解释。

## 与任务的一致性

`task.md` 十三个任务的「涉及文件 / 模块」全部落在上述九条 glob 内：

| 任务 | 涉及文件 | 命中白名单 |
|---|---|---|
| T1 | `Cargo.toml`、`crates/*/Cargo.toml`、`crates/cli/src/main.rs` | `Cargo.toml`、`crates/cli/**` |
| T2 / T4 / T5 / T6 / T7 / T8 | `crates/core/src/*.rs` | `crates/core/**` |
| T3 / T8 / T9 | `crates/lang/src/**` | `crates/lang/**` |
| T10 / T11 / T12 | `testdata/**` | `testdata/**` |
| T12 | `scripts/update_golden.sh` | `scripts/**` |
| T13 | `tests/integration.rs`、`README.md` | `tests/**`、`README.md` |

`Cargo.lock` 未出现在任何任务的涉及文件里，但它是 `cargo build` 的必然产物（T1 起就会生成），因此列入白名单；这是白名单比任务清单多出的唯一一项，理由是构建产物的必然性与 ABI 锁版本要求（`delta-design.md` 的风险项）。
