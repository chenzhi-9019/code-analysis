# Rust 代码规范与安全

## 规范

- `cargo fmt` + `cargo clippy -- -D warnings` 必须过
- 错误类型实现 `std::error::Error`；库用 `thiserror`，应用用 `anyhow`
- 能用 `&` 就不 `clone()`；生命周期能省略就不写
- 公共 API 加文档注释，说明 panic 条件与错误返回
- 可变借用尽量短；不为了过借用检查而滥 `Rc<RefCell<_>>`
- 常量与配置集中；不用魔法数

## 安全

- **unsafe**：每处写明「为什么安全」；优先用安全封装
- **panic**：库代码不 panic；索引用 `get`
- **整数**：release 模式溢出会回绕，敏感计算用 `checked_*`
- **依赖**：定期 `cargo audit`；避免无维护的 crate
- **反序列化**：不可信输入用 `serde` 的校验，不用 `bincode` 读外部数据
- **命令**：`Command` 传参数，不经 shell

## 坏味道

| 坏味道 | 识别信号 | 改法 |
|---|---|---|
| 过度 `clone` | 到处 `.clone()` | 改借用或 `Cow` |
| 巨函数 | 100 行以上 | 拆分 |
| `unwrap` 满天飞 | 生产路径 `unwrap()` | 换成 `? ` 或显式处理 |
| 类型套娃 | `Option<Result<Vec<Box<T>>>>` | 抽新类型 |
| 隐藏的全局状态 | `static mut` | 用 `OnceLock` 或注入 |
