# code-analy

当前版本 **1.0.1**。预编译二进制见 [Releases](https://github.com/chenzhi-9019/code-analysis/releases)。

一次命令，扫一个目录，输出**坏味道**与**架构缺陷**清单。覆盖 C / C++ / Python / Java / Rust / Go / JS / TS 八种语言，按文件扩展名自动识别。

## 安装

预编译二进制在 [Releases](https://github.com/chenzhi-9019/code-analysis/releases)：

Release 里直接是**裸二进制**（不打包），下载即用：

| 平台 | 产物 | 下载后 |
|---|---|---|
| Windows x86_64 | `code-analy-1.0.1-x86_64-pc-windows-msvc.exe` | 直接运行 |
| Windows arm64 | `code-analy-1.0.1-aarch64-pc-windows-msvc.exe` | 直接运行 |
| Linux x86_64 | `code-analy-1.0.1-x86_64-unknown-linux-gnu` | `chmod +x` 后运行 |
| Linux arm64 | `code-analy-1.0.1-aarch64-unknown-linux-gnu` | `chmod +x` 后运行 |

```bash
# Linux 示例
curl -LO https://github.com/chenzhi-9019/code-analysis/releases/latest/download/code-analy-1.0.1-x86_64-unknown-linux-gnu
chmod +x code-analy-1.0.1-x86_64-unknown-linux-gnu
./code-analy-1.0.1-x86_64-unknown-linux-gnu --version
```

从源码构建：

```bash
cargo build --release -p code-analy-cli   # 产物：target/release/code-analy
```

## 用法

```bash
cargo build -p code-analy-cli
./target/debug/code-analy --dir PATH --worker-num 8 > report.json
```

- `--dir` 要扫描的目录（必填）
- `--worker-num` 工作线程数，默认 `min(可用核数, 32)`；传 0 报错退出 2
- `--fail-on none|high|medium` 发现到该等级及以上的问题时以退出码 1 结束（CI 用）
- `--sensitivity` 判定灵敏度：`0.0` 最松、`1.0` 最紧、默认 `0.5`（阈值与首版常量一致）
- `--dump-facts` 在 JSON 里附带结构事实（函数 / 类型 / 模块 / 引用 / 调用点）

stdout 是 JSON，stderr 是一行人读摘要：

```
scanned 33 files (rust=33) | funcs=350 types=32 modules=29 | parse_errors=0 unresolved=0 | findings=590 | 5081ms
```

## 输出契约

```json
{
  "version": 2,
  "summary": {
    "files_by_language": { "rust": 32 },
    "unknown_files": 0, "skipped_files": 0, "unsupported_files": 0,
    "read_errors": 0, "parse_errors": 0, "unresolved_refs": 0,
    "funcs": 400, "types": 36, "modules": 33,
    "loc":       { "p50": 4, "p90": 20, "p95": 32 },
    "params":    { "p50": 1, "p90": 3,  "p95": 4 },
    "complexity":{ "p50": 1, "p90": 5,  "p95": 9 },
    "sensitivity": 0.5,
    "thresholds": [
      { "rule_id": "long_function", "percentile": 95.0, "floor": 40.0, "effective": 47.0 }
    ]
  },
  "findings": [
    {
      "rule_id": "long_function",
      "severity": "high",
      "confidence": "medium",
      "loc": { "file": "src/big", "start": 12, "end": 78 },
      "evidence": { "detail": "loc=67 >= threshold=47 (sensitivity=0.50)", "threshold": "loc >= 47（sensitivity=0.50，下限 40）" }
    }
  ]
}
```

`findings` 按 `(file, start, rule_id)` 稳定排序；并行度不影响输出（1 线程与 4 线程逐字节一致，有回归测试守着）。

## 灵敏度

一个 0~1 的旋钮同时驱动每规则的分位数与绝对下限：`0.0` 最松（报得最多）、`1.0` 最紧（只报最极端）、`0.5` 时每条规则的阈值与首版常量逐一相等（`version` 与 `duplicate` 形状仍按 v2 输出）。分位数在 `P80`（松）→ `P95`/`P90`（中）→ `P99`（紧）之间移动，绝对下限同样三段插值。

| 规则 | 松（0.0） | 中（0.5，首版） | 紧（1.0） |
|---|---|---|---|
| `too_many_args` | max(P80, 5) | max(P95, 7) | max(P99, 12) |
| `long_function` | max(P80, 24) | max(P95, 40) | max(P99, 80) |
| `large_type` | fields ≥ max(P80, 12) / methods ≥ max(P80, 8) | 15 / 10 | 20 / 14 |
| `duplicate` | ≥12 token、overlap ≥ 0.60 | ≥20 token、0.70 | ≥60 token、0.85 |
| `comment_density` | tokens/loc < 0.60 | < 0.50 | < 0.35 |
| `feature_envy` | 字段访问总数 ≥2 | ≥3 | ≥5 |
| `data_clumps` | 同文件 ≥2 个高参函数 | ≥3 | ≥6 |
| `hub_like` / `god_component` | P80 | P90 | P99 |

本次生效的阈值写进 `summary.thresholds`（每规则 `rule_id`/`percentile`/`floor`/`effective`），一次扫描的判定口径可复现。

**它是音量旋钮，不是精度旋钮**。本仓 31 个文件上的实测（`scripts/compare_sensitivity.py`，标注集 15 条真问题 / 19 条已知误报）：

| 灵敏度 | findings | 已标注真问题命中 | 已标注误报重现 |
|---|---|---|---|
| 0.0 | 165 | 8/15 | 4/19 |
| 0.5 | 73 | 8/15 | 4/19 |
| 1.0 | 33 | 5/15 | 1/19 |

调紧会同时去掉真问题与误报；想提精度得改判据（见「能力边界」），只是想少看几条就调 `--sensitivity`。

注：本轮把「测试模块里的函数」「宏里用到的函数」从死代码里剔除、并把 `feature_envy` 换成字段级判据后，误报重现从 19/19 降到 4/19；真问题命中从 15/15 掉到 8/15 里的 7 条是**锚点行号漂移**（簇合并与规则改动让位置变了），不是能力退化——标注集需要重新对齐，见 validation 的遗留项。

## 规则清单


> 下表是 `--sensitivity 0.5` 时的阈值，其他档位按「灵敏度」小节插值。

| rule_id | 判据 | 阈值来源 |
|---|---|---|
| `too_many_args` | 参数个数 | `max(P95, 7)` |
| `long_function` | 函数行数 | `max(P95, 40)` |
| `large_type` | 字段 ≥15 或方法 ≥10 | 固定值 |
| `duplicate` | 归一化 token 后 Overlap ≥ 0.7，按簇合并（一个函数一条，`loc` 取簇内首处，detail 列其余位置），三档 `identical`/`renamed`/`modified` | 尺寸下限 20 token |
| `unused_abstraction` | 名字在所有调用点里 0 命中 | 调用点事实 |
| `comment_density` | `tokens/loc < 0.5` 且 loc ≥20（**近似，注释不进 token 流，见「能力边界」**） | 固定值 |
| `feature_envy` | 方法访问**参数**字段次数 > 自身 `self` 字段次数，且总访问 ≥3（字段级判据，只算参数字段） | `max(…, 3)` |
| `data_clumps` | 同文件 ≥3 个函数参数同时超阈值（**近似**） | `max(P95, 7)` |
| `cyclic_dependency` | 依赖图 SCC 大小 ≥2 或自环 | — |
| `unstable_dependency` | `I(to) > I(from)`，`I = Ce/(Ca+Ce)`（SDP） | δ=0 |
| `hub_like` | `fan_in + fan_out` > 全模块 P90 | P90 |
| `god_component` | 模块 LOC 之和 > 全模块 P90 | P90 |

## 能力边界

- **不做类型推断**：`a.foo()` 归不到具体定义，因此特性依恋、数据泥团只能给近似信号，`confidence` 标 `low`。
- **不做 git 历史类味道**：发散式变化、霰弹式修改需要 co-change 矩阵，当前没有 `--git`。
- **不做 Type-4 语义克隆**：归一化 token 相似度在语法相似度低于 70% 时失效（BigCloneBench 上同类方法的召回从 97% 掉到 5%）。
- **`comment_density` 当前不可靠**：注释在 token 化阶段被丢弃，判据退化为「token 密度低」，`testdata/complex` 的注释埋点未命中。
- **模块边界是目录层级**：没有各语言原生 package/`mod` 识别，`hub_like` 的 fan-in 口径因此偏粗。
- **精度未标定**：自噬扫本仓 31 个文件得 73 条 finding（`--sensitivity 0.5`），仍需按 `severity`/`confidence` 过滤后再人工看。
- **宏内提及算「被使用」**：`format!`/`assert_eq!`/`vec!` 的实参里出现的名字会计入 `facts.calls`，因此只在宏里被引用的函数不会被判成死代码——代价是真死代码若恰好出现在宏实参里就会漏报。
- **字段访问只算参数**：`feature_envy` 只统计接收者为参数名的字段访问（`fn f(x: &T)` 里的 `x.field`），局部变量（`let a = …; a.field`）不计；Go/C/C++ 没有 `self`/`this` 接收者，该规则在这三种语言不会触发。
- **非 Rust 语言的 impl/pub 事实未实现**：`unused_abstraction` 的 trait 实现与 `pub` 豁免只对 Rust 生效，Go/Java 等的接口实现方法仍可能被误报。
- **JSON 是 v2**：`summary` 增加 `sensitivity` 与 `thresholds`，`duplicate` 的形状随簇合并改变；按 v1 做严格校验的下游需要适配。

## 目录结构

```
crates/
  cli/        参数、输出与退出码；集成测试在 tests/integration.rs
  core/       facts / scan / symbols / metrics / rules / clones / graph / report
  lang/       tree-sitter 接入与八语言 extractor + 符号表
testdata/
  samples/    八语言样例（每语言 3 个已知坏味道 + README）
  complex/    跨语言复杂工程（README 含「应检出清单」与「当前实现核对」）
  golden/     9 份回归快照（只含 rule_id/file/line/severity/confidence）
scripts/
  update_golden.py   重新生成 golden（改规则后必须人工复核 diff）
  update_golden.sh   同一入口的 shell 包装
docs/arch.md  架构基线与决策摘要
codespec/     规格、设计与本次变更的全部产物
```

## 开发

```bash
cargo test --workspace                 # 143 个测试
cargo clippy --workspace --all-targets # 零 warning
cargo fmt --all --check
python scripts/update_golden.py        # 改规则后重生成 golden，必须人工看 diff
```

依赖方向单向：`cli → lang → core`。`core` 不依赖 `tree-sitter`，也不感知任何具体语言。
