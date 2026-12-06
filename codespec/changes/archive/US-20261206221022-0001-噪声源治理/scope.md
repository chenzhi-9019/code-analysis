---
status: done
---

# Scope

## 目标范围

换掉两条规则的判据，并补齐支撑它们的事实：`Func` 增加测试模块标记与自/他字段访问计数，Rust 从 `token_tree` 收集宏内调用点，`feature_envy` 改为字段级判据。边界由 `delta-spec.md` 的三条 MODIFIED 驱动，任务见 `task.md`。

## 可改（白名单）

- `crates/core/src/facts.rs`
- `crates/core/src/rules.rs`
- `crates/core/src/settings.rs`
- `crates/lang/src/extractor/mod.rs`
- `crates/lang/src/extractor/rust.rs`
- `crates/lang/src/extractor/c.rs`
- `crates/lang/src/extractor/cpp.rs`
- `crates/lang/src/extractor/go.rs`
- `crates/lang/src/extractor/java.rs`
- `crates/lang/src/extractor/js.rs`
- `crates/lang/src/extractor/python.rs`
- `crates/lang/src/extractor/ts.rs`
- `crates/cli/tests/integration.rs`
- `testdata/golden/**`
- `README.md`

## 明确不动

- `codespec/**`（基线与本 change 产物由各阶段 skill 维护）
- `docs/**`（`docs/arch.md` 由收尾合并改）
- `.agents/**`、`tmp/**`
- `Cargo.toml`、`Cargo.lock`（本轮不新增依赖）
- `crates/core/src/{scan,symbols,metrics,report,clones,graph,lib,settings}.rs` 中除 `settings.rs` 外的全部文件
- `crates/lang/src/{parser.rs,symbols/**}`
- `crates/cli/src/main.rs`（CLI 参数不变）
- `testdata/{samples,complex,labels}/**`（标注集与夹具不随本轮改动）

## 越界处置

停手，报「需要改 X，因为 Y，对应 Z 需求」，拿到用户确认后才扩范围；不许先改了再解释。

## 与任务的一致性

| 任务 | 涉及文件 | 命中白名单 |
|---|---|---|
| T1 | `crates/core/src/facts.rs`、`crates/lang/src/extractor/mod.rs` | 第 1、4 行 |
| T2 | `crates/lang/src/extractor/rust.rs` | 第 5 行 |
| T3 | `crates/core/src/rules.rs`、`crates/core/src/settings.rs` | 第 2–3 行 |
| T4 | `crates/lang/src/extractor/{c,cpp,go,java,js,python,ts}.rs` | 第 6–12 行 |
| T5 | `testdata/golden/**`、`crates/cli/tests/integration.rs`、`README.md` | 第 13–15 行 |

白名单与任务一一对应，无多出项。
