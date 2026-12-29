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

#[test]
fn gateway_routes_resolve_to_the_correct_implementation() {
    for (lang, modules, source, name, target) in [
        ("c", 4, "session.c", "route", "route.c"),
        ("cpp", 4, "session.cpp", "admit", "ledger.cpp"),
        (
            "go",
            3,
            "protocol/session.go",
            "Request",
            "fabric/ledger.go",
        ),
        ("java", 3, "Session.java", "route", "Traffic.java"),
        ("python", 3, "session.py", "submit", "routing.py"),
        ("rust", 3, "src/session.rs", "send", "src/fabric.rs"),
        ("js", 3, "controller.mjs", "admit", "fabric.mjs"),
        ("ts", 3, "router.ts", "route", "router.ts"),
    ] {
        let d = scan(&format!("gateway/{lang}"), None);
        assert_eq!(d["summary"]["modules"], modules, "{lang}");
        let facts = &d["facts"];
        let calls: Vec<_> = facts["calls"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|c| c["file"] == source && c["name"] == name)
            .collect();
        assert_eq!(calls.len(), 1, "{lang}: {name}");
        let id = calls[0]["target"].as_str().expect("routing target");
        assert!(id.starts_with(&format!("{target}:")), "{lang}: {id}");
        assert!(
            facts["flows"]
                .as_array()
                .unwrap()
                .iter()
                .any(|flow| flow["function"] == id
                    && flow["blocks"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|b| b["successors"].as_array().unwrap().len() > 1)),
            "{lang}: no route decision"
        );
        assert!(hits(&d, "cyclic_dependency").is_empty(), "{lang}");
        assert!(hits(&d, "single_use_forwarder").is_empty(), "{lang}");
    }
}

#[test]
fn gateway_complexity_is_localized_to_the_dispatch_layer() {
    let go = scan("gateway/go", None);
    let js = scan("gateway/js", None);
    assert_eq!(hits(&go, "high_complexity"), [("protocol/session.go", 19)]);
    assert_eq!(hits(&js, "high_complexity"), [("controller.mjs", 3)]);
}

#[test]
fn paired_smell_fixtures_cover_member_access_clumps_and_boundaries() {
    let before = scan("smells/code/bad", None);
    let after = scan("smells/code/good", None);
    for (rule, file, line) in [
        ("comment_density", "format.js", 1),
        ("feature_envy", "Pricing.java", 7),
        ("data_clumps", "endpoint.cpp", 2),
        ("duplicate", "allowance.go", 3),
        ("too_many_args", "publish.ts", 1),
        ("large_type", "terminal.rs", 1),
        ("long_function", "tariff.py", 1),
        ("high_complexity", "tariff.py", 1),
        ("unused_abstraction", "lease.c", 1),
        ("unreachable_candidate", "dispatch.py", 5),
        ("overwritten_assignment", "dispatch.py", 9),
    ] {
        assert!(hits(&before, rule).contains(&(file, line)), "{rule} {file}");
        assert!(
            !hits(&after, rule).iter().any(|(path, _)| *path == file),
            "{rule} {file}"
        );
    }
}

#[test]
fn separating_transport_storage_and_presentation_breaks_cycle() {
    let before = scan("smells/structure/bad", Some("../policy.json"));
    let after = scan("smells/structure/good", Some("../policy.json"));
    for rule in [
        "cyclic_dependency",
        "god_component",
        "hub_like",
        "fan_out_budget",
        "unstable_dependency",
    ] {
        assert_eq!(hits(&before, rule), [("domain/control.js", 1)], "{rule}");
        assert!(
            !hits(&after, rule).contains(&("domain/control.js", 1)),
            "{rule}"
        );
    }
    assert_eq!(hits(&before, "forbidden_dependency").len(), 4);
    for rule in [
        "cyclic_dependency",
        "forbidden_dependency",
        "fan_out_budget",
    ] {
        assert!(hits(&after, rule).is_empty(), "{rule}");
    }
    let core = |report: &Value| {
        let m = report["facts"]["modules"]
            .as_array()
            .unwrap()
            .iter()
            .find(|v| v["id"] == "domain/control.js")
            .unwrap();
        (
            m["fan_in"].as_u64().unwrap(),
            m["fan_out"].as_u64().unwrap(),
        )
    };
    assert_eq!(core(&before), (5, 5));
    assert_eq!(core(&after), (1, 1));
}

#[test]
fn forwarding_layers_are_removed_together() {
    let before = scan("smells/abstraction/bad", None);
    let after = scan("smells/abstraction/good", None);
    assert_eq!(
        hits(&before, "single_use_forwarder"),
        [("adapter.c", 5), ("adapter.c", 9), ("adapter.c", 13)]
    );
    assert_eq!(hits(&before, "unused_abstraction"), [("reserve.ts", 1)]);
    assert!(hits(&after, "single_use_forwarder").is_empty());
    assert!(hits(&after, "unused_abstraction").is_empty());
}

#[test]
fn review_edge_cases_keep_their_paired_controls() {
    let bad = scan("smells/limits/bad", None);
    let good = scan("smells/limits/good", None);
    for (rule, file, line) in [
        ("overwritten_assignment", "names.py", 2),
        ("overwritten_assignment", "command.java", 3),
        ("feature_envy", "envy.go", 6),
        ("unused_abstraction", "record.c", 9),
        ("unused_abstraction", "callback.py", 1),
        ("single_use_forwarder", "bridge.c", 3),
        ("data_clumps", "clumps.ts", 1),
    ] {
        assert!(hits(&bad, rule).contains(&(file, line)), "{rule} {file}");
        assert!(
            !hits(&good, rule).iter().any(|(path, _)| *path == file),
            "{rule} {file}"
        );
    }
}
