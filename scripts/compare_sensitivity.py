#!/usr/bin/env python3
"""比较三档 `--sensitivity` 在人工标注集上的命中表现。

数据来源：
  * 标注集 `testdata/regression/labels/expected.json`（TP / FP 各带 rule_id + file + symbol 锚点）。
  * 每次跑 `target/debug/code-analy --dir crates --worker-num 8 --sensitivity <s>`，
    解析其 stdout 的 JSON（version=3）。

优先匹配限定符号。仅对没有符号信息的历史标签使用行号 ±2。

退出码：0 正常；找不到可执行文件或标注集/扫描失败时为 1。
"""

from __future__ import annotations

import json
import os
import subprocess
import sys
import time
import unicodedata
from pathlib import Path

# 三档灵敏度，0.5 等价于首版行为。
SENSITIVITIES: tuple[str, ...] = ("0.0", "0.5", "1.0")
# 锚点允许的行容差。
LINE_TOLERANCE = 2
# 与人工标注时一致：扫 crates/，8 个 worker。
SCAN_DIR = "crates"
WORKER_NUM = "8"
EXE_NAMES: tuple[str, ...] = ("code-analy.exe", "code-analy")
LABELS_REL = Path("testdata") / "regression" / "labels" / "expected.json"


def repo_root() -> Path:
    """脚本放在 <repo>/scripts/ 下，仓库根就是它的上一级。"""
    return Path(__file__).resolve().parent.parent


def display_width(text: str) -> int:
    """终端显示宽度：全角字符按 2 计。"""
    return sum(2 if unicodedata.east_asian_width(ch) in "WF" else 1 for ch in text)


def pad(text: str, width: int) -> str:
    return text + " " * max(0, width - display_width(text))


def find_exe(root: Path) -> Path | None:
    for name in EXE_NAMES:
        candidate = root / os.environ.get("CARGO_TARGET_DIR", "target") / "debug" / name
        if candidate.is_file():
            return candidate
    return None


def load_labels(path: Path) -> tuple[list[dict], list[dict]]:
    with path.open(encoding="utf-8") as handle:
        labels = json.load(handle)
    true_positives = labels.get("true_positives") or []
    false_positives = labels.get("false_positives") or []
    return true_positives, false_positives


def run_scan(exe: Path, root: Path, sensitivity: str) -> list[dict]:
    """跑一次扫描，返回 findings 列表。"""
    command = [
        str(exe),
        "--dir",
        SCAN_DIR,
        "--dump-facts",
        "--worker-num",
        WORKER_NUM,
        "--sensitivity",
        sensitivity,
    ]
    completed = subprocess.run(
        command,
        cwd=str(root),
        capture_output=True,
        check=False,
    )
    stdout = completed.stdout.decode("utf-8", "replace")
    if completed.returncode != 0:
        stderr = completed.stderr.decode("utf-8", "replace").strip()
        raise RuntimeError(
            f"`{' '.join(command)}` 退出码 {completed.returncode}：{stderr[-400:]}"
        )
    try:
        report = json.loads(stdout)
    except json.JSONDecodeError as error:
        raise RuntimeError(f"stdout 不是合法 JSON：{error}；前 200 字节={stdout[:200]!r}")
    findings = report.get("findings")
    if not isinstance(findings, list):
        raise RuntimeError("JSON 缺少 findings 数组")
    symbols = {}
    for func in report["facts"]["funcs"]:
        key = (func["file"], func["start"])
        symbols.setdefault(key, set()).add(func["qualified"])
    for finding in findings:
        loc = finding["loc"]
        finding["symbols"] = symbols.get((loc["file"], loc["start"]), set())
    return findings


def is_hit(anchor: dict, findings: list[dict]) -> bool:
    """同规则同文件下优先匹配限定名，避免行号漂移。"""
    rule_id = anchor.get("rule_id")
    file = anchor.get("file")
    line = anchor.get("line")
    symbol = anchor.get("symbol")
    if not symbol and not isinstance(line, int):
        return False
    for finding in findings:
        if finding.get("rule_id") != rule_id:
            continue
        loc = finding.get("loc") or {}
        if loc.get("file") != file:
            continue
        if symbol:
            if symbol in finding.get("symbols", ()):
                return True
            continue
        start = loc.get("start")
        if isinstance(start, int) and abs(start - line) <= LINE_TOLERANCE:
            return True
    return False


def count_hits(anchors: list[dict], findings: list[dict]) -> int:
    return sum(1 for anchor in anchors if is_hit(anchor, findings))


def render_table(rows: list[tuple[str, int, int, int]], tp_total: int, fp_total: int) -> str:
    headers = [
        "sensitivity",
        "findings",
        f"TP 命中(x/{tp_total})",
        f"FP 重现(y/{fp_total})",
    ]
    body: list[list[str]] = [
        [sensitivity, str(total), f"{tp_hit}/{tp_total}", f"{fp_hit}/{fp_total}"]
        for sensitivity, total, tp_hit, fp_hit in rows
    ]
    widths = [display_width(header) for header in headers]
    for cells in body:
        for index, cell in enumerate(cells):
            widths[index] = max(widths[index], display_width(cell))

    lines = [" | ".join(pad(h, widths[i]) for i, h in enumerate(headers)).rstrip()]
    lines.append("-+-".join("-" * width for width in widths))
    for cells in body:
        lines.append(" | ".join(pad(c, widths[i]) for i, c in enumerate(cells)).rstrip())
    return "\n".join(lines)


def main() -> int:
    started_at = time.perf_counter()
    root = repo_root()
    script_path = Path(__file__).resolve()

    exe = find_exe(root)
    if exe is None:
        sys.stderr.write(
            "找不到可执行文件 target/debug/code-analy(.exe)。\n"
            "请先在仓库根目录运行 `cargo build` 生成 debug 二进制。\n"
        )
        return 1

    labels_path = root / LABELS_REL
    if not labels_path.is_file():
        sys.stderr.write(f"找不到标注集 {labels_path}。\n")
        return 1

    try:
        true_positives, false_positives = load_labels(labels_path)
    except (OSError, json.JSONDecodeError) as error:
        sys.stderr.write(f"标注集解析失败：{error}\n")
        return 1

    tp_total = len(true_positives)
    fp_total = len(false_positives)
    if tp_total == 0 or fp_total == 0:
        sys.stderr.write("标注集里 true_positives / false_positives 不能为空。\n")
        return 1

    rows: list[tuple[str, int, int, int]] = []
    for sensitivity in SENSITIVITIES:
        try:
            findings = run_scan(exe, root, sensitivity)
        except (OSError, RuntimeError) as error:
            sys.stderr.write(f"sensitivity={sensitivity} 扫描失败：{error}\n")
            return 1
        rows.append(
            (
                sensitivity,
                len(findings),
                count_hits(true_positives, findings),
                count_hits(false_positives, findings),
            )
        )

    print(render_table(rows, tp_total, fp_total))
    elapsed = time.perf_counter() - started_at
    print(f"\n脚本：{script_path} | 耗时：{elapsed:.2f}s")
    return 0


if __name__ == "__main__":
    sys.exit(main())
