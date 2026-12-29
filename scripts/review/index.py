"""Build a reusable static index from the v3 binary and optional compiler facts."""
import argparse
from collections import defaultdict, deque
import hashlib
import json
from pathlib import Path
import re
import subprocess
import tempfile
from paths import examine
from design import design
from signals import detect


def digest(data):
    return hashlib.sha256(json.dumps(data, sort_keys=True).encode()).hexdigest()


def scan(args, root, history=0, *, sensitivity=0.5):
    cmd = [args.binary, "--dir", str(root), "--flow", "--review", "--git-history", str(history)]
    cmd.extend(["--sensitivity", str(sensitivity)])
    if args.policy:
        cmd += ["--policy", args.policy]
    report = json.loads(subprocess.check_output(cmd))
    if report["version"] != 3:
        raise ValueError("expected scanner JSON v3")
    facts = report["facts"]
    sources, nodes, keys, edges = {}, {}, {}, []
    for m in facts["modules"]:
        path = m["id"]
        src = (root/path).resolve()
        if not src.is_relative_to(root):
            raise ValueError(path)
        sources[path] = src.read_text(encoding="utf8", errors="replace").splitlines()
    for f in facts["funcs"]:
        path = f["file"]
        text = sources[path][f["start"]-1:f["end"]]
        uid = path + "::" + f["qualified"]
        if uid in nodes:
            uid += "#" + str(f["start"])
        keys[f"{path}:{f['start']}:{f['qualified']}"] = uid
        nodes[uid] = dict(file=path, start=f["start"], end=f["end"], name=f["qualified"],
                          public=f["is_public"], complexity=f["cog_complexity"], params=f["parameters"],
                          signature=text[0].split("{")[0].strip(), content=digest(text),
                          returns=[x.strip() for x in text if re.search(r'\breturn\b', x)],
                          conditions=[x.strip() for x in text if re.search(r'\b(if|while|switch|case|match)\b', x)])
    for call in facts["calls"]:
        if call["caller"] in keys and call.get("target") in keys:
            edges.append([keys[call["caller"]], keys[call["target"]]])
    model = json.loads(Path(args.model).read_text(encoding="utf8")) if args.model else {}
    risks, limited, summaries = examine(facts, sources, model)
    deps = sorted({(r["from_module"], r["to_module"]) for r in facts["refers"] if r["resolved"]})
    file_hashes = {path: digest(lines) for path, lines in sources.items()}
    for f in report["findings"]:
        loc = f["loc"]
        text = sources.get(loc["file"], [])[loc["start"]-1:loc["end"]]
        f["id"] = digest([loc["file"], f["rule_id"], text, f["evidence"]["detail"]])
    compiler = {}
    if args.libclang:
        from semantic import extract
        compiler = extract(root, sources, args.libclang, args.include)
    transitions = []
    for path, lines in sources.items():
        for i, line in enumerate(lines, 1):
            for state in model.get("state_variables", []):
                m = re.search(r'\b'+re.escape(state)+r'\s*=\s*([\w.:]+)', line)
                if m:
                    transitions.append([path, i, state, m[1]])
    return dict(index_version=1, signals=detect(facts, sources), files=file_hashes, architecture=design(facts, model), summary=report["summary"], nodes=nodes, calls=edges,
                dependencies=deps, findings=report["findings"], paths=risks,
                summaries=summaries, compiler=compiler, state_assignments=transitions,
                coverage=dict(total_calls=len(facts["calls"]), resolved_calls=len(edges),
                              flows=len(facts.get("flows", [])), budget_exhausted=limited,
                              limits=["static targets", "bounded local CFG", "approximate ownership"]),
                facts=facts)


def reachable(edges, seeds, depth):
    reverse = defaultdict(set)
    for a, b in edges:
        reverse[b].add(a)
    distances = dict.fromkeys(seeds, 0)
    todo = deque(sorted(seeds))
    while todo:
        node = todo.popleft()
        if distances[node] >= depth:
            continue
        for parent in sorted(reverse[node]):
            if parent not in distances:
                distances[parent] = distances[node]+1
                todo.append(parent)
    return distances


def compare(before, after, depth):
    old, new = before["nodes"], after["nodes"]
    changes = {}
    for uid in sorted(old.keys() | new.keys()):
        if uid not in old or uid not in new:
            changes[uid] = ["added" if uid in new else "removed"]
        else:
            delta = [k for k in ("params", "public", "signature", "conditions", "returns", "complexity", "content")
                     if old[uid][k] != new[uid][k]]
            if delta:
                changes[uid] = delta
    touched = {path for path in before["files"].keys() | after["files"].keys()
               if before["files"].get(path) != after["files"].get(path)}
    hist = after["summary"].get("history") or {}
    related = []
    for a, b, count in hist.get("cochanges", []):
        if b in touched:
            a, b = b, a
        total = hist["changes"].get(a, 0)
        if a in touched and b not in touched and total >= 5 and count >= total*.8:
            related.append([a, b, count, total])
    impact = reachable(before["calls"] + after["calls"], changes, depth)
    def ids(d):
        return {f["id"] for f in d["findings"]}
    return dict(files=sorted(touched), changes=changes, impact=impact, cochange_candidates=related,
                affected_test_candidates=[k for k in impact if "test" in k.lower()],
                new_dependencies=sorted(set(map(tuple, after["dependencies"]))-set(map(tuple, before["dependencies"]))),
                new_findings=sorted(ids(after)-ids(before)), fixed_candidates=sorted(ids(before)-ids(after)),
                baseline_coverage=before["coverage"], baseline_incomplete=before["summary"]["incomplete"])


def baseline(args, root):
    # Read tracked blobs only. No checkout hooks, filters, submodules or symlinks.
    def git(*argv):
        return subprocess.check_output(["git", "-C", str(root), *argv])
    if git("rev-parse", "--show-prefix").strip():
        raise ValueError("--base requires repository root")
    rev = git("rev-parse", "--verify", "--end-of-options", args.base+"^{commit}").strip().decode()
    with tempfile.TemporaryDirectory() as tmp:
        dest = Path(tmp).resolve()
        entries = git("ls-tree", "-rz", rev).split(b"\0")
        for entry in filter(None, entries):
            meta, name = entry.split(b"\t", 1)
            mode, _, oid = meta.split()
            if mode not in (b"100644", b"100755"):
                continue
            path = (dest/name.decode()).resolve()
            if not path.is_relative_to(dest):
                raise ValueError("invalid repository path")
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(git("cat-file", "blob", oid.decode()))
        return scan(args, dest)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", default="code-analy")
    parser.add_argument("--dir", type=Path, default=Path.cwd())
    for flag in ("policy", "model", "base", "libclang", "index", "query"):
        parser.add_argument("--"+flag)
    parser.add_argument("--include", action="append", default=[])
    parser.add_argument("--history", type=int, default=0)
    parser.add_argument("--depth", type=int, default=3)
    args = parser.parse_args()
    root = args.dir.resolve()
    if args.index:
        data = json.loads(Path(args.index).read_text(encoding="utf8"))
    else:
        data = scan(args, root, args.history)
    if args.base:
        data["delta"] = compare(baseline(args, root), data, args.depth)
    if args.query:
        keys = {k for k, v in data["nodes"].items() if args.query in (k, v["name"], v["file"])}
        if not keys:
            parser.error("unknown symbol or path")
        selected = {data["nodes"][k]["file"] for k in keys}
        flow_ids = {f"{v['file']}:{v['start']}:{v['name']}" for k,v in data["nodes"].items() if k in keys}
        data = dict(dependencies=[e for e in data["dependencies"] if selected.intersection(e)],
                    flows=[f for f in data["facts"].get("flows", []) if f["function"] in flow_ids],
                    paths=[p for p in data["paths"] if p["symbol"] in flow_ids],
                    matches={k:data["nodes"][k] for k in sorted(keys)},
                    callers=reachable(data["calls"], keys, args.depth),
                    callees=reachable([(b,a) for a,b in data["calls"]], keys, args.depth),
                    coverage=data["coverage"])
    print(json.dumps(data, ensure_ascii=False, sort_keys=True))


if __name__ == "__main__":
    main()
