# 1.0.4 静态审查指南

扫描器不调用模型、不运行待分析代码。默认保留 v3 格式和旧规则行为。CLI 可独立使用。跨版本比较、路径分析和编译器提取使用源码中的 Python 3.10+ 脚本。示例从仓库根目录运行，先将 code-analy 放入 PATH 或指定 --binary。

## 结构与设计

```bash
code-analy --dir . --review --flow > facts.json
code-analy --dir . --policy scripts/review/policy.json --focus crates/core > scoped.json
python scripts/review/index.py --dir . --base HEAD --history 100 --model scripts/review/example.json > index.json
python scripts/review/index.py --index index.json --query crates/core/src/review.rs --depth 2
```

--focus 可重复，匹配相对文件或目录。它只筛选告警主位置和对应严重度门禁，事实与完整性仍针对整个目录。不得用它限制读取权限。跨文件重复簇首位置在范围外时可能不显示。--policy 启用扩展规则。forbidden 为禁止依赖的路径对，max_fan_out 限制直接扇出，boundaries 排除需要保留的适配层。模块位置取文件首行，引用边来自已解析导入或包含。

1. 先按业务变化原因划分模块。用模型 layers 的 paths 和 allow 记录每层可访问的组，路径取最长匹配，未命中按首个路径分量分组。没有显式分组的文件不推断禁止关系。
2. 查看 architecture.edges 与 layer_cycle。循环优先通过移动共同数据定义、将编排上移消除。仅在存在多种实现、独立部署、隔离外部副作用或实际测试接缝时提取接口。
3. 对 single_use_forwarder 和 delegation_chain_candidate 逐层检查参数转换、错误映射、兼容要求与所有权。只有删除后不转移复杂度、不扩大调用者依赖时才建议合并。preserve 保护模型中的组。单实现或单调用本身不足以判定过度设计。
4. 对比 delta.new_dependencies 和 impact，确认新增扩展点能局部替换。若每次新增类型仍要改多个无关模块，核对共同变更证据，再决定是否集中分派逻辑。扇出预算按项目基线设置，不以接口数量评价质量。

## 证据和盲区

- --base 要求 Git 根目录，对比指定提交与当前磁盘快照（含未跟踪源码）。临时目录只还原普通 Git blob，忽略子模块和符号链接。历史提交适合可信本地仓库，逐文件提取可能较慢。--history 至少五次变更且共同变更比例达 80% 时提示关联候选。测试关联使用名称启发式。
- --index 复用本地静态快照，不验证新鲜度。文件 SHA-256 基于解码后的文本行；重载、重命名、同名符号和多行签名可能使匹配失准。固定位置摘要变化可能导致候选被视为新增。查询支持限定名、文件和索引键。索引含源码片段，只存入可信位置。
- paths 提供有界函数内 CFG 证据，含未初始化候选、释放后使用、重复释放、分配释放不匹配、锁顺序和持锁阻塞。使用 AST 调用点与源行模式、简单别名和单语句释放摘要。模型 resources 表达获取/释放对，transfers 按首实参转移，must_check 标记需检查结果的调用，state_variables 导出赋值位置。每函数最多 4096 状态，路径最多 256 步，截断见 coverage.budget_exhausted。
- 同行多语句、异常边、宏、条件分配、别名覆盖、泛型、异步回调、智能指针、隐式析构和跨线程时序未完整建模。锁顺序只是候选。状态赋值不能证明协议合规。忽略的调用、未解析边及基线不完整时不能断言无缺陷或已修复。
- 可选 --libclang /绝对路径/libclang.so 与重复 --include 目录需要匹配的 clang Python 绑定。提取声明、继承、类型、构造析构和引用 USR，检查 compiler 中每个翻译单元的 diagnostics。默认独立分析文件，不重放编译数据库，不等同于真实构建。只使用可信的本机动态库。
- 原生 --review 扩展检查只输出候选。独立 Python 索引格式 index_version=1，路径及设计候选不改变原生退出码。检查 summary.incomplete、coverage 和基线覆盖。

## 回归

```bash
cargo test --workspace --locked
cargo build --release --locked
python scripts/matrix.py target/release/code-analy
python scripts/review/test_review.py
```

Windows 指定 .exe，专项测试可设置 CODE_ANALY。矩阵支持在二进制参数后指定语言子集。每语言 10 种参数数目 × 5 × 5 种操作符 × 5 种流程结构 × 20 组值和条件。每种语言校验 25,000 个不同源码摘要、参数数目、复杂度和参数告警、CFG 入口与边界，另有 10 个含入口与实现的独立小工程，检查模块与调用。总计 200,080 个生成场景。只验证扫描行为，不编译执行样本，不代表真实缺陷准确率。专项测试单独检查图、误报豁免、Git 对比和生命周期。
