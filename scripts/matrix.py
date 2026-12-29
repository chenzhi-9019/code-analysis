"""Deterministic generated AST/CFG/threshold integration cases (no source execution)."""
import hashlib
import csv
import json
import subprocess
import sys
import tempfile
from pathlib import Path

LANG = dict(c="c", cpp="cpp", python="py", java="java", rust="rs", go="go", js="js", ts="ts")


def function(lang, name, n, body):
    types = dict(go="p{} int", rust="p{}: i32", ts="p{}: number", python="p{}", js="p{}")
    args = ", ".join(types.get(lang, "int p{}").format(i) for i in range(n))
    prefix = dict(rust="pub fn", go="func", python="def", js="function", ts="function", java="static int")
    if lang == "go":
        body = body.replace("while (", "for (")
    head = f"{prefix.get(lang, 'int')} {name}({args})"
    if lang == "python":
        return head + ":\n" + body.replace(" {", ":").replace("}", "").replace(";", "") + "\n"
    return head + dict(rust=" -> i32", go=" int").get(lang, "") + " {\n" + body + "\n}\n"


def generate(lang, n, op, op2, shape, pred):
    sign = ["<", ">", "==", "!=", "<="][pred % 5]
    expr = f"(p0 {op} {pred+1}) {op2} p{n-1}"
    test = f"p0 {sign} {pred}"
    body = f"    return {expr};"
    if shape:
        inner = "        return p0;"
        if shape >= 2:
            inner = f"        if (p{n-1} != 0) {{\n            return {expr};\n        }}\n" + inner
        body = f"    if ({test}) {{\n{inner}\n    }}\n" + body
    if shape == 3:
        body = f"    while (p0 < -1) {{\n        return p0;\n    }}\n" + body
    if shape == 4:
        body = "".join(f"    if (p0 == {i+30}) {{\n        return {i};\n    }}\n" for i in range(16)) + body
    return function(lang, "compute", n, body)


def scan(binary, root):
    data = json.loads(subprocess.check_output([binary, "--dir", str(root), "--flow", "--review", "--worker-num", "2"],
                                              stderr=subprocess.DEVNULL))
    assert not data["summary"]["incomplete"], data["summary"]
    return data


FIXTURES = Path(__file__).resolve().parents[1] / "testdata" / "review"


def unit(lang, binary):
    seen = set()
    with (FIXTURES / "cases.csv").open(encoding="utf8") as manifest:
        cases = [(int(n), a, b, int(shape), int(pred), bool(int(args)), bool(int(complexity)))
                 for n,a,b,shape,pred,args,complexity in list(csv.reader(manifest))[1:]]
    assert len(cases) == 25000
    for offset in range(0, len(cases), 100):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            expected = {}
            for j, case in enumerate(cases[offset:offset+100]):
                path = f'f{j}.{LANG[lang]}'
                src = generate(lang, *case[:5])
                if lang == "java":
                    src = f"class Test{j} {{\n{src}}}\n"
                if lang == "go":
                    src = "package sample\n" + src
                seen.add(hashlib.sha256(generate(lang, *case[:5]).encode()).digest())
                (root / path).write_text(src, encoding="utf8")
                expected[path] = case
            report = scan(binary, root)
            facts = report["facts"]
            flows = {x["function"]: x for x in facts["flows"]}
            complex_files = {x["loc"]["file"] for x in report["findings"] if x["rule_id"] == "high_complexity"}
            flagged = {x["loc"]["file"] for x in report["findings"] if x["rule_id"] == "too_many_args"}
            assert len(facts["funcs"]) == len(expected)
            for f in facts["funcs"]:
                path = f["file"]
                n, _, _, shape, _, args, complex_case = expected.pop(path)
                assert f["params"] == n and f["name"] == "compute", (lang, f)
                assert (path in complex_files) == complex_case, (lang, shape, f["cog_complexity"])
                assert (path in flagged) == args, (lang, n, flagged)
                flow = flows[f"{path}:{f['start']}:{f['qualified']}"]
                blocks = flow["blocks"]
                assert flow["entry"] is not None and len(blocks) >= 1 + shape, (lang, shape, flow)
                assert all(0 <= k < len(blocks) for b in blocks for k in b["successors"])
            assert not expected
    assert len(seen) == 25000


def project(lang, binary, n):
    # Standalone entry point, a separate implementation and language-specific build metadata.
    ext = LANG[lang]
    call = "compute(" + ", ".join(str(i) for i in range(n)) + ")"
    impl = generate(lang, n, "+", "*", n % 4, n)
    entry = {
        "python": "from calc import compute\nprint(" + call + ")",
        "go": "package main\nfunc main() { println(" + call + ") }",
        "rust": 'mod calc;\nfn main() { println!("{}", calc::' + call + '); }',
        "java": "class Main { public static void main(String[] args) { System.out.println(Calc." + call + "); }}",
        "js": 'import {compute} from "./calc.js";\nconsole.log(' + call + ');',
        "ts": 'import {compute} from "./calc";\nconsole.log(' + call + ');'
    }.get(lang, '#include "calc.h"\nint main(void) { return ' + call + '; }')
    files = {"main."+ext: entry, "calc."+ext: impl}
    if lang in ("c", "cpp"):
        files["calc.h"] = impl.split("{")[0] + ";\n"
        files["CMakeLists.txt"] = f"cmake_minimum_required(VERSION 3.16)\nproject(sample)\nadd_executable(sample main.{ext} calc.{ext})"
    elif lang == "java":
        files["calc.java"] = "class Calc {\n" + impl + "}"
    elif lang == "rust":
        files["Cargo.toml"] = '[package]\nname="sample"\nversion="0.1.0"\n[[bin]]\nname="sample"\npath="main.rs"'
    elif lang == "go":
        files["calc.go"] = "package main\n" + impl
        files["go.mod"] = "module sample\ngo 1.20\n"
    elif lang in ("js", "ts"):
        files["calc."+ext] = "export " + impl
        files["package.json"] = '{"type":"module"}'
    if n == 7:
        fixed = FIXTURES / "projects" / lang
        files = {p.name:p.read_text(encoding="utf8") for p in fixed.iterdir() if p.is_file()}
    with tempfile.TemporaryDirectory() as tmp:
        for name, src in files.items():
            (Path(tmp) / name).write_text(src+"\n", encoding="utf8")
        facts = scan(binary, tmp)["facts"]
        assert any(f["name"] == "compute" and f["params"] == n for f in facts["funcs"])
        assert len(facts["modules"]) >= 2
        assert any(c["name"] == "compute" for c in facts["calls"]), (lang, facts["calls"])


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("Assertions required")
    for language in sys.argv[2:] or LANG:
        unit(language, sys.argv[1])
        for count in range(1, 11):
            project(language, sys.argv[1], count)
        print(language, "5000 straight + 20000 branching + 10 projects passed", flush=True)
