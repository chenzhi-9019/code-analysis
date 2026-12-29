"""Score explicit static witnesses; never compile, import or execute fixture sources."""
import argparse
from collections import Counter
import csv
import json
from pathlib import Path
import subprocess
from types import SimpleNamespace

from index import scan, compare
from replay_history import replay
from smell_report import render

ROOT = Path(__file__).resolve().parents[2] / "testdata" / "smells"
SUITES = ("code", "structure", "abstraction", "lifetime", "limits", "context")
NATIVE = set("""too_many_args high_complexity long_function large_type duplicate feature_envy
data_clumps unused_abstraction comment_density unreachable_candidate overwritten_assignment
cyclic_dependency unstable_dependency hub_like god_component fan_out_budget forbidden_dependency
single_use_forwarder""".split())
DESIGN = {"layer_violation", "layer_cycle", "delegation_chain_candidate"}
FLOW = set("""resource_exit_candidate reacquire_candidate use_after_release_candidate
double_release_candidate possibly_uninitialized ignored_result_candidate release_mismatch
blocking_under_lock lock_order_candidate""".split())


def require(ok, message):
    if not ok:
        raise ValueError(message)


def read_table(path):
    with path.open(encoding="utf8", newline="") as f:
        rows = list(csv.DictReader(f, delimiter="|"))
    require(rows and all(None not in r and all(r.values()) for r in rows), f"invalid {path}")
    return rows


def inspect(binary, suite, side, sensitivity):
    folder = ROOT / suite
    root = folder / side
    policy, model = folder / "policy.json", folder / "model.json"
    options = SimpleNamespace(binary=binary, policy=str(policy) if policy.exists() else None,
                              model=str(model) if model.exists() else None, libclang=None)
    data = scan(options, root, sensitivity=sensitivity)
    require(not data["summary"]["incomplete"], f"incomplete {root}: {data['summary']}")
    require(not data["coverage"]["budget_exhausted"], f"truncated traversal in {root}")
    sources = {str(p.relative_to(root).as_posix()) for p in root.rglob("*") if p.is_file()}
    require(set(data["files"]) == sources, f"unscanned or unexpected files in {root}")
    return data


def observations(data):
    for item in data["findings"]:
        file = item["loc"]["file"]
        where = str(item["loc"]["start"])
        if item["rule_id"] == "forbidden_dependency":
            where = item["evidence"]["detail"].split(" → ", 1)[1].split(" 违反 ", 1)[0]
        yield item["rule_id"], file, where
    for item in data["architecture"]["candidates"]:
        rule = item["rule"]
        if rule == "layer_violation":
            yield rule, item["source"], item["target"]
        elif rule == "layer_cycle":
            yield rule, "*", ">".join(item["path"])
        elif rule == "delegation_chain_candidate":
            yield rule, item["path"][0].split(":")[0], ">".join(x.split(":")[-1] for x in item["path"])
        else:
            raise ValueError(rule)
    for p in data["paths"]:
        origin = p["origin"]
        if isinstance(origin, (list, tuple)):
            origin = f"{origin[0].split(':')[-1]}@{origin[1]}"
        yield (p["rule"], p["file"],
               f"{p['symbol'].split(':')[-1]}:{p['resource']}:{origin}:{p['path'][-1]}")


def review_anchors(sides):
    """Human-only concepts get checked source references, never TP/TN credit."""
    cases = read_table(ROOT / "context/cases.psv")
    require(len({x["id"] for x in cases}) == len(cases), "duplicate context ID")
    for case in cases:
        for side, data in sides.items():
            name = case["file"]
            require(name in data["files"], f"not scanned: {name}")
            text = (ROOT / "context" / side / name).read_text(encoding="utf8")
            anchor = case[side+"_anchor"]
            require(text.count(anchor) == 1, f"missing/ambiguous anchor {side} {case['id']}")
            case[side+"_line"] = text[:text.index(anchor)].count("\n")+1
    for data in sides.values():
        require({c["file"] for c in cases} == set(data["files"]), "unlabelled context file")
    by_id = {x["id"]: x for x in cases}
    for label in read_table(ROOT / "context/signals.psv"):
        case = by_id[label["id"]]
        rule = label["rule"]
        require("signal" not in case, f"duplicate signal {label}")
        def matches(side):
            return [r for r in sides[side]["signals"] if r["rule"] == rule and r["file"] == case["file"]]
        found = [r for r in matches("bad") if r["line"] == int(label["line"])]
        require(len(found) == 1 and not matches("good"), f"signal mismatch {label}")
        case["signal"] = found[0]
    return cases


def score(suite, rows, sides):
    findings = {side: list(observations(d)) for side, d in sides.items()}
    targets = [(r["rule"], r["file"], r["bad_evidence"]) for r in rows]
    require(len(targets) == len(set(targets)), f"duplicate witness in {suite}")
    # One negative control per rule and file, even when several lines should trigger.
    scopes = sorted({(rule, file) for rule, file, _ in targets})
    for rule, file, evidence in targets:
        if file != "*":
            require(all(file in d["files"] for d in sides.values()), f"missing control {suite} {file}")
        if rule in NATIVE and evidence.isdigit():
            source = (ROOT / suite / "bad" / file).read_text(encoding="utf8").splitlines()
            require(0 < int(evidence) <= len(source) and source[int(evidence)-1].strip(),
                    f"invalid line {file}:{evidence}")
    missing = sorted(set(targets) - set(findings["bad"]))
    unexpected = sorted({(r, f) for r, f, _ in findings["good"]} & set(scopes))
    extra = Counter(findings["bad"]) - Counter(targets)
    return dict(positives=len(targets), hits=len(targets)-len(missing),
                controls=len(scopes), clear=len(scopes)-len(unexpected),
                misses=missing, flagged_controls=unexpected,
                other_bad=list(extra.elements()),
                other_good=[x for x in findings["good"] if x[:2] not in scopes])


def evaluate(binary, sensitivity=0.5):
    labels = read_table(ROOT / "expectations.psv")
    require({x["suite"] for x in labels} == set(SUITES)-{"context"}, "unknown or missing suite")
    supported = {x["rule"] for x in labels if x["suite"] != "limits"}
    require(supported == NATIVE | DESIGN | FLOW, "missing rule coverage")
    report = {"scanner": subprocess.check_output([binary, "--version"], text=True).strip(),
              "sensitivity": sensitivity, "suites": {}, "rules": len(supported)}
    for suite in SUITES:
        pair = {side: inspect(binary, suite, side, sensitivity) for side in ("bad", "good")}
        if suite == "context":
            report["manual_review"] = review_anchors(pair)
        else:
            report["suites"][suite] = score(suite, [x for x in labels if x["suite"] == suite], pair)
        if suite == "structure":
            drift = compare(pair["good"], pair["bad"], 3)
            report["introduced_edges"] = drift["new_dependencies"]
            require(("domain/control.js","device/radio.js") in drift["new_dependencies"],
                    "expected architecture drift missing")
        report.setdefault("observations", {})[suite] = {
            side: dict(files=sorted(d["files"]), coverage=d["coverage"],
                       references=d["summary"]["reference_status"],
                       native=d["findings"], architecture=d["architecture"], paths=d["paths"])
            for side, d in pair.items()}
    report["evolution"] = replay(binary, ROOT / "evolution", sensitivity)
    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", default="code-analy")
    parser.add_argument("--markdown", type=Path, help="write linked Markdown results")
    parser.add_argument("--output", type=Path, help="write a JSON evidence report")
    parser.add_argument("--sensitivity", type=float, default=.5)
    parser.add_argument("--strict", action="store_true", help="also fail on known blind spots")
    args = parser.parse_args()
    report = evaluate(args.binary, args.sensitivity)
    if args.markdown:
        render(report, read_table(ROOT / "expectations.psv"), ROOT, args.markdown.resolve())
    if args.output:
        args.output.write_text(json.dumps(report, ensure_ascii=False, indent=2)+"\n", encoding="utf8")
    print(report["scanner"], "sensitivity", report["sensitivity"], "rules", report["rules"])
    failed = False
    for name, group in report["suites"].items():
        print(f"{name:12} hits {group['hits']}/{group['positives']}  clear {group['clear']}/{group['controls']}")
        if group["misses"] or group["flagged_controls"]:
            print("  misses:", group["misses"], "flagged controls:", group["flagged_controls"])
            failed |= name != "limits" or args.strict
    print("Cochange candidates:", report["evolution"]["partial"], "after completion:", report["evolution"]["complete"])
    print("Context pairs requiring human review:", len(report["manual_review"]),
          "with verified structural signals:", sum("signal" in c for c in report["manual_review"]))
    print("Additional alerts outside labelled targets are listed in the JSON report.")
    raise SystemExit(int(failed))


if __name__ == "__main__":
    main()
