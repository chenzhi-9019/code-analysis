# testdata/samples/java — Java 样例目录

供坏味道规则回归使用：3 个源文件（`Settlement.java` 50 行 / `Signature.java` 6 行 / `Report.java` 17 行，共 73 行），
埋 3 条已知坏味道，每个 `rule_id` 在本目录内恰好命中 1 次。
本目录**不是**可构建工程（无 `pom.xml` / `build.gradle`），只用于解析与规则命中；三个文件都在默认包内，
没有 `package` 与 `import` 声明。
`文件:行` 为最终文件的 1-based 行号，指向方法定义首行；`duplicate` 记一对克隆。

| rule_id | 文件:行 | 依据 |
|---|---|---|
| `long_function` | `Settlement.java:2` | `settleBatch` 跨 48 行（L2–L49），含 1 处 `for`、9 处 `if`（含 `else if`）、1 处 `while`，分支全部是真实控制流，超过 40 行下限 |
| `too_many_args` | `Signature.java:2` | `assembleOrder` 收 8 个入参，是本目录参数最多的方法，达到 params 阈值 8 |
| `duplicate` | `Report.java:2` ↔ `Report.java:10` | `renderDaily` 与 `renderWeekly` 方法体归一化后 token 序列逐位相同（约 30 token），仅标识符不同，判 `identical` |

## 断言口径

- 三条 `rule_id` 各只应命中表中这一处；`duplicate` 的一对克隆，finding 落在后出现的 `Report.java:10`。
- 三个类各自 6–50 行，都低于 `large_type` 的 60 行下限；每个类最多 2 个方法，也达不到 15 字段 / 10 方法。
- 长函数是本目录 loc 最大的方法，P95 阈值即它自身的 48 行；八个样例目录的长函数同为 48 行，
  因此把 `testdata/samples` 整体扫一次时阈值仍是 48。
- 没有 `package` / `import`，`refers` 为空，`unused_abstraction` / `feature_envy` 不会误报。
- 一次扫描多个样例目录时克隆判定不按语言分区，可能出现跨目录配对；本表只约束本目录单独扫描时的命中。
