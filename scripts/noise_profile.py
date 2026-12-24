import io
import json
import os
import re
import subprocess
from pathlib import Path

from compare_sensitivity import find_exe, repo_root

root = repo_root()
exe = find_exe(root)
if exe is None:
    raise SystemExit("请先运行 cargo build")

out = subprocess.run(
    [str(exe), "--dir", "crates", "--worker-num", "8", "--sensitivity", "0.5"],
    cwd=root, capture_output=True, text=True, encoding="utf-8", check=True,
)
report = json.loads(out.stdout)
findings = report["findings"]
print("total findings:", len(findings))

by_rule = {}
for f in findings:
    by_rule[f["rule_id"]] = by_rule.get(f["rule_id"], 0) + 1
print("by rule:", by_rule)

# 1) unused_abstraction 有多少落在 #[cfg(test)] 之后
ua = [f for f in findings if f["rule_id"] == "unused_abstraction"]
test_zone = 0
macro_zone = 0
name_hits = {}
for f in ua:
    rel = f["loc"]["file"].replace("/", os.sep)
    path = root / "crates" / rel
    if not path.exists():
        continue
    lines = io.open(path, encoding="utf-8").read().splitlines()
    idx = min(f["loc"]["start"], len(lines)) - 1
    before = "\n".join(lines[: idx + 1])
    if "#[cfg(test)]" in before:
        test_zone += 1
    # 函数名从 evidence 里抽
    m = re.search(r'name="([^"]+)"', f["evidence"]["detail"])
    if m:
        name_hits.setdefault(m.group(1), []).append(f["loc"]["file"])

sources = [p.read_text(encoding="utf-8") for p in (root / "crates").rglob("*.rs")]
for name in name_hits:
    pattern = re.compile(r"\b" + re.escape(name) + r"\b")
    if sum(len(pattern.findall(src)) for src in sources) > 1:
        macro_zone += 1

print("unused_abstraction:", len(ua), "in cfg(test) zone:", test_zone, "referenced elsewhere (>1 occurrence):", macro_zone)
print("feature_envy:", by_rule.get("feature_envy", 0))
print("duplicate:", by_rule.get("duplicate", 0))
