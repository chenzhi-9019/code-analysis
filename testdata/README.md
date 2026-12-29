# 静态分析测试数据

| 目录 | 用途 | 断言 |
|---|---|---|
| [smells](smells) | 代码、架构腐化、过度设计、可靠性和历史变更 | [30 项规则和上下文实测](smells/results.md)，只读缺陷源码 |
| [gateway](gateway) | 同一主备通信网关的八语言实现，固定路由预期与连续会话 | [分析记录](gateway/analysis.md)、行为核对器、CLI 跨模块回归 |
| [projects](projects) | 可独立运行的八个小工程，覆盖真实控制流和模块协作 | [Rust CLI 测试](../crates/cli/tests/handwritten.rs)逐工程校验模块、符号、参数、分支及指定规则的误报 |
| [rules](rules) | 仅用于解析的缺陷与对照样本，禁止编译执行 | 同一 CLI 测试核对文件、行号、依赖边及豁免；[资源测试](../scripts/review/test_review.py)核对资源、起点及路径终点 |
| [regression](regression) | samples 中的八语言结算片段、complex 多模块混合工程、golden 九份快照、labels 历史人工标注 | [集成测试](../crates/cli/tests/integration.rs)与 [灵敏度对照](../scripts/compare_sensitivity.py) |

所有新增场景均直接写在版本库中。每个项目独立扫描，防止其他工程改变阈值。一个文件可以包含多个断言，避免按行数、参数排列或重复执行次数统计业务场景。

## 在仓库根目录复核

```sh
cargo test --workspace --locked
bash testdata/gateway/verify.sh
cargo build --release --locked
python scripts/review/check_smells.py --binary target/release/code-analy
python scripts/review/test_review.py
python scripts/compare_sensitivity.py
```

## 工程行为测试

进入每个子目录后分别执行。下列命令适用于 Linux。编译产物放在临时目录，避免影响扫描。

| 目录 | 场景 | 命令 |
|---|---|---|
| [c/frames](projects/c/frames) | 长度不足、尾部多余、异或校验失败、空载荷 | `gcc -std=c11 frame.c main.c -o /tmp/frames && /tmp/frames` |
| [cpp/leases](projects/cpp/leases) | 租约移动、重复获取、异常退出后的析构归还 | `g++ -std=c++17 pool.cpp main.cpp -o /tmp/leases && /tmp/leases` |
| [go/quota](projects/go/quota) | 跨窗口、过期请求、并发配额 | `go test ./...` |
| [java/refunds](projects/java/refunds) | 幂等退款、冲突金额、余额边界 | `javac -d /tmp/ledger Ledger.java Main.java && java -ea -cp /tmp/ledger Main` |
| [js/queue](projects/js/queue) | Promise 合并、异常清理、不同键隔离 | `node --test queue.test.mjs` |
| [python/routing](projects/python/routing) | 最长前缀、地址族、原子替换失败回滚 | `python -B test_routes.py` |
| [rust/replay](projects/rust/replay) | 重复包、64 位滑窗边界、大幅跳号 | `rustc --edition=2021 --test src/main.rs -o /tmp/window && /tmp/window` |
| [ts/session](projects/ts/session) | 超时重试上限、迟到事件、断开连接 | `tsc --strict --target ES2022 --module commonjs --outDir /tmp/session-ts main.ts && node /tmp/session-ts/main.js` |

## 静态规则

- [architecture](rules/architecture) 中 domain 与 service 同时引用驱动头文件，只允许 service 访问。
- [design](rules/design) 中单纯转发与单位换算只差一层语义。显式保护接口后两者均不应报告。
- [flow](rules/flow) 中不可达出口、无效覆写和参数过多均有对应对照。
- [resources](rules/resources) 包含失败路径泄漏、别名释放、条件赋值、二次释放、数组释放不匹配与正常释放。只读源码，不执行。

快照更新工具只维护预期报告，修改前检查规则与位置是否正确。禁止用扫描输出自动替代手写场景的预期。
