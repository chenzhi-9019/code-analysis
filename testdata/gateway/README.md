# 多链路通信网关

同一业务协议由 [C](c)、[C++](cpp)、[Go](go)、[Java](java)、[JavaScript](js)、[Python](python)、[Rust](rust)、[TypeScript](ts) 分别实现。每个实现从标准输入读入一行会话，解析控制命令，选择主备链路，按请求标识去重并维护事务快照，最后输出一行响应。所有配额都在内存中。工程不访问网络或真实设备。

## 手写输入和预期

- [requests.txt](cases/requests.txt) 固定请求顺序。第一位是主端口 0 至 9，第二位加一为消耗的配额。
- [routes.txt](cases/routes.txt) 每行是站点名、共享备用配额、10 个主端口的配额，竖线后为手写期望。每组 10 个字符，分别对应申请 1 至 10 单位。X 表示离线，0 表示在线但无剩余配额，F 表示 10。无票据的查询不扣配额。
- [sessions.txt](cases/sessions.txt) 每行在初始配额后写入实际命令。响应按操作顺序匹配。例子 shared 的端口 0 和 2 离线，端口 1 的配额为零。备链路先承载 2 单位再承载 1 单位，第三次请求应被拒绝，期望 BBQ。

| 命令 | 行为 |
|---|---|
| 03 | 查询端口 0 是否可传输 4 单位 |
| A03 | 以票据 A 申请端口 0 的 4 单位。成功才扣费并登记票据 |
| =0X、=BF | 端口 0 断开、备用恢复至 10 单位 |
| N | 清空票据，保留配额 |
| [、]、~ | 开启单层事务、提交、回滚。快照同时保护配额与票据 |

按主链路 P、备用 B 顺序选择，不拆分流量。均离线返回 U，其余无可用配额返回 Q。已成功的票据再用于相同请求返回 D，用于不同请求返回 C。控制成功 K，非法命令或事务顺序错误 E。

## 复核方法

在仓库根目录运行。行为测试需要 Bash、C11、C++17、Go 1.20+、JDK、Node、Python 3、Rust 2021 和 tsc。脚本只构建并执行此目录的八个网关，不运行故障样本。输出放在临时目录。

```bash
bash testdata/gateway/verify.sh
python3 testdata/gateway/check.py python3 -B testdata/gateway/python/main.py
cargo test --locked -p code-analy-cli --test handwritten gateway_
code-analy --dir testdata/gateway/go --review --flow
```

[核对器](check.py)只读入固定输入和显式预期，核对行数、站点唯一性、配额字符、请求序列与响应。单个错误定位到站点、操作序号、请求及预期和实际值。运行时不生成源码、参数表或预期。

每种实现验证 100 个站点快照的 10,000 格路由预期，另有 50 个会话、232 个连续操作。统计单位是路由判断，非独立源码缺陷。八种语言共享同一组业务场景。详见[静态分析与覆盖限制](analysis.md)。
