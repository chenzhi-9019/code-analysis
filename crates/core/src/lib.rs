//! code-analy 的核心层：结构事实、度量、规则、克隆与依赖图。
//!
//! 本 crate 不感知任何具体语言，也不依赖 `tree-sitter`；
//! 语言相关实现全部位于 `code-analy-lang`。

pub mod clones;
pub mod facts;
pub mod graph;
pub mod metrics;
pub mod report;
pub mod rules;
pub mod scan;
pub mod settings;
pub mod symbols;

pub use report::{Confidence, Evidence, Finding, Location, Report, Severity, Summary};
pub use settings::{RuleThreshold, Settings};

/// 编译期包版本，与 Cargo.toml 保持同步（不再手写版本号）。
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub mod review;
