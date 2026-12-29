# 八语言静态审查回归样本

`cases.csv` 的每行是一条可重放的输入与预期结果。八种语言分别执行相同的 25,000 组输入。首列是参数个数，接下来两列为算术或位运算，shape 0 至 4 分别为直线、条件、嵌套条件、循环与嵌套条件、密集分支。predicate 指定比较和常量变体，最后两列是默认灵敏度下参数过多及认知复杂度的预期命中值。每批 100 个同参数数量的函数，保持阈值分布稳定。

`projects/` 存放 C、C++、Python、Java、Rust、Go、JS 和 TS 各一个独立小工程。入口调用含 7 个参数的 compute，至少两个模块，测试要求能提取函数、参数数目及调用点。每语言另生成 9 种参数规模的工程。固定样本计入 10 个工程，不重复计数。

在仓库根目录执行下列命令。矩阵仅读取源码进行静态检查，临时生成的源码按批次清理。

```bash
cargo build --release --locked
python scripts/matrix.py target/release/code-analy
python scripts/matrix.py target/release/code-analy cpp
python scripts/review/test_review.py
```
