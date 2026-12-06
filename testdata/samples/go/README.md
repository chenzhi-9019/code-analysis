# testdata/samples/go — Go 样例目录

供坏味道规则回归使用：3 个源文件（`settle.go` 50 行 / `signature.go` 6 行 / `report.go` 23 行，共 79 行），
埋 3 条已知坏味道，每个 `rule_id` 在本目录内恰好命中 1 次。
本目录**不是**可构建工程（无 `go.mod`），只用于解析与规则命中；三个文件同属 `package samples`。
`文件:行` 为最终文件的 1-based 行号，指向函数定义首行；`duplicate` 记一对克隆。

| rule_id | 文件:行 | 依据 |
|---|---|---|
| `long_function` | `settle.go:3` | `SettleBatch` 跨 48 行（L3–L50），含 2 处 `for`、7 处 `if`、1 处三臂 `switch`，超过 40 行下限 |
| `too_many_args` | `signature.go:3` | `AssembleOrder` 收 8 个入参，是本目录参数最多的函数，达到 params 阈值 8 |
| `duplicate` | `report.go:3` ↔ `report.go:14` | `RenderDaily` 与 `RenderWeekly` 函数体归一化后 token 序列逐位相同（约 30 token），仅标识符不同，判 `identical` |

## 断言口径

- 三条 `rule_id` 各只应命中表中这一处；`duplicate` 的一对克隆，finding 落在后出现的 `report.go:14`。
- 导出名按 Go 惯例首字母大写；8 参函数把参数写成 8 条独立的 `parameter_declaration`（不用 `a, b int64`
  的合并写法），避免参数计数把它们当成 1 个。
- 长函数是本目录 loc 最大的函数，P95 阈值即它自身的 48 行；八个样例目录的长函数同为 48 行，
  因此把 `testdata/samples` 整体扫一次时阈值仍是 48。
- 目录内没有 `import`，`refers` 为空，`unused_abstraction` / `feature_envy` 不会误报；没有结构体，`large_type` 不会误报。
- 一次扫描多个样例目录时克隆判定不按语言分区，可能出现跨目录配对；本表只约束本目录单独扫描时的命中。
