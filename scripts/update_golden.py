#!/usr/bin/env python3
"""重新生成 testdata/regression/golden/*.json。

golden 只保留可稳定断言的字段：rule_id / file / line / end / severity / confidence。
浮点分数、耗时、扫描统计一律不写入——否则调一次阈值就会让 golden 假红。

用法：
    python scripts/update_golden.py [--exe target/debug/code-analy.exe]
"""

from __future__ import annotations

import argparse
import json
import os
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
GOLDEN = ROOT / "testdata" / "regression" / "golden"
KEEP = ("rule_id", "file", "line", "end", "severity", "confidence")


def sample_dirs() -> list[Path]:
    dirs: list[Path] = []
    samples = ROOT / "testdata" / "regression" / "samples"
    if samples.is_dir():
        dirs.extend(sorted(p for p in samples.iterdir() if p.is_dir()))
    complex_dir = ROOT / "testdata" / "regression" / "complex"
    if complex_dir.is_dir():
        dirs.append(complex_dir)
    return dirs


def analyse(exe: Path, target: Path) -> dict:
    proc = subprocess.run(
        [str(exe), "--dir", str(target), "--worker-num", "1"],
        capture_output=True,
        text=True,
        encoding="utf-8",
        check=False,
    )
    if proc.returncode not in (0, 1):
        raise SystemExit(f"{target}: exit {proc.returncode}\n{proc.stderr}")
    return json.loads(proc.stdout)


def normalise(report: dict) -> dict:
    findings = []
    for item in report.get("findings", []):
        loc = item.get("loc", {})
        findings.append(
            {
                "rule_id": item.get("rule_id"),
                "file": loc.get("file"),
                "line": loc.get("start"),
                "end": loc.get("end"),
                "severity": item.get("severity"),
                "confidence": item.get("confidence"),
            }
        )
    findings.sort(key=lambda f: (f["file"] or "", f["line"] or 0, f["rule_id"] or ""))

    counts: dict[str, int] = {}
    for item in findings:
        counts[item["rule_id"]] = counts.get(item["rule_id"], 0) + 1

    return {
        "version": report.get("version"),
        "counts_by_rule": dict(sorted(counts.items())),
        "findings": [{key: item[key] for key in KEEP} for item in findings],
    }


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--exe", default=str(ROOT / os.environ.get("CARGO_TARGET_DIR", "target") / "debug" / ("code-analy.exe" if os.name == "nt" else "code-analy")))
    args = parser.parse_args()

    exe = Path(args.exe)
    if not exe.exists():
        raise SystemExit(f"找不到可执行文件：{exe}（先 cargo build -p code-analy-cli）")

    GOLDEN.mkdir(parents=True, exist_ok=True)
    written = 0
    for target in sample_dirs():
        name = target.name if target.name != "complex" else "complex"
        report = analyse(exe, target)
        payload = normalise(report)
        out = GOLDEN / f"{name}.json"
        out.write_text(
            json.dumps(payload, ensure_ascii=False, indent=2, sort_keys=False) + "\n",
            encoding="utf-8",
            newline="\n",
        )
        written += 1
        print(f"{out.relative_to(ROOT)}: {len(payload['findings'])} findings")

    print(f"written {written} golden files")
    return 0 if written >= 9 else 1


if __name__ == "__main__":
    sys.exit(main())
