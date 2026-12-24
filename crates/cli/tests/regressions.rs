//! 通过 CLI 验证失败退出、解析缓存和不同语言之间的隔离。
use serde_json::{json, Value};
use std::{
    fs,
    path::PathBuf,
    process::Command,
    sync::atomic::{AtomicUsize, Ordering},
};

struct Project(PathBuf);
impl Project {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "code-analy-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&dir).unwrap();
        Self(dir)
    }
    fn write(&self, name: &str, content: impl AsRef<[u8]>) {
        let path = self.0.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }
    fn run(&self, args: &[&str], expected: i32) -> (Value, String) {
        let out = Command::new(env!("CARGO_BIN_EXE_code-analy"))
            .current_dir(&self.0)
            .args(["--dir", ".", "--worker-num", "2", "--dump-facts"])
            .args(args)
            .output()
            .unwrap();
        let log = String::from_utf8(out.stderr).unwrap();
        assert_eq!(out.status.code(), Some(expected), "{log}");
        (serde_json::from_slice(&out.stdout).unwrap(), log)
    }
}
impl Drop for Project {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn has(j: &Value, rule: &str) -> bool {
    j["findings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|item| item["rule_id"] == rule)
}
#[test]
fn coverage_gate_distinguishes_empty_partial_and_clean_scans() {
    let p = Project::new();
    assert_eq!(
        p.run(&["--fail-on-incomplete"], 2).0["summary"]["incomplete"],
        true
    );
    p.write("bad.py", "def broken(:\n");
    p.write("encoding.py", [0xff, 0xfe, 0xff]);
    let j = p.run(&["--fail-on", "high"], 2).0;
    assert_eq!(
        j["summary"]["failed_files"],
        json!({"bad.py":"parse_error","encoding.py":"read_error"})
    );
    assert_eq!(j, p.run(&[], 0).0);
    p.write("bad.py", "x = 1\n");
    p.write("encoding.py", "y = 2\n");
    assert_eq!(
        p.run(&["--fail-on", "high"], 0).0["summary"]["incomplete"],
        false
    );
}
#[test]
fn header_only_cycles_and_single_direction_includes_are_distinct() {
    let p = Project::new();
    p.write(
        "codec.cpp",
        "#include \"codec.h\"\nint codec(int n){return n;}\n",
    );
    p.write("codec.h", "#pragma once\nint codec(int);\n");
    let j = p.run(&["--fail-on", "high"], 0).0;
    assert_eq!(j["summary"]["modules"], 2);
    assert_eq!(j["summary"]["unresolved_refs"], 0);
    assert!(!has(&j, "cyclic_dependency"));
    p.write("codec.h", "#pragma once\n#include \"other.h\"\n");
    p.write("other.h", "#pragma once\n#include \"codec.h\"\n");
    assert!(has(
        &p.run(&["--fail-on", "high"], 1).0,
        "cyclic_dependency"
    ));
}
#[test]
fn compilation_database_is_data_and_respects_include_priority() {
    let p = Project::new();
    p.write("src/main.cpp", "#include <part.h>\n#include \"local.h\"\n");
    for f in [
        "include dir/part.h",
        "quote/part.h",
        "quote/local.h",
        "include dir/local.h",
    ] {
        p.write(f, "#pragma once\n");
    }
    let db = json!([{"directory":"..","file":"src/main.cpp","command":"c++ -I 'include dir' -iquote quote -c main.cpp"},
       {"directory":"..","file":"quote/local.h","arguments":["cc","-x","c-header","local.h"]}]);
    p.write("build/commands.json", db.to_string());
    let j = p.run(&["--compile-commands", "build/commands.json"], 0).0;
    let targets = j["facts"]["refers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["to_module"].as_str().unwrap())
        .collect::<Vec<_>>();
    assert!(
        targets.contains(&"include dir/part.h") && targets.contains(&"quote/local.h"),
        "{targets:?}"
    );
    assert_eq!(j["summary"]["files_by_language"]["c"], 1);
    assert_eq!(j["summary"]["skipped_dirs"], 1);
}
#[test]
fn dot_and_arrow_calls_point_to_the_same_definition() {
    let p = Project::new();
    p.write("a.cpp","struct A {int read_value(){\n return 1;\n }};\nint run(A *p, A& r){return p->read_value()+r.read_value();}\n");
    let j = p.run(&[], 0).0;
    let calls = j["facts"]["calls"].as_array().unwrap();
    assert_eq!(calls.len(), 2);
    assert_eq!(calls[0]["target"], "a.cpp:1:A::read_value");
    assert_eq!(calls[0]["target"], calls[1]["target"]);
    assert_eq!(calls[0]["argc"], 0);
    assert_eq!(calls[0]["receiver"], "p");
    assert!(!has(&j, "unused_abstraction"));
}
#[test]
fn aliases_preserve_import_and_graph_statistics() {
    let p = Project::new();
    p.write(
        "a.py",
        "from b import work as compute\ndef run():\n    return compute()\n",
    );
    p.write("b.py", "from a import run\ndef work():\n    return 1\n");
    p.write("b.go", "package b\nfunc Work() int {return 0}\n");
    let j = p.run(&[], 0).0;
    assert!(has(&j, "cyclic_dependency"));
    assert_eq!(j["summary"]["unresolved_refs"], 0);
    assert_eq!(j["facts"]["calls"][0]["target"], "b.py:2:work");
    for m in j["facts"]["modules"].as_array().unwrap() {
        let n = if m["id"] == "b.go" { 0 } else { 1 };
        assert_eq!(m["fan_in"], n);
        assert_eq!(m["fan_out"], n);
    }
}
#[test]
fn warm_cache_matches_cold_scan_and_recomputes_changed_files() {
    let p = Project::new();
    p.write("v.tsx", "export function Panel(){return <div/>}\n");
    p.write("f.py", "def sample():\n    return 2\n");
    let args = ["--cache-dir", ".cache"];
    let cold = p.run(&args, 0).0;
    assert_eq!(cold["summary"]["parse_errors"], 0);
    assert_eq!(cold["summary"]["funcs"], 2);
    let (warm, log) = p.run(&args, 0);
    assert_eq!(cold, warm);
    assert!(log.contains("cache hits: 2/2"));
    p.write("v.tsx", "export function Changed(){return <div/>}\n");
    let (changed, log) = p.run(&args, 0);
    assert!(log.contains("cache hits: 1/2"));
    assert_ne!(warm, changed);
    assert!(p
        .run(&["--flow", "--cache-dir", ".cache"], 0)
        .1
        .contains("cache hits: 0/2"));
}
#[test]
fn flow_tracks_two_reaching_definitions_and_excludes_dead_code() {
    let p = Project::new();
    p.write(
        "order.py",
        "def choose(flag):\n    x = 0\n    if flag:\n        x = 1\n    return x\n    x = 2\n",
    );
    let j = p.run(&["--flow"], 0).0;
    let blocks = j["facts"]["flows"][0]["blocks"].as_array().unwrap();
    let ret = blocks.iter().find(|b| b["line"] == 5).unwrap();
    assert_eq!(ret["successors"], json!([]));
    let mut defs = ret["reaching"]["x"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| {
            blocks[i.as_u64().unwrap() as usize]["line"]
                .as_u64()
                .unwrap()
        })
        .collect::<Vec<_>>();
    defs.sort();
    assert_eq!(defs, [2, 4]);
}
#[test]
fn git_history_counts_selected_files_and_pairs() {
    let p = Project::new();
    let git = |args: &[&str]| {
        let status = Command::new("git")
            .current_dir(&p.0)
            .args([
                "-c",
                "user.email=test@example.invalid",
                "-c",
                "user.name=Test",
                "-c",
                "commit.gpgsign=false",
            ])
            .args(args)
            .status()
            .unwrap();
        assert!(status.success());
    };
    git(&["init", "-q"]);
    p.write("x.py", "x = 1\n");
    p.write("a b.py", "y = 1\n");
    p.write("note.txt", "note\n");
    git(&["add", "."]);
    git(&["commit", "-qm", "initial"]);
    p.write("x.py", "x = 2\n");
    git(&["commit", "-qam", "update"]);
    let j = p.run(&["--git-history", "2"], 0).0;
    let h = &j["summary"]["history"];
    assert_eq!(h["commits"], 2);
    assert_eq!(h["changes"], json!({"x.py":2,"a b.py":1}));
    assert_eq!(h["cochanges"], json!([["a b.py", "x.py", 1]]));
}

#[test]
fn rust_workspace_imports_do_not_bind_to_an_unrelated_module() {
    let p = Project::new();
    p.write("one/Cargo.toml", "[package]\nname = \"demo-one\"\n");
    p.write("one/src/util.rs", "pub fn run() {}\n");
    p.write(
        "two/Cargo.toml",
        "[package]\nname = \"demo-two\"\n[dependencies]\nserde = \"1\"\n",
    );
    p.write("two/src/util.rs", "pub fn run() {}\n");
    p.write(
        "two/src/lib.rs",
        "use demo_one::util::run as start;\nuse serde::Serialize;\npub fn go() {start()}\n",
    );
    let j = p.run(&[], 0).0;
    assert_eq!(j["summary"]["reference_status"]["external"], 1);
    assert_eq!(j["facts"]["calls"][0]["target"], "one/src/util.rs:1:run");
}

#[test]
fn comment_lines_and_blank_lines_are_measured_separately() {
    let p = Project::new();
    p.write(
        "a.py",
        "def calc():\n    # count me\n\n    x = 1 # mixed\n    return x\n",
    );
    let j = p.run(&[], 0).0;
    let f = &j["facts"]["funcs"][0];
    assert_eq!(f["comment_lines"], 2);
    assert_eq!(f["blank_lines"], 1);
    assert_eq!(f["code_lines"], 3);
}
#[test]
fn macro_include_is_visible_but_not_guessed() {
    let p = Project::new();
    p.write("a.cpp", "#include MY_HEADER\n");
    let j = p.run(&[], 0).0;
    assert_eq!(j["summary"]["reference_status"]["unsupported"], 1);
}
