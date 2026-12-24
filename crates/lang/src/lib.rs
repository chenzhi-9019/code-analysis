//! code-analy 的语言层：tree-sitter 接入、extractor 与轻量符号表。
//!
//! 只有本 crate 允许 `use tree_sitter::*`；`code-analy-core` 保持语言无关。

pub mod extractor;
pub mod parser;
pub mod symbols;

/// 编译期包版本，与 Cargo.toml 保持同步（不再手写版本号）。
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
mod flow;
