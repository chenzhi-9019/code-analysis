# code-analy

当前版本 **1.0.4**。预编译二进制见 [Releases](https://github.com/chenzhi-9019/code-analysis/releases)。

一次命令，扫一个目录，输出**坏味道**与**架构缺陷**清单。覆盖 C / C++ / Python / Java / Rust / Go / JS / TS 八种语言，按文件扩展名自动识别。
1.0.4 可选 `--review`、`--policy`、`--focus`。增量影响、架构设计建议、资源与并发路径使用源码附带的 Python 静态分析工具。见 [扩展审查、测试与限制](docs/review.md)。


## 安装

预编译二进制在 [Releases](https://github.com/chenzhi-9019/code-analysis/releases)：

Release 里直接是**裸二进制**（不打包），下载即用：

| 平台 | 产物 | 下载后 |
|---|---|---|
| Windows x86_64 | `code-analy-1.0.4-x86_64-pc-windows-msvc.exe` | 直接运行 |
| Windows arm64 | `code-analy-1.0.4-aarch64-pc-windows-msvc.exe` | 直接运行 |
| Linux x86_64 | `code-analy-1.0.4-x86_64-unknown-linux-gnu` | `chmod +x` 后运行 |
| Linux arm64 | `code-analy-1.0.4-aarch64-unknown-linux-gnu` | `chmod +x` 后运行 |

```bash
# Linux 示例
curl -LO https://github.com/chenzhi-9019/code-analysis/releases/download/v1.0.4/code-analy-1.0.4-x86_64-unknown-linux-gnu
chmod +x code-analy-1.0.4-x86_64-unknown-linux-gnu
./code-analy-1.0.4-x86_64-unknown-linux-gnu --version
```

从源码构建需要 Rust 1.90 及以上版本和 C/C++ 编译工具链。

```bash
cargo build --release --locked -p code-analy-cli   # 产物：target/release/code-analy
```

## 扫描与持续集成

```bash
code-analy --dir . --dump-facts > report.json
code-analy --dir . --fail-on high > ci.json
code-analy --dir . --compile-commands build/compile_commands.json --cache-dir .analysis-cache
```

标准输出只包含 JSON。启动信息、缓存命中数、耗时和扫描摘要写到标准错误。`--dir` 必填，扫描器按扩展名选取源码文件，跳过 `target`、`node_modules`、`vendor`、`build`、`dist`、`.git` 和显式指定的缓存目录。它不读取 `.gitignore`，也不跟随目录内的符号链接。

| 选项 | 行为 |
|---|---|
| `--worker-num N` | 正整数，默认取可用核数与 32 的较小值 |
| `--sensitivity F` | 取值 0 到 1。默认 0.5，较高的值通常产生更少告警 |
| `--fail-on none\|high\|medium` | 默认 `none`。指定严重度时自动检查扫描完整性 |
| `--fail-on-incomplete` | 仅检查完整性时可单独启用。未选中源码、文件失败或候选比较未完成时返回 2 |
| `--dump-facts` | 输出函数、类型、物理模块、导入与调用点 |
| `--flow` | 同时输出函数内控制流和定义到使用点的关系，自动启用事实导出 |
| `--cache-dir PATH` | 在可信本地目录缓存成功的单文件解析结果。缓存包含源码结构信息，不应提交到版本库 |
| `--compile-commands PATH` | 读取指定编译数据库。按文件采用第一条命令，优先读 `arguments`，其次按 shell 引号规则拆分 `command`。不执行命令 |
| `--git-history N` | 统计当前路径最近 N 次提交中的源码变更和共同变更。默认关闭，启用时需要可用的 Git 和本地历史 |

| 退出码 | 含义 |
|---|---|
| 0 | 未触发已启用的检查。默认模式下仍需查看 `summary.incomplete` |
| 1 | 已完成扫描，存在达到指定严重度的告警 |
| 2 | 完整性检查未通过，或参数、目录、上下文读取、输出出现错误。完整性失败优先于严重度，并保留报告 |

## 从 1.0.2 升级

**报告版本升为 `3`。** 使用严格 schema 校验的消费者须同步更新。`findings[].loc.file`、`facts.modules[].id` 和已解析依赖的目标都使用带扩展名的根目录相对路径，分隔符为 `/`。头文件和同名源文件是两个节点。旧基线应重新生成，避免按去掉后缀的路径合并告警。

- `summary.failed_files` 按相对路径列出 `read_error`、`parse_error` 或 `unsupported`。语法错误可能仍有部分事实。未知扩展名和主动忽略的目录不算读取失败。
- `summary.skipped_dirs` 是实际剪枝的目录数。旧字段 `skipped_files` 保留为 0，扫描器不会进入跳过的目录统计文件。
- `summary.skipped_clone_pairs` 统计未比较的代表函数对。`affected_clone_funcs` 统计受限比较组中涉及的不同函数，包含相同序列的成员。
- `summary.reference_status` 按解析结果计数。`resolved` 表示内部边，`external`、`ambiguous`、`not_found`、`unknown_symbol`、`out_of_scope`、`unsupported` 等分别保留原因。`unresolved_refs` 汇总未连边的记录，包含外部依赖。依赖无法定位不等于编译失败，也不自动设置 `incomplete`。
- `summary.call_targets` 为有唯一候选目标的调用点数。`facts.calls` 包含位置、调用者、接收者、参数个数和可选目标。`facts.refers` 分开保存导入名及绑定别名。`facts.modules` 的扇入和扇出与架构规则共用同一张图。
- `facts.flows` 中的 `entry`、`successors` 和 `reaching` 使用同一函数内的块下标。`reaching` 按变量名列出能到达使用点的定义。`summary.history.changes` 按文件计数，`cochanges` 按共同变更次数降序列出文件对。单次涉及超过 100 个选中源码文件的提交只计变更，跳过两两组合并计入 `large_commits`。

## 检测规则

下表采用默认灵敏度。完整阈值和分位数来源见 `summary.thresholds`。建议先用 `0.5` 建立基线，再结合项目的人工复核结果选择阻断规则。

| 规则 | 判据 |
|---|---|
| `too_many_args`、`long_function` | 参数数达到 `max(P95, 7)` 或函数行数达到 `max(P95, 40)` |
| `high_complexity` | 认知复杂度达到 15 |
| `large_type` | 至少 15 个字段或 10 个方法 |
| `duplicate` | 从 20 个归一化 token 起参与比较，重叠度至少 0.7。先合并相同序列，再比较同桶和相邻桶，每个重复簇报告一次 |
| `unused_abstraction` | 无匹配调用，豁免可识别的公开接口、入口、测试和 trait 实现。未消歧调用按同语言名称保守匹配 |
| `comment_density` | 函数至少 20 行，包含注释的物理行占比至少 50%。行尾注释可与代码同处一行，空行另计 |
| `feature_envy` | 自身字段访问非零，参数字段访问更多，总访问至少 3 次 |
| `data_clumps` | 同文件至少 3 个函数共享连续的 3 个参数，按名称、顺序和已提取的类型匹配 |
| `cyclic_dependency` | 依赖图中存在多节点强连通分量或自环。C/C++ 报告的是物理包含环 |
| `unstable_dependency` | 目标不稳定度高于来源，不稳定度按扇出占总度数的比例计算 |
| `hub_like`、`god_component` | 模块总度数或模块函数行数之和超过 P90 |

## 能力边界

- 解析使用 Tree-sitter。C/C++ 支持 `-I`、`-iquote`、`-isystem`、`/I` 和 `-x` 的常用写法，只将扫描范围内的文件作为目标。宏展开、条件编译、模板实例化和虚调用仍需编译器验证。
- Rust 识别常见 Cargo 清单中的包名和直接依赖。自定义库路径、重导出、复杂工作区配置、动态导入及重载可能无法消歧。模块以物理文件为粒度，调用目标属于静态候选。
- 函数内分析覆盖常见语句、条件、循环和显式退出。异常路径、别名、跨函数数据流和复杂语句尚未精确建模。共同变更频次仅供人工研判。
- 缓存键包含版本、语言、路径、内容和控制流选项。全局符号、阈值、依赖图和重复簇每次重算。每组近似比较最多 20,000 对，超出时优先共享片段，报告未比较数量。
- 归一化会折叠标识符和字面量，重复结果只表示结构相似。人工标注集用于跟踪历史命中和误报，不能推导整个项目的准确率。

## 开发和回归

[固定测试数据及复现方法](testdata/README.md) 包含八个独立工程、静态缺陷正反例和兼容性快照。

[坏味道、架构腐化与过度设计](testdata/smells/README.md) 收录 30 项静态规则的缺陷及修正样本、已知误报和漏报、100 组业务对照与历史回放。查看[逐例结果](testdata/smells/results.md)。

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --locked
python scripts/compare_sensitivity.py
python scripts/noise_profile.py
```

`testdata/regression/complex` 包含 10 个目标位置。需要更新预期快照时，运行 `python scripts/update_golden.py` 并人工检查 9 份 JSON 的差异。`testdata/regression/labels/expected.json` 中的历史标注优先按限定符号名匹配，仅在缺少符号信息时使用行号容差。

实现分为 `crates/cli`（选项、工程上下文和报告）、`crates/lang`（语言解析、缓存与局部控制流）、`crates/core`（事实、规则、符号和依赖图）。详见 [架构说明](docs/arch.md) 和 [变更记录](CHANGELOG.md)。
