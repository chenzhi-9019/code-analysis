"""Render measurements only. Fixture sources and expectations are never written here."""
import os
from pathlib import Path


def render(report, labels, root, output):
    def link(folder, file, line=None, caption=None):
        if file == "*":
            file = "model.json"
            folder = folder.parent
        suffix = f"#L{line}" if line else ""
        path = Path(os.path.relpath(folder / file, output.parent)).as_posix()
        return f"[{caption or file}]({path}{suffix})"

    text = [
        "# 静态扫描逐项结果", "",
        f"扫描器自报版本（构建来源见同目录 README） `{report['scanner']}`，灵敏度 {report['sensitivity']}。"
        "缺陷样本与修正对照分别扫描。文件链接指向手写输入。", "",
        "| 分组 | 指定位置命中 | 指定对照无同规则告警 | 额外告警（缺陷版 / 对照版） |",
        "|---|---:|---:|---:|",
    ]
    for suite, data in report["suites"].items():
        text.append(f"| {suite} | {data['hits']}/{data['positives']} | {data['clear']}/{data['controls']} "
                    f"| {len(data['other_bad'])} / {len(data['other_good'])} |")
    text.extend(["", "## 固定预期", "",
                 "同一规则在同一文件有多处预期时，对照只计一次。"
                 "层级环链接指向分层模型。路径证据包含函数、资源、起点与终点。", "",
                 "| 规则 | 缺陷样本 | 证据或行号 | 检测 | 对照文件 | 业务依据 |",
                 "|---|---|---|---|---|---|"])
    for row in labels:
        suite, rule, file, where = (row[k] for k in ("suite", "rule", "file", "bad_evidence"))
        data = report["suites"][suite]
        hit = "漏报" if (rule, file, where) in data["misses"] else "命中"
        flag = "误报" if (rule, file) in data["flagged_controls"] else "未触发"
        bad = link(root / suite / "bad", file, where if where.isdigit() else None)
        good = link(root / suite / "good", file, caption=flag)
        text.append(f"| `{rule}` | {bad} | `{where}` | {hit} | {good} | {row['reason']} |")
    text.extend(["", "## 需要结合上下文判断的对照", "",
                 "已由分析器读取并核对两个源码锚点。结构信号按规则和行号校验，修正文件须无同规则告警。业务结论需要人工确认。", "",
                 "| 编号 | 类别 | 缺陷位置 | 对照位置 | 结构信号 | 人工检查依据 |", "|---|---|---|---|---|---|"])
    for case in report["manual_review"]:
        signal = case.get("signal")
        proof = link(root / "context/bad", case["file"], signal["line"], signal["rule"]) if signal else "—"
        links = []
        for side in ("bad", "good"):
            file, line = case["file"], case[side + "_line"]
            links.append(link(root / "context" / side, file, line, f"{file}:{line}"))
        text.append(f"| {case['id']} | {case['family']} | {links[0]} | {links[1]} | {proof} | {case['contract']} |")
    output.write_text("\n".join(text)+"\n", encoding="utf8")
