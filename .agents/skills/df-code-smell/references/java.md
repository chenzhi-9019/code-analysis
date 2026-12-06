# Java 代码规范与安全

## 规范

- 命名：类 `PascalCase`、方法与变量 `camelCase`、常量 `UPPER_SNAKE`
- 不可变优先：字段 `final`，能 `record` 就用 `record`
- 公共 API 明确可否为 `null`，或用 `Optional` 表达「可能没有」（只在返回值用）
- 受检异常只用于调用方真能处理的场景；不抛过宽类型
- 资源用 `try-with-resources`
- 对外返回不可变视图（`List.copyOf`）
- 日志用参数化占位符，异常带上下文

## 安全

- **SQL 注入**：只用 `PreparedStatement`，禁止字符串拼 SQL
- **反序列化**：不反序列化不可信输入；禁用 `ObjectInputStream` 处理外部数据
- **XXE**：解析 XML 时关闭外部实体
- **路径穿越**：拼接路径前规范化并校验前缀
- **日志注入**：用户输入进日志前去掉换行
- **敏感信息**：密码、令牌不进日志与异常消息

## 坏味道

| 坏味道 | 识别信号 | 改法 |
|---|---|---|
| 上帝类 | 上千行、几十个方法 | 按职责拆 |
| `null` 传递成链 | 多层 `if (x != null)` | 入口校验 + 空对象 |
| 吞异常 | `catch (Exception e) {}` | 处理或转换后重抛 |
| 静态可变状态 | `static` 集合被到处改 | 收敛为注入实例 |
| N+1 查询 | 循环里调 repository | 批量查询 |
| `equals`/`hashCode` 不同步 | 只重写一个 | 一起重写或用 `record` |
