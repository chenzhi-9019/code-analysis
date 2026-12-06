//! 结构事实（IR）：语言无关的函数、类型、模块与引用。
//!
//! 任何语言差异都不得泄漏到这里；`code-analy-lang` 只负责把 AST 翻译成本模块的类型。

use serde::{Deserialize, Serialize};

/// 支持的八种语言。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    C,
    Cpp,
    Python,
    Java,
    Rust,
    Go,
    Js,
    Ts,
}

impl Lang {
    /// 稳定的字符串标识，用于 JSON 输出与排序。
    pub fn as_str(self) -> &'static str {
        match self {
            Lang::C => "c",
            Lang::Cpp => "cpp",
            Lang::Python => "python",
            Lang::Java => "java",
            Lang::Rust => "rust",
            Lang::Go => "go",
            Lang::Js => "js",
            Lang::Ts => "ts",
        }
    }

    /// 八种语言的全集，顺序固定。
    pub fn all() -> &'static [Lang] {
        &[
            Lang::C,
            Lang::Cpp,
            Lang::Python,
            Lang::Java,
            Lang::Rust,
            Lang::Go,
            Lang::Js,
            Lang::Ts,
        ]
    }
}

/// 一个函数（或方法）的结构事实。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Func {
    pub file: String,
    pub name: String,
    pub start: usize,
    pub end: usize,
    pub params: u32,
    pub branches: u32,
    pub cog_complexity: u32,
    pub tokens: u32,
    pub token_bag: Vec<String>,
    /// 是否定义在 trait impl 里（当前只有 Rust extractor 填值）。
    #[serde(default)]
    pub in_trait_impl: bool,
    /// 是否对外可见（当前只有 Rust extractor 填值）。
    #[serde(default)]
    pub is_public: bool,
    /// 是否属于测试代码（测试模块/测试文件；各语言按自己的惯例判定）。
    #[serde(default)]
    pub in_test_module: bool,
    /// 访问自身字段（`self.x`/`this.x`）的次数。
    #[serde(default)]
    pub self_field_access: u32,
    /// 访问他人字段（`other.x`/`obj.x`）的次数。
    #[serde(default)]
    pub other_field_access: u32,
}

impl Func {
    pub fn loc(&self) -> u32 {
        (self.end.saturating_sub(self.start) + 1) as u32
    }
}

/// 一个类型（struct/class/trait）的结构事实。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Type {
    pub file: String,
    pub name: String,
    pub start: usize,
    pub end: usize,
    pub methods: u32,
    pub fields: u32,
}

/// 一个模块（语言原生模块系统里的组件）。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Module {
    pub id: String,
    pub parent: Option<String>,
    pub loc: u32,
    pub fan_in: u32,
    pub fan_out: u32,
}

impl Module {
    /// Martin 的不稳定度 `I = Ce/(Ca+Ce)`，分母为 0 时按 0 处理。
    pub fn instability(&self) -> f64 {
        let total = self.fan_in as f64 + self.fan_out as f64;
        if total == 0.0 {
            0.0
        } else {
            self.fan_out as f64 / total
        }
    }
}

/// 一条引用：从某模块指向某模块的某个名字。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Refer {
    pub from_module: String,
    pub to_module: String,
    pub name: String,
    pub resolved: bool,
}

/// 一次扫描得到的全部结构事实。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Facts {
    pub funcs: Vec<Func>,
    pub tys: Vec<Type>,
    pub modules: Vec<Module>,
    pub refers: Vec<Refer>,
    pub calls: Vec<Call>,
}

/// 一个调用点：某文件里出现了对 `name` 的调用。
///
/// 这是「名字有没有被用到」的唯一可用信号——没有类型系统的前提下，
/// 只能回答「这个名字在本仓库里是否被调用过」，回答不了「调用的是哪个定义」。
#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Call {
    pub file: String,
    pub name: String,
}

impl Facts {
    /// 固定排序键：funcs 按 (file,start)，tys 按 (file,start)，modules 按 id，refers 按 (from,to,name)。
    /// 并行解析后必须调用，保证输出与线程数无关。
    pub fn sort_keys(&mut self) {
        self.funcs
            .sort_by(|a, b| (&a.file, a.start, &a.name).cmp(&(&b.file, b.start, &b.name)));
        self.tys
            .sort_by(|a, b| (&a.file, a.start, &a.name).cmp(&(&b.file, b.start, &b.name)));
        self.modules.sort_by(|a, b| a.id.cmp(&b.id));
        self.refers.sort_by(|a, b| {
            (&a.from_module, &a.to_module, &a.name).cmp(&(&b.from_module, &b.to_module, &b.name))
        });
        self.calls.sort();
        self.calls.dedup();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn instability_handles_isolated_module() {
        let m = Module {
            id: "a".into(),
            ..Default::default()
        };
        assert_eq!(m.instability(), 0.0);
    }

    #[test]
    fn instability_is_ce_over_total() {
        let m = Module {
            id: "a".into(),
            fan_in: 1,
            fan_out: 3,
            ..Default::default()
        };
        assert!((m.instability() - 0.75).abs() < f64::EPSILON);
    }

    #[test]
    fn sort_keys_makes_order_independent_of_input_order() {
        let mk = |file: &str, start: usize| Func {
            file: file.to_string(),
            start,
            ..Default::default()
        };
        let mut a = Facts {
            funcs: vec![mk("b.rs", 1), mk("a.rs", 9), mk("a.rs", 2)],
            ..Default::default()
        };
        let mut b = Facts {
            funcs: vec![mk("a.rs", 2), mk("b.rs", 1), mk("a.rs", 9)],
            ..Default::default()
        };
        a.sort_keys();
        b.sort_keys();
        assert_eq!(a, b);
        assert_eq!(a.funcs[0].file, "a.rs");
        assert_eq!(a.funcs[0].start, 2);
    }

    #[test]
    fn loc_is_inclusive() {
        let f = Func {
            start: 10,
            end: 19,
            ..Default::default()
        };
        assert_eq!(f.loc(), 10);
    }

    #[test]
    fn lang_all_covers_eight_languages() {
        assert_eq!(Lang::all().len(), 8);
        assert_eq!(Lang::all()[0].as_str(), "c");
        assert_eq!(Lang::all()[7].as_str(), "ts");
    }
}
