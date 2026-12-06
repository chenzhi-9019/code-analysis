# testdata/samples/ts — TypeScript 样例目录

供坏味道规则回归使用：3 个源文件（`settle.ts` 48 行 / `signature.ts` 4 行 / `report.ts` 23 行，共 75 行），
埋 3 条已知坏味道，每个 `rule_id` 在本目录内恰好命中 1 次。
本目录**不是**可构建工程（无 `package.json` / `tsconfig.json`），只用于解析与规则命中。
`文件:行` 为最终文件的 1-based 行号，指向函数定义首行；`duplicate` 记一对克隆。

| rule_id | 文件:行 | 依据 |
|---|---|---|
| `long_function` | `settle.ts:1` | `settleBatch` 跨 48 行，含 1 处 `do...while`、2 处 `for...of`、8 处 `if`/`else if`，控制流全部真实，超过 40 行下限 |
| `too_many_args` | `signature.ts:1` | `assembleOrder` 收 8 个入参，是本目录参数最多的函数，达到 params 阈值 8 |
| `duplicate` | `report.ts:1` ↔ `report.ts:13` | `renderDaily` 与 `renderWeekly` 函数体归一化后 token 序列逐位相同（约 35 token），仅标识符不同，判 `identical` |

## 断言口径

- 三条 `rule_id` 各只应命中表中这一处；`duplicate` 的一对克隆，finding 落在后出现的 `report.ts:13`。
- 类型标注只用到 `number` / `number[]` / `Record<string, number>`，没有引入 `type` / `interface` 定义，
  因此不会额外造出 `large_type` 候选；本机无 TypeScript 工具链，只做了人工复读，未做编译。
- 长函数是本目录 loc 最大的函数，P95 阈值即它自身的 48 行；八个样例目录的长函数同为 48 行，
  因此把 `testdata/samples` 整体扫一次时阈值仍是 48。
- 目录内没有 `import` / `require`，`refers` 为空，`unused_abstraction` / `feature_envy` 不会误报。
- 一次扫描多个样例目录时克隆判定不按语言分区，可能出现跨目录配对；本表只约束本目录单独扫描时的命中。
