# JavaScript 代码规范与安全

## 规范

- 用 `const` 优先，需要重赋值才 `let`，不用 `var`
- 比较用 `=== `/`!==`；不使用隐式类型转换
- 模块化：ESM `import`/`export`，不用全局脚本
- 异步统一 `async`/`await`，不混回调；错误用 `try/catch` 或 `.catch`
- 函数保持纯；副作用集中在边界层
- 不用 `==`、`with`、`eval`
- 命名：变量与函数 `camelCase`，类 `PascalCase`，常量 `UPPER_SNAKE`

## 安全

- **XSS**：不把用户输入塞进 `innerHTML`；用 `textContent` 或模板引擎转义
- **执行**：禁用 `eval`、`new Function`、`setTimeout(string)`
- **原型污染**：合并对象时过滤 `__proto__`/`constructor`/`prototype`
- **URL**：跳转前校验协议与白名单，防开放重定向
- **依赖**：锁版本，定期 `npm audit`
- **令牌**：不写进 localStorage 之外的日志；不硬编码密钥

## 坏味道

| 坏味道 | 识别信号 | 改法 |
|---|---|---|
| 回调地狱 | 三层以上嵌套回调 | 改 `async/await` |
| 隐式全局 | 未声明就赋值 | 开 strict 模式 |
| 重复的 fetch 封装 | 多处手写 try/catch 与解析 | 抽请求层 |
| 巨型组件/函数 | 200 行以上 | 按职责拆 |
| 魔术字符串 | 事件名、路由散落 | 收敛常量 |
