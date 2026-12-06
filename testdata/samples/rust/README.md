# testdata/samples/rust — Rust 样例目录

供坏味道规则回归使用：3 个源文件（`settle.rs` 48 行 / `signature.rs` 6 行 / `report.rs` 23 行，共 77 行），
埋 3 条已知坏味道，每个 `rule_id` 在本目录内恰好命中 1 次。
本目录**不是**可构建工程（无 `Cargo.toml`，也不在 workspace members 内），只用于解析与规则命中。
`文件:行` 为最终文件的 1-based 行号，指向函数定义首行；`duplicate` 记一对克隆。

| rule_id | 文件:行 | 依据 |
|---|---|---|
| `long_function` | `settle.rs:1` | `settle_batch` 跨 48 行（签名 + 46 行函数体 + 收尾括号），含 1 处 `for`、6 处 `if`、1 处 `match`、1 处 `while`，超过 40 行下限 |
| `too_many_args` | `signature.rs:1` | `assemble_order` 收 8 个入参，是本目录参数最多的函数，达到 params 阈值 8 |
| `duplicate` | `report.rs:1` ↔ `report.rs:13` | `render_daily` 与 `render_weekly` 函数体归一化后 token 序列逐位相同（实测 34 token，远超 20 下限），仅标识符不同，判 `identical` |

## 断言口径

- 三条 `rule_id` 各只应命中表中这一处；`duplicate` 的一对克隆，finding 落在后出现的 `report.rs:13`。
- 目录内没有 `use` 声明，`refers` 为空，`unused_abstraction` / `feature_envy` 不会误报；
  没有类型定义，`large_type` 不会误报。
- 长函数是本目录 loc 最大的函数，P95 阈值即它自身的 48 行；八个样例目录的长函数同为 48 行，
  因此把 `testdata/samples` 整体扫一次时阈值仍是 48，不会因 P95 抬高而漏报。
- 若把多个样例目录放在一次扫描里，克隆判定不按语言分区，可能出现跨目录配对的额外 `duplicate`；
  本表只约束本目录单独扫描时的命中。
