# 静态扫描逐项结果

扫描器自报版本（构建来源见同目录 README） `code-analy 1.0.4`，灵敏度 0.5。缺陷样本与修正对照分别扫描。文件链接指向手写输入。

| 分组 | 指定位置命中 | 指定对照无同规则告警 | 额外告警（缺陷版 / 对照版） |
|---|---:|---:|---:|
| code | 11/11 | 11/11 | 7 / 7 |
| structure | 18/18 | 11/11 | 0 / 3 |
| abstraction | 5/5 | 3/3 | 0 / 0 |
| lifetime | 12/12 | 10/10 | 13 / 12 |
| limits | 9/9 | 9/9 | 5 / 4 |

## 固定预期

同一规则在同一文件有多处预期时，对照只计一次。层级环链接指向分层模型。路径证据包含函数、资源、起点与终点。

| 规则 | 缺陷样本 | 证据或行号 | 检测 | 对照文件 | 业务依据 |
|---|---|---|---|---|---|
| `too_many_args` | [publish.ts](code/bad/publish.ts#L1) | `1` | 命中 | [未触发](code/good/publish.ts) | 七个参数，端点与交付选项可分别成组 |
| `high_complexity` | [tariff.py](code/bad/tariff.py#L1) | `1` | 命中 | [未触发](code/good/tariff.py) | 账单嵌套遍历、税费与审计相互穿插 |
| `long_function` | [tariff.py](code/bad/tariff.py#L1) | `1` | 命中 | [未触发](code/good/tariff.py) | 拆出金额计算，保留汇总入口 |
| `large_type` | [terminal.rs](code/bad/terminal.rs#L1) | `1` | 命中 | [未触发](code/good/terminal.rs) | 连接、账单和打印字段共用大对象 |
| `duplicate` | [allowance.go](code/bad/allowance.go#L3) | `3` | 命中 | [未触发](code/good/allowance.go) | 语音与视频按分钟向上取整的重复算法 |
| `feature_envy` | [Pricing.java](code/bad/Pricing.java#L7) | `7` | 命中 | [未触发](code/good/Pricing.java) | 价格计算反复读取包裹的三个内部字段 |
| `data_clumps` | [endpoint.cpp](code/bad/endpoint.cpp#L2) | `2` | 命中 | [未触发](code/good/endpoint.cpp) | 三个函数重复传递主机、端口、TLS |
| `unused_abstraction` | [lease.c](code/bad/lease.c#L1) | `1` | 命中 | [未触发](code/good/lease.c) | 私有的未来续约逻辑没有调用者 |
| `comment_density` | [format.js](code/bad/format.js#L1) | `1` | 命中 | [未触发](code/good/format.js) | 12/24 行逐句复述代码，恰好达到默认阈值 |
| `unreachable_candidate` | [dispatch.py](code/bad/dispatch.py#L5) | `5` | 命中 | [未触发](code/good/dispatch.py) | 返回之后才记录尝试 |
| `overwritten_assignment` | [dispatch.py](code/bad/dispatch.py#L9) | `9` | 命中 | [未触发](code/good/dispatch.py) | 到期时间在读取前被另一个时钟基准覆盖 |
| `cyclic_dependency` | [domain/control.js](structure/bad/domain/control.js#L1) | `1` | 命中 | [未触发](structure/good/domain/control.js) | 面板和采样模块互相导入 |
| `unstable_dependency` | [domain/control.js](structure/bad/domain/control.js#L1) | `1` | 命中 | [未触发](structure/good/domain/control.js) | 高扇入核心反向依赖设备适配 |
| `hub_like` | [domain/control.js](structure/bad/domain/control.js#L1) | `1` | 命中 | [未触发](structure/good/domain/control.js) | 控制模块同时连接多数输入与输出 |
| `god_component` | [domain/control.js](structure/bad/domain/control.js#L1) | `1` | 命中 | [未触发](structure/good/domain/control.js) | 采集、渲染、落库、导出和告警耦在一起 |
| `fan_out_budget` | [domain/control.js](structure/bad/domain/control.js#L1) | `1` | 命中 | [未触发](structure/good/domain/control.js) | 直接依赖五个模块，允许最多三个 |
| `forbidden_dependency` | [domain/control.js](structure/bad/domain/control.js) | `device/radio.js` | 命中 | [未触发](structure/good/domain/control.js) | 领域层直接轮询设备 |
| `forbidden_dependency` | [domain/control.js](structure/bad/domain/control.js) | `store/db.js` | 命中 | [未触发](structure/good/domain/control.js) | 领域层直接落库 |
| `forbidden_dependency` | [domain/control.js](structure/bad/domain/control.js) | `store/audit.js` | 命中 | [未触发](structure/good/domain/control.js) | 领域层绑定审计存储 |
| `forbidden_dependency` | [ui/panel.js](structure/bad/ui/panel.js) | `store/db.js` | 命中 | [未触发](structure/good/ui/panel.js) | 界面绕过应用层读取存储 |
| `layer_violation` | [domain/control.js](structure/bad/domain/control.js) | `device/radio.js` | 命中 | [未触发](structure/good/domain/control.js) | 领域层访问设备 |
| `layer_violation` | [domain/control.js](structure/bad/domain/control.js) | `store/db.js` | 命中 | [未触发](structure/good/domain/control.js) | 领域层写数据库 |
| `layer_violation` | [domain/control.js](structure/bad/domain/control.js) | `store/audit.js` | 命中 | [未触发](structure/good/domain/control.js) | 领域层访问审计 |
| `layer_violation` | [domain/control.js](structure/bad/domain/control.js) | `ui/panel.js` | 命中 | [未触发](structure/good/domain/control.js) | 领域层反向渲染 |
| `layer_violation` | [ui/panel.js](structure/bad/ui/panel.js) | `domain/control.js` | 命中 | [未触发](structure/good/ui/panel.js) | 面板绕过应用层 |
| `layer_violation` | [ui/panel.js](structure/bad/ui/panel.js) | `store/db.js` | 命中 | [未触发](structure/good/ui/panel.js) | 面板直接读取数据库 |
| `layer_violation` | [ui/toolbar.js](structure/bad/ui/toolbar.js) | `domain/control.js` | 命中 | [未触发](structure/good/ui/toolbar.js) | 工具条直接触发采集 |
| `layer_cycle` | [model.json](structure/model.json) | `device>domain>device` | 命中 | [未触发](structure/model.json) | 设备与领域分组互相依赖，文件图上并无对应两节点环 |
| `layer_cycle` | [model.json](structure/model.json) | `domain>ui>domain` | 命中 | [未触发](structure/model.json) | 领域层与界面双向依赖 |
| `single_use_forwarder` | [adapter.c](abstraction/bad/adapter.c#L5) | `5` | 命中 | [未触发](abstraction/good/adapter.c) | 提供者没有额外职责 |
| `single_use_forwarder` | [adapter.c](abstraction/bad/adapter.c#L9) | `9` | 命中 | [未触发](abstraction/good/adapter.c) | 门面没有屏蔽多种实现 |
| `single_use_forwarder` | [adapter.c](abstraction/bad/adapter.c#L13) | `13` | 命中 | [未触发](abstraction/good/adapter.c) | 代理没有权限、缓存或协议转换 |
| `delegation_chain_candidate` | [adapter.c](abstraction/bad/adapter.c) | `provider_proxy>provider_facade>invoke_provider>read_value` | 命中 | [未触发](abstraction/good/adapter.c) | 三次纯转发后才触及实际计算 |
| `unused_abstraction` | [reserve.ts](abstraction/bad/reserve.ts#L1) | `1` | 命中 | [未触发](abstraction/good/reserve.ts) | 预留的副本分片逻辑未被使用 |
| `resource_exit_candidate` | [async.c](lifetime/bad/async.c) | `work:id:7:8` | 命中 | [未触发](lifetime/good/async.c) | 失败返回未停止定时器 |
| `resource_exit_candidate` | [async.c](lifetime/bad/async.c) | `attach:token:13:14` | 命中 | [未触发](lifetime/good/async.c) | 取消订阅路径未注销回调 |
| `resource_exit_candidate` | [handles.c](lifetime/bad/handles.c) | `cancel:buf:9:10` | 命中 | [未触发](lifetime/good/handles.c) | 取消后既没有释放也没有转移所有权 |
| `reacquire_candidate` | [handles.c](lifetime/bad/handles.c) | `replace:first:15:16` | 命中 | [未触发](lifetime/good/handles.c) | 重新申请覆盖旧指针 |
| `use_after_release_candidate` | [handles.c](lifetime/bad/handles.c) | `replay:item:21:24` | 命中 | [未触发](lifetime/good/handles.c) | 释放后通过别名继续使用 |
| `double_release_candidate` | [handles.c](lifetime/bad/handles.c) | `reset:page:28:30` | 命中 | [未触发](lifetime/good/handles.c) | 同一缓冲区释放两次 |
| `possibly_uninitialized` | [handles.c](lifetime/bad/handles.c) | `translate:offset:34:36` | 命中 | [未触发](lifetime/good/handles.c) | 未命中路径返回未初始化偏移 |
| `ignored_result_candidate` | [handles.c](lifetime/bad/handles.c) | `start:InitChannel:40:40` | 命中 | [未触发](lifetime/good/handles.c) | 忽略明确要求检查的初始化状态 |
| `release_mismatch` | [codec.cpp](lifetime/bad/codec.cpp) | `decode:frames:2:3` | 命中 | [未触发](lifetime/good/codec.cpp) | 数组分配与标量释放不配对 |
| `blocking_under_lock` | [queue.c](lifetime/bad/queue.c) | `pump:jobs:6:8` | 命中 | [未触发](lifetime/good/queue.c) | 持任务锁等待结果 |
| `blocking_under_lock` | [queue.c](lifetime/bad/queue.c) | `pump:ports:7:8` | 命中 | [未触发](lifetime/good/queue.c) | 持端口锁等待结果 |
| `lock_order_candidate` | [queue.c](lifetime/bad/queue.c) | `drain:jobs:pump@7:15` | 命中 | [未触发](lifetime/good/queue.c) | 两个入口以相反顺序获取锁 |
| `overwritten_assignment` | [names.py](limits/bad/names.py#L2) | `2` | 命中 | [未触发](limits/good/names.py) | 属性名和局部变量同名，属性读取并未使用旧局部值 |
| `overwritten_assignment` | [command.java](limits/bad/command.java#L3) | `3` | 命中 | [未触发](limits/good/command.java) | 未初始化声明与带初值的声明需要区别 |
| `unused_abstraction` | [callback.py](limits/bad/callback.py#L1) | `1` | 命中 | [未触发](limits/good/callback.py) | 注册到 map 的回调只被当作参数传递 |
| `unused_abstraction` | [record.c](limits/bad/record.c#L9) | `9` | 命中 | [未触发](limits/good/record.c) | 只有一行的私有死代码 |
| `resource_exit_candidate` | [record.c](limits/bad/record.c) | `open_record:record:4:5` | 命中 | [未触发](limits/good/record.c) | 修复版通过跨函数释放封装清理 |
| `resource_exit_candidate` | [inline.c](limits/bad/inline.c) | `copy_row:p:3:3` | 命中 | [未触发](limits/good/inline.c) | 申请、退出、释放写在同一行 |
| `feature_envy` | [envy.go](limits/bad/envy.go#L6) | `6` | 命中 | [未触发](limits/good/envy.go) | 方法使用 Go 接收者 i，主要操作另一对象的数据 |
| `single_use_forwarder` | [bridge.c](limits/bad/bridge.c#L3) | `3` | 命中 | [未触发](limits/good/bridge.c) | 多次调用的薄转发与必要的旧接口参数适配 |
| `data_clumps` | [clumps.ts](limits/bad/clumps.ts#L1) | `1` | 命中 | [未触发](limits/good/clumps.ts) | 同一组三个参数的顺序在多个函数间改变 |

## 需要结合上下文判断的对照

已由分析器读取并核对两个源码锚点。结构信号按规则和行号校验，修正文件须无同规则告警。业务结论需要人工确认。

| 编号 | 类别 | 缺陷位置 | 对照位置 | 结构信号 | 人工检查依据 |
|---|---|---|---|---|---|
| N01 | 可读性 | [values.py:4](context/bad/values.py#L4) | [values.py:6](context/good/values.py#L6) | — | 命名不表意，时间差的单位和方向应明确 |
| N02 | 可读性 | [values.py:29](context/bad/values.py#L29) | [values.py:37](context/good/values.py#L37) | — | 魔法值，费率与税区应可被独立说明和修改 |
| N03 | 可读性 | [values.py:13](context/bad/values.py#L13) | [values.py:18](context/good/values.py#L18) | — | 布尔开关组合隐藏行为，调用者应能表达发送策略 |
| N04 | 可读性 | [values.py:43](context/bad/values.py#L43) | [values.py:55](context/good/values.py#L55) | — | 过滤汇总引入无用临时列表，读数流只允许遍历一次 |
| N05 | 可读性 | [values.py:61](context/bad/values.py#L61) | [values.py:67](context/good/values.py#L67) | — | 同一变量先表示金额后表示文本，保持数值到格式化边界 |
| N06 | 可读性 | [legacy.c:3](context/bad/legacy.c#L3) | [legacy.c:4](context/good/legacy.c#L4) | — | 三重嵌套包裹单一成功路径，先排除非法值 |
| N07 | 可读性 | [legacy.c:37](context/bad/legacy.c#L37) | [legacy.c:22](context/good/legacy.c#L22) | — | 错误哨兵与整数结果混在同一返回通道 |
| N08 | 可读性 | [topology.py:37](context/bad/topology.py#L37) | [topology.py:34](context/good/topology.py#L34) | — | 两个分支行为完全相同，先统一准入条件 |
| V01 | 数据与副作用 | [values.py:8](context/bad/values.py#L8) | [values.py:14](context/good/values.py#L14) | [global_binding](context/bad/values.py#L9) | 全局模式在并行请求间泄漏，设置应属于会话 |
| V02 | 数据与副作用 | [values.py:20](context/bad/values.py#L20) | [values.py:22](context/good/values.py#L22) | [mutable_default](context/bad/values.py#L20) | 可变默认列表使不同调用共享历史 |
| V03 | 数据与副作用 | [values.py:33](context/bad/values.py#L33) | [values.py:42](context/good/values.py#L42) | — | 基本类型偏执，金额与币种不可拆分传递 |
| V04 | 数据与副作用 | [values.py:38](context/bad/values.py#L38) | [values.py:51](context/good/values.py#L51) | — | 查询会删除购物车项目，计数操作不得修改对象 |
| V05 | 数据与副作用 | [values.py:56](context/bad/values.py#L56) | [values.py:63](context/good/values.py#L63) | — | 调用者保留原偏好，嵌套字典不应被原地修改 |
| V06 | 数据与副作用 | [types.ts:1](context/bad/types.ts#L1) | [types.ts:1](context/good/types.ts#L1) | — | 临时字段只用于下一次打印，未准备或重复调用会复用旧状态 |
| V07 | 数据与副作用 | [types.ts:7](context/bad/types.ts#L7) | [types.ts:5](context/good/types.ts#L5) | — | 贫血数据类，提款约束由外部代码维护且余额可任意写 |
| V08 | 数据与副作用 | [legacy.c:21](context/bad/legacy.c#L21) | [legacy.c:11](context/good/legacy.c#L11) | — | 隐式上下文依赖，两个设备实例不能共享单个活动端口 |
| V09 | 数据与副作用 | [service.js:47](context/bad/service.js#L47) | [service.js:49](context/good/service.js#L49) | — | 快照泄漏内部可变引用，调用者可能破坏缓存 |
| O01 | 对象关系 | [values.py:25](context/bad/values.py#L25) | [values.py:26](context/good/values.py#L26) | [message_chain](context/bad/values.py#L26) | 消息链穿透合同和账户内部结构 |
| O02 | 对象关系 | [values.py:51](context/bad/values.py#L51) | [values.py:59](context/good/values.py#L59) | — | 过度亲密，调用方直接改缓存私有索引和大小 |
| O03 | 对象关系 | [types.ts:18](context/bad/types.ts#L18) | [types.ts:14](context/good/types.ts#L14) | — | 拒绝继承，父类允许写入而子类总抛异常 |
| O04 | 对象关系 | [types.ts:23](context/bad/types.ts#L23) | [types.ts:20](context/good/types.ts#L20) | — | 语义相同的替代实现使用不兼容接口 |
| O05 | 对象关系 | [types.ts:25](context/bad/types.ts#L25) | [types.ts:22](context/good/types.ts#L22) | [throwing_implementation](context/bad/types.ts#L30) | 胖接口强迫只读设备实现不支持的维护操作 |
| O06 | 对象关系 | [types.ts:38](context/bad/types.ts#L38) | [types.ts:30](context/good/types.ts#L30) | — | 面积与周长重复按类型分派，新增形状要同步修改 |
| O07 | 对象关系 | [types.ts:55](context/bad/types.ts#L55) | [types.ts:45](context/good/types.ts#L45) | — | 平行继承体系，设备每增加一型都需新增空打印机子类 |
| O08 | 对象关系 | [types.ts:62](context/bad/types.ts#L62) | [types.ts:47](context/good/types.ts#L47) | [empty_inheritance](context/bad/types.ts#L62) | 深继承链上的中间层没有状态或行为 |
| O09 | 对象关系 | [lifecycle.cpp:13](context/bad/lifecycle.cpp#L13) | [lifecycle.cpp:13](context/good/lifecycle.cpp#L13) | — | 对外返回可写容器引用使封装失效 |
| O10 | 对象关系 | [lifecycle.cpp:28](context/bad/lifecycle.cpp#L28) | [lifecycle.cpp:32](context/good/lifecycle.cpp#L32) | — | 合同允许通过基类指针销毁派生对象，基类缺少虚析构 |
| D01 | 过度设计 | [composition.java:1](context/bad/composition.java#L1) | [composition.java:1](context/good/composition.java#L1) | — | 单一恒等策略没有替换、隔离或测试需求 |
| D02 | 过度设计 | [composition.java:8](context/bad/composition.java#L8) | [composition.java:1](context/good/composition.java#L1) | [construction_proxy](context/bad/composition.java#L8) | 工厂的提供者又创建工厂，只能产生一个无状态对象 |
| D03 | 过度设计 | [composition.java:12](context/bad/composition.java#L12) | [composition.java:4](context/good/composition.java#L4) | — | 只有一个必填整数也使用多步建造器 |
| D04 | 过度设计 | [composition.java:19](context/bad/composition.java#L19) | [composition.java:6](context/good/composition.java#L6) | [unused_type_parameters](context/bad/composition.java#L19) | 缓存映射会话三个类型参数不参与任何契约 |
| D05 | 过度设计 | [composition.java:23](context/bad/composition.java#L23) | [composition.java:10](context/good/composition.java#L10) | — | 尚未批准分片和多云需求却先增加选项 |
| D06 | 过度设计 | [composition.java:29](context/bad/composition.java#L29) | [composition.java:12](context/good/composition.java#L12) | — | 单一同步按钮回调绕道事件总线，无多订阅者 |
| D07 | 过度设计 | [composition.java:46](context/bad/composition.java#L46) | [composition.java:24](context/good/composition.java#L24) | [mutable_singleton](context/bad/composition.java#L46) | 可变全局单例代替可注入时钟 |
| D08 | 过度设计 | [composition.java:51](context/bad/composition.java#L51) | [composition.java:28](context/good/composition.java#L28) | [identity_hooks](context/bad/composition.java#L56) | 模板方法前后钩子都是恒等变换 |
| D09 | 过度设计 | [types.ts:36](context/bad/types.ts#L36) | [types.ts:28](context/good/types.ts#L28) | [primitive_shell](context/bad/types.ts#L36) | 惰性类只包一个字符串，没有验证或身份语义 |
| D10 | 过度设计 | [evolution.go:49](context/bad/evolution.go#L49) | [evolution.go:22](context/good/evolution.go#L22) | — | 中间人只转发保存请求，无协议适配或权限边界 |
| D11 | 过度设计 | [evolution.go:54](context/bad/evolution.go#L54) | [evolution.go:25](context/good/evolution.go#L25) | — | 单字段值对象引入无策略工厂 |
| D12 | 过度设计 | [evolution.go:39](context/bad/evolution.go#L39) | [evolution.go:19](context/good/evolution.go#L19) | — | 推测性通用化，未支持的未来模式占用运行分支 |
| D13 | 过度设计 | [allocation.rs:29](context/bad/allocation.rs#L29) | [allocation.rs:22](context/good/allocation.rs#L22) | — | 为单一恒等操作引入泛型流水线及恒等实现 |
| A01 | 架构腐化 | [composition.java:39](context/bad/composition.java#L39) | [composition.java:18](context/good/composition.java#L18) | — | 字符串服务定位器隐藏依赖和类型错误 |
| A02 | 架构腐化 | [service.js:6](context/bad/service.js#L6) | [service.js:6](context/good/service.js#L6) | [serial_calls](context/bad/service.js#L6) | 分布式单体，读取一次账单要依赖三个远程服务同时可用 |
| A03 | 架构腐化 | [service.js:12](context/bad/service.js#L12) | [service.js:10](context/good/service.js#L10) | [dual_write](context/bad/service.js#L12) | 数据库和消息总线双写，中间失败可能使取消事件丢失 |
| A04 | 架构腐化 | [service.js:17](context/bad/service.js#L17) | [service.js:17](context/good/service.js#L17) | — | 跨服务写私有表，绕过身份服务契约 |
| A05 | 架构腐化 | [service.js:36](context/bad/service.js#L36) | [service.js:41](context/good/service.js#L41) | — | 事件至少一次交付，重复消费会重复计费 |
| A06 | 架构腐化 | [topology.py:6](context/bad/topology.py#L6) | [topology.py:5](context/good/topology.py#L5) | — | 预留库存后扣款失败，缺少补偿边界；对照假定工作流契约负责补偿 |
| A07 | 架构腐化 | [topology.py:12](context/bad/topology.py#L12) | [topology.py:9](context/good/topology.py#L9) | — | 公开整个内部字典，私有字段变更泄漏给消费者 |
| A08 | 架构腐化 | [topology.py:16](context/bad/topology.py#L16) | [topology.py:13](context/good/topology.py#L13) | — | 滚动升级先删除旧列，旧版本读取失败；对照为扩展和回填阶段 |
| A09 | 架构腐化 | [topology.py:25](context/bad/topology.py#L25) | [topology.py:22](context/good/topology.py#L22) | — | 处理更新事件又发布同名事件，会形成消息反馈环 |
| A10 | 架构腐化 | [topology.py:29](context/bad/topology.py#L29) | [topology.py:26](context/good/topology.py#L26) | — | 展示层穿透仓储直接读取持久化缓存 |
| A11 | 架构腐化 | [topology.py:33](context/bad/topology.py#L33) | [topology.py:30](context/good/topology.py#L30) | — | 动态按字符串定位类型，依赖图无法直接还原运行时组件 |
| A12 | 架构腐化 | [evolution.go:3](context/bad/evolution.go#L3) | [evolution.go:6](context/good/evolution.go#L6) | — | 发散式变化风险：展示、费率和存储三种变化原因；需历史提交确认 |
| A13 | 架构腐化 | [evolution.go:16](context/bad/evolution.go#L16) | [evolution.go:10](context/good/evolution.go#L10) | — | 霰弹式修改风险：新增任务类型需同时更改协议、超时、队列；需变更记录确认 |
| A14 | 架构腐化 | [evolution.go:29](context/bad/evolution.go#L29) | [evolution.go:16](context/good/evolution.go#L16) | — | 时间耦合，调用方必须先初始化再发送 |
| A15 | 架构腐化 | [service.js:40](context/bad/service.js#L40) | [service.js:45](context/good/service.js#L45) | — | 同一业务规则分散到路由和价格两个入口 |
| A16 | 架构腐化 | [topology.py:1](context/bad/topology.py#L1) | [topology.py:1](context/good/topology.py#L1) | — | 领域服务依赖通用容器，执行前无法得知真实依赖 |
| R01 | 可靠性 | [service.js:21](context/bad/service.js#L21) | [service.js:21](context/good/service.js#L21) | [retry_spin](context/bad/service.js#L21) | 无限重试且不区分永久错误，无退避 |
| R02 | 可靠性 | [service.js:28](context/bad/service.js#L28) | [service.js:31](context/good/service.js#L31) | [empty_catch](context/bad/service.js#L28) | 空异常处理吞掉加载失败 |
| R03 | 可靠性 | [service.js:51](context/bad/service.js#L51) | [service.js:53](context/good/service.js#L53) | [listener_lifetime](context/bad/service.js#L51) | 订阅无法注销，重复挂载积累回调 |
| R04 | 可靠性 | [topology.py:45](context/bad/topology.py#L45) | [topology.py:40](context/good/topology.py#L40) | — | 循环内弹出后立刻重新压回，无前进性 |
| R05 | 可靠性 | [allocation.rs:5](context/bad/allocation.rs#L5) | [allocation.rs:5](context/good/allocation.rs#L5) | — | 非法输入被当作有效端口零 |
| R06 | 可靠性 | [allocation.rs:9](context/bad/allocation.rs#L9) | [allocation.rs:9](context/good/allocation.rs#L9) | — | 报文长度超过 u16 时发生静默截断 |
| R07 | 可靠性 | [legacy.c:43](context/bad/legacy.c#L43) | [legacy.c:28](context/good/legacy.c#L28) | — | 格式化写失败依然返回成功 |
| R08 | 可靠性 | [legacy.c:32](context/bad/legacy.c#L32) | [legacy.c:20](context/good/legacy.c#L20) | — | 两次查询间可能有并发写入，检查与清空未原子化 |
| R09 | 可靠性 | [lifecycle.cpp:8](context/bad/lifecycle.cpp#L8) | [lifecycle.cpp:8](context/good/lifecycle.cpp#L8) | — | 延迟回调捕获裸 this，回调执行时对象可能已析构 |
| R10 | 可靠性 | [lifecycle.cpp:22](context/bad/lifecycle.cpp#L22) | [lifecycle.cpp:22](context/good/lifecycle.cpp#L22) | — | 持锁调用可重入的外部函数 |
| R11 | 可靠性 | [lifecycle.cpp:38](context/bad/lifecycle.cpp#L38) | [lifecycle.cpp:45](context/good/lifecycle.cpp#L45) | — | 配额检查和增加没有同步保护 |
| P01 | 性能 | [service.js:1](context/bad/service.js#L1) | [service.js:1](context/good/service.js#L1) | — | N+1 查询，接口支持按标识批量获取 |
| P02 | 性能 | [service.js:32](context/bad/service.js#L32) | [service.js:35](context/good/service.js#L35) | [unbounded_fanout](context/bad/service.js#L32) | 整批并发请求无上限，调用方不需要响应体 |
| P03 | 性能 | [service.js:55](context/bad/service.js#L55) | [service.js:58](context/good/service.js#L58) | [nested_lookup](context/bad/service.js#L55) | 每个订单全表查找，商品标识唯一时可预建索引 |
| P04 | 性能 | [allocation.rs:1](context/bad/allocation.rs#L1) | [allocation.rs:1](context/good/allocation.rs#L1) | — | 获取单个元素前复制整个切片 |
| P05 | 性能 | [allocation.rs:13](context/bad/allocation.rs#L13) | [allocation.rs:13](context/good/allocation.rs#L13) | — | 循环内线性查重，输入规模大时呈平方增长 |
| P06 | 性能 | [allocation.rs:23](context/bad/allocation.rs#L23) | [allocation.rs:18](context/good/allocation.rs#L18) | — | 连续分配并复制中间字符串 |
| T01 | 测试质量 | [quality.py:10](context/bad/quality.py#L10) | [quality.py:7](context/good/quality.py#L7) | — | 依赖其他测试先写共享数据 |
| T02 | 测试质量 | [quality.py:14](context/bad/quality.py#L14) | [quality.py:12](context/good/quality.py#L12) | — | 用固定睡眠替代明确完成信号 |
| T03 | 测试质量 | [quality.py:20](context/bad/quality.py#L20) | [quality.py:17](context/good/quality.py#L17) | — | 缺少结果断言，错误数量也能通过 |
| T04 | 测试质量 | [quality.py:24](context/bad/quality.py#L24) | [quality.py:21](context/good/quality.py#L21) | — | 用被测方法自身计算预期，固定九折应独立断言 |
| T05 | 测试质量 | [quality.py:28](context/bad/quality.py#L28) | [quality.py:25](context/good/quality.py#L25) | — | 依赖真实时钟导致整分钟偶发失败 |
| T06 | 测试质量 | [quality.py:32](context/bad/quality.py#L32) | [quality.py:30](context/good/quality.py#L30) | — | 测试写入共享数据库后未清理 |
| T07 | 测试质量 | [quality.py:37](context/bad/quality.py#L37) | [quality.py:36](context/good/quality.py#L36) | — | 多个无诊断的真值断言混合了内容和投递行为 |
| T08 | 测试质量 | [quality.py:44](context/bad/quality.py#L44) | [quality.py:44](context/good/quality.py#L44) | — | 吞掉任意异常且未抛异常也通过 |
| A17 | 架构腐化 | [extensions.ts:3](context/bad/extensions.ts#L3) | [extensions.ts:3](context/good/extensions.ts#L3) | — | 插件扩展需要修改中央分支和签名，插件按声明标识注册即可 |
| A18 | 架构腐化 | [extensions.ts:13](context/bad/extensions.ts#L13) | [extensions.ts:12](context/good/extensions.ts#L12) | — | 仓储抽象泄漏 SQL 和未定型结果，违反业务端口边界 |
| A19 | 架构腐化 | [extensions.ts:38](context/bad/extensions.ts#L38) | [extensions.ts:36](context/good/extensions.ts#L36) | — | 同一版本号由配置和运行状态分别维护，允许视图分歧 |
| A20 | 架构腐化 | [boundaries.py:20](context/bad/boundaries.py#L20) | [boundaries.py:18](context/good/boundaries.py#L18) | — | 同步计费伪装为广播后读取全局最后响应，不能关联并发请求 |
| A21 | 架构腐化 | [boundaries.py:46](context/bad/boundaries.py#L46) | [boundaries.py:34](context/good/boundaries.py#L34) | — | 领域模块自己选择部署地址与数据库实现，依赖倒置失效 |
| A22 | 架构腐化 | [boundaries.py:36](context/bad/boundaries.py#L36) | [boundaries.py:30](context/good/boundaries.py#L30) | — | 业务调用者实现了缓存协议，缓存策略应由数据源适配层统一维护 |
| A23 | 架构腐化 | [boundaries.py:51](context/bad/boundaries.py#L51) | [boundaries.py:38](context/good/boundaries.py#L38) | — | 外部调用方复制控制器私有启动时序，发送前应由控制器确保就绪 |
| D14 | 过度设计 | [extensions.ts:9](context/bad/extensions.ts#L9) | [extensions.ts:10](context/good/extensions.ts#L10) | [identical_branches](context/bad/extensions.ts#L9) | 偶然相同的换算常数被强行统一，货币和采样率将独立变化 |
| D15 | 过度设计 | [extensions.ts:17](context/bad/extensions.ts#L17) | [extensions.ts:16](context/good/extensions.ts#L16) | — | 当前只需数值归一化却引入无类型动态处理器链 |
| D16 | 过度设计 | [extensions.ts:24](context/bad/extensions.ts#L24) | [extensions.ts:21](context/good/extensions.ts#L21) | — | 预留未消费的单位和通道参数，未形成兼容性承诺 |
| D17 | 过度设计 | [boundaries.py:16](context/bad/boundaries.py#L16) | [boundaries.py:14](context/good/boundaries.py#L14) | — | 过宽依赖，为输出地区把整个站点对象交给序列化器 |
| O11 | 对象关系 | [boundaries.py:1](context/bad/boundaries.py#L1) | [boundaries.py:1](context/good/boundaries.py#L1) | — | 不完整的库接口，多个调用者都在自行适配分页协议 |
| O12 | 对象关系 | [boundaries.py:25](context/bad/boundaries.py#L25) | [boundaries.py:22](context/good/boundaries.py#L22) | — | 框架已支持人民币，单独拼装绕开既有格式化规范 |
| V10 | 数据与副作用 | [extensions.ts:28](context/bad/extensions.ts#L28) | [extensions.ts:23](context/good/extensions.ts#L23) | — | 可选字段混用允许非法状态，应按操作类型约束必填字段 |
| V11 | 数据与副作用 | [extensions.ts:42](context/bad/extensions.ts#L42) | [extensions.ts:41](context/good/extensions.ts#L41) | — | 互斥运行模式用三个布尔值表示，配置冲突被静默覆盖 |
| N09 | 可读性 | [extensions.ts:48](context/bad/extensions.ts#L48) | [extensions.ts:43](context/good/extensions.ts#L43) | — | 位标记业务含义不可见，应使用命名掩码 |
| R12 | 可靠性 | [extensions.ts:34](context/bad/extensions.ts#L34) | [extensions.ts:27](context/good/extensions.ts#L27) | [unchecked_json_cast](context/bad/extensions.ts#L34) | 只做静态类型断言，缺少输入的运行时结构验证 |
| R13 | 可靠性 | [boundaries.py:31](context/bad/boundaries.py#L31) | [boundaries.py:26](context/good/boundaries.py#L26) | — | 协议要求对端确认，调用方把写入完成当作送达 |
| R14 | 可靠性 | [boundaries.py:62](context/bad/boundaries.py#L62) | [boundaries.py:46](context/good/boundaries.py#L46) | — | 探测参数为毫秒、等待参数为秒，两处本意均为五秒 |
