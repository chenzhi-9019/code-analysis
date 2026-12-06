# Python 代码规范与安全

## 规范

- 遵循 PEP 8：4 空格缩进、`snake_case`、类 `PascalCase`、常量 `UPPER_SNAKE`
- 公共函数写类型注解；复杂结构用 `dataclass` 或 `TypedDict`
- 路径用 `pathlib`，不用字符串拼 `/ `
- 上下文管理器管资源（`with`）
- 异常捕获具体类型；不用裸 `except:`
- 可变默认参数用 `None` 占位再在函数内建
- 模块级副作用（打开文件、发请求）挪进函数或 `if __name__ == "__main__"`

## 安全

- **执行**：禁用 `eval` / `exec` 处理外部输入
- **反序列化**：不用 `pickle` / `marshal` 读不可信数据；YAML 用 `safe_load`
- **命令**：`subprocess` 用列表参数，禁止 `shell=True` 加拼接
- **SQL**：参数化查询，禁止 f-string 拼 SQL
- **路径穿越**：`resolve()` 后校验是否仍在基目录内
- **依赖**：锁版本并定期跑 `pip-audit`

## 坏味道

| 坏味道 | 识别信号 | 改法 |
|---|---|---|
| 长函数 | 超过 60 行、多层缩进 | 按职责拆 |
| 裸 `except` | `except: pass` | 捕获具体异常并处理 |
| 可变默认参数 | `def f(x=[])` | 改成 `None` + 内部建 |
| 重复的字段组装 | 到处拼 dict | 抽 `dataclass` |
| 隐式全局 | 模块级可变状态 | 收敛到类或显式传参 |
