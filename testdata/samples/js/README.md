# testdata/samples/js — JavaScript 样例目录

供坏味道规则回归使用：3 个源文件（`settle.js` 48 行 / `signature.js` 3 行 / `report.js` 15 行，共 66 行），
埋 3 条已知坏味道，每个 `rule_id` 在本目录内恰好命中 1 次。
本目录**不是**可构建工程（无 `package.json`），只用于解析与规则命中。
`文件:行` 为最终文件的 1-based 行号，指向函数定义首行；`duplicate` 记一对克隆。

| rule_id | 文件:行 | 依据 |
|---|---|---|
| `long_function` | `settle.js:1` | `settleBatch` 跨 48 行，含 2 处 `for`、5 处 `if`、1 处三臂 `switch`、1 处 `while`，控制流全部真实，超过 40 行下限 |
| `too_many_args` | `signature.js:1` | `assembleOrder` 收 8 个入参，是本目录参数最多的函数，达到 params 阈值 8 |
| `duplicate` | `report.js:1` ↔ `report.js:9` | `renderDaily` 与 `renderWeekly` 函数体归一化后 token 序列逐位相同（约 30 token），仅标识符不同，判 `identical` |

## 断言口径

- 三条 `rule_id` 各只应命中表中这一处；`duplicate` 的一对克隆，finding 落在后出现的 `report.js:9`。
- 三个文件都已用 `node --check` 校验语法通过（不是编译，只是语法解析）。
- 长函数是本目录 loc 最大的函数，P95 阈值即它自身的 48 行；八个样例目录的长函数同为 48 行，
  因此把 `testdata/samples` 整体扫一次时阈值仍是 48。
- 目录内没有 `import` / `require`，`refers` 为空，`unused_abstraction` / `feature_envy` 不会误报；
  没有类定义，`large_type` 不会误报。
- 一次扫描多个样例目录时克隆判定不按语言分区，可能出现跨目录配对；本表只约束本目录单独扫描时的命中。
