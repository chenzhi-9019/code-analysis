//! Fixed fixtures only. Deliberately faulty source is parsed, never executed.
use serde_json::Value;
use std::path::Path;
use std::process::Command;

fn scan(name: &str, policy: Option<&str>) -> Value {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../testdata")
        .join(name);
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_code-analy"));
    cmd.arg("--dir").arg(&root).args(["--review", "--flow"]);
    if let Some(file) = policy {
        cmd.arg("--policy").arg(root.join(file));
    }
    let out = cmd.output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let d: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(d["summary"]["incomplete"], false);
    assert_eq!(d["summary"]["parse_errors"], 0);
    d
}

fn hits<'a>(report: &'a Value, rule: &str) -> Vec<(&'a str, u64)> {
    report["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["rule_id"] == rule)
        .map(|f| {
            (
                f["loc"]["file"].as_str().unwrap(),
                f["loc"]["start"].as_u64().unwrap(),
            )
        })
        .collect()
}

#[test]
fn flow_has_exact_positive_and_negative_controls() {
    let d = scan("rules/flow", None);
    assert_eq!(hits(&d, "too_many_args"), [("Batch.java", 2)]);
    assert_eq!(
        hits(&d, "overwritten_assignment"),
        [("buffer.js", 2), ("events.py", 9)]
    );
    assert_eq!(
        hits(&d, "unreachable_candidate"),
        [
            ("choice.ts", 4),
            ("events.py", 5),
            ("limit.go", 8),
            ("retry.rs", 6)
        ]
    );
}

#[test]
fn layered_access_separates_domain_from_adapter() {
    let d = scan("rules/architecture", Some("policy.json"));
    assert_eq!(hits(&d, "forbidden_dependency"), [("domain/sensor.c", 1)]);
    let refs = d["facts"]["refers"].as_array().unwrap();
    for src in ["domain/sensor.c", "service/adapter.c"] {
        assert!(refs.iter().any(|r| r["resolved"] == true
            && r["from_module"] == src
            && r["to_module"] == "driver/device.h"));
    }
}

#[test]
fn preserve_unit_conversion_and_declared_boundary() {
    let d = scan("rules/design", None);
    assert_eq!(hits(&d, "single_use_forwarder"), [("delegate.c", 5)]);
    let protected = scan("rules/design", Some("protect.json"));
    assert!(hits(&protected, "single_use_forwarder").is_empty());
}

#[test]
fn complete_projects_have_expected_symbols_and_control_flow() {
    for (dir, file, name, arity) in [
        ("c/frames", "frame.c", "inspect", 2),
        ("cpp/leases", "pool.cpp", "take", 0),
        ("go/quota", "bucket/window.go", "Allow", 2),
        ("java/refunds", "Ledger.java", "refund", 2),
        ("js/queue", "queue.mjs", "submit", 2),
        ("python/routing", "routes.py", "lookup", 2),
        ("rust/replay", "src/window.rs", "accept", 1),
        ("ts/session", "state.ts", "advance", 2),
    ] {
        let d = scan(&format!("projects/{dir}"), None);
        assert!(d["summary"]["modules"].as_u64().unwrap() >= 2, "{dir}");
        let f = d["facts"]["funcs"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["file"] == file && f["name"] == name)
            .unwrap_or_else(|| panic!("{dir}: {name}"));
        assert_eq!(f["params"], arity, "{dir}");
        let symbol = format!("{file}:{}:{}", f["start"], f["qualified"].as_str().unwrap());
        assert!(
            d["facts"]["flows"]
                .as_array()
                .unwrap()
                .iter()
                .any(|flow| flow["function"] == symbol
                    && flow["blocks"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|block| block["successors"].as_array().unwrap().len() >= 2)),
            "{symbol}"
        );
        for rule in [
            "unreachable_candidate",
            "overwritten_assignment",
            "single_use_forwarder",
        ] {
            assert!(hits(&d, rule).is_empty(), "{dir}: {rule}");
        }
    }
}
