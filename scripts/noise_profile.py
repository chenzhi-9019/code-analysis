import io
import json
import os
import re
import subprocess
from pathlib import Path

root = Path(r"C:\Users\chenz\Documents\workspace\rust\code-analy")
exe = root / "target" / "debug" / "code-analy.exe"

out = subprocess.run(
    [str(exe), "--dir", "crates", "--worker-num", "8", "--sensitivity", "0.5"],
    cwd=root, capture_output=True, text=True, encoding="utf-8", check=False,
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
    path = root / "crates" / (rel + ".rs")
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

for name, where in name_hits.items():
    grep = subprocess.run(
        ["findstr", "/S", "/C:" + name, "crates\\*.rs"],
        cwd=root, capture_output=True, text=True, encoding="utf-8", errors="replace", check=False,
    )
    uses = len([l for l in grep.stdout.splitlines() if l.strip()])
    if uses > 1:
        macro_zone += 1

print("unused_abstraction:", len(ua), "in cfg(test) zone:", test_zone, "referenced elsewhere (>1 occurrence):", macro_zone)
print("feature_envy:", by_rule.get("feature_envy", 0))
print("duplicate:", by_rule.get("duplicate", 0))
