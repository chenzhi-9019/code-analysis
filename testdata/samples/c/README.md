# testdata/samples/c — C 样例目录

供坏味道规则回归使用：3 个源文件（`settle.c` 48 行 / `signature.c` 4 行 / `report.c` 27 行，共 79 行），
埋 3 条已知坏味道，每个 `rule_id` 在本目录内恰好命中 1 次。
本目录**不是**可构建工程（无 `Makefile` / `CMakeLists.txt`），也没有 `#include`，只用于解析与规则命中。
`文件:行` 为最终文件的 1-based 行号，指向函数定义首行；`duplicate` 记一对克隆。

| rule_id | 文件:行 | 依据 |
|---|---|---|
| `long_function` | `settle.c:1` | `settle_batch` 跨 48 行，含 1 处 `for`、6 处 `if`、1 处三臂 `switch`、1 处 `while`，超过 40 行下限 |
| `too_many_args` | `signature.c:1` | `assemble_order` 收 8 个具名参数（C 无默认参数、无重载，就是一个普通函数），达到 params 阈值 8 |
| `duplicate` | `report.c:1` ↔ `report.c:15` | `render_daily` 与 `render_weekly` 函数体归一化后 token 序列逐位相同（约 40 token），仅标识符不同，判 `identical` |

## 断言口径

- 三条 `rule_id` 各只应命中这一处；`duplicate` 的一对克隆，finding 落在后出现的 `report.c:15`。
- C 的克隆对只靠「语句与运算符序列完全一致、标识符全部改名」成立：两个函数都用 `while` + `if/else`
  累加，`samples[index]` 与 `values[index]` 的位置、括号数、分号数逐位对齐；若把其中一侧换成
  `?:` 或 `for`，token 序列就不再逐位相同，只能落到较低的相似档。C 也没有模板/重载可用，
  所以这对克隆是「纯改名克隆」，不需要任何泛型技巧。
- 长函数是本目录 loc 最大的函数，P95 阈值即它自身的 48 行；八个样例目录的长函数同为 48 行，
  因此把 `testdata/samples` 整体扫一次时阈值仍是 48。
- 目录内没有 `#include`，`refers` 为空，`unused_abstraction` / `feature_envy` 不会误报；没有结构体，`large_type` 不会误报。
- 本机没有 C 编译器，未做编译；语法只做了人工复读。
- 一次扫描多个样例目录时克隆判定不按语言分区，可能出现跨目录配对；本表只约束本目录单独扫描时的命中。
