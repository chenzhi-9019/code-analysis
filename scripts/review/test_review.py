import json
import os
import subprocess
import tempfile
import unittest
from pathlib import Path
from types import SimpleNamespace

from index import scan, compare, baseline, reachable
from check_smells import evaluate


class Review(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name).resolve()
        self.args = SimpleNamespace(binary=os.environ.get("CODE_ANALY", "target/release/code-analy"),
                                    policy=None, model=None, libclang=None, include=[], base="HEAD")

    def source(self, path, content):
        dest = self.root/path
        dest.parent.mkdir(parents=True, exist_ok=True)
        dest.write_text(content, encoding="utf8")
        return str(dest)

    def review(self, text, ext="c"):
        self.source("sample."+ext, text+"\n")
        return scan(self.args, self.root)

    def risks(self, text, ext="c"):
        return {item["rule"] for item in self.review(text, ext)["paths"]}

    def test_smell_pairs(self):
        report = evaluate(self.args.binary)
        self.assertEqual(report["rules"], 30)
        self.assertGreaterEqual(len(report["manual_review"]), 100)
        self.assertGreaterEqual(len({c["signal"]["rule"] for c in report["manual_review"] if "signal" in c}), 19)
        for key, group in report["suites"].items():
            with self.subTest(suite=key):
                if key == "limits":
                    self.assertEqual(group["positives"], 9)
                    self.assertEqual(group["controls"], 9)
                self.assertFalse(group["misses"])
                self.assertFalse(group["flagged_controls"])
        self.assertEqual(len(report["introduced_edges"]), 9)
        self.assertEqual(report["evolution"]["history"]["commits"], 8)

    def test_fixed_resource_witnesses(self):
        root = Path(__file__).resolve().parents[2] / "testdata" / "rules" / "resources"
        risks = scan(self.args, root)["paths"]
        actual = sorted((p["file"], p["rule"], p["resource"], p["origin"], p["path"][-1]) for p in risks)
        self.assertEqual(actual, [
            ("cleanup.c", "double_release_candidate", "name", 22, 24),
            ("cleanup.c", "possibly_uninitialized", "counter", 16, 18),
            ("cleanup.c", "resource_exit_candidate", "buf", 4, 5),
            ("ownership.cpp", "release_mismatch", "data", 2, 3),
        ])

    def test_uninitialized(self):
        body = "int f(int x){\n int a;\n if(x) a=3;\n return a;\n}"
        self.assertIn("possibly_uninitialized", self.risks(body))
        self.assertFalse(self.risks(body.replace("if(x) ", "")))

    def test_order(self):
        body = "void f(){\n pthread_mutex_lock(&a);\n pthread_mutex_lock(&b);\n}\n"
        self.assertIn("lock_order_candidate", self.risks(body+body.replace("f()", "g()").replace("&a","&tmp").replace("&b","&a").replace("&tmp","&b")))

    def test_cleanup(self):
        code = "void run(int a){\n char *p=malloc(2);\n if(a)return;\n free(p);\n}"
        self.assertIn("resource_exit_candidate", self.risks(code))
        self.assertFalse(self.risks(code.replace("if(a)return;", "")))

    def test_inline_utf8(self):
        code = "void run(int skip){ /* 中文 */ void *p=malloc(8); if(skip)return; free(p); }"
        self.assertIn("resource_exit_candidate", self.risks(code))
        safe = "void run(int skip){ /* 中文 */ void *p=malloc(8); if(skip){ free(p); return; } free(p); }"
        self.assertFalse(self.risks(safe))

    def test_inline_two_resources(self):
        risks = self.risks("void f(){ void *p=malloc(1); void *q=malloc(2); free(q); free(p); }")
        self.assertFalse(risks)

    def test_forward_transforms(self):
        for args in ("b,a", "a,a", "a,b*2", "a,0"):
            code = ("static int pack(int a,int b){ return a+b; }\n"
                    "static int adapt(int a,int b){ return pack("+args+"); }\n"
                    "int main(){ return adapt(3,4); }")
            with self.subTest(args=args):
                self.assertNotIn("single_use_forwarder", {f["rule_id"] for f in self.review(code)["findings"]})

    def test_signal_controls(self):
        code = """function read(events) {
          // try {} catch (error) {}
          const doc = "Promise.all(items.map(x => f(x)))";
          events.on("open", run);
          return () => events.off("open", run);
        }"""
        self.assertFalse(self.review(code, "js")["signals"])

    def test_generic_and_inheritance_controls(self):
        code = """class Box<T> { value: T; }
        class B extends Box<number> {}
        class C extends B { status = 4; }
        class D extends C {}"""
        self.assertFalse(self.review(code, "ts")["signals"])

    def test_python_immutable_default(self):
        self.assertFalse(self.review("def get(key, options=()): return options", "py")["signals"])

    def test_alias(self):
        self.assertFalse(self.risks("void f(){\n char *p=malloc(8);\n char *q=p;\n free(q);\n}"))

    def test_double(self):
        self.assertIn("double_release_candidate", self.risks("void f(){\n char *p=malloc(8);\n free(p);\n free(p);\n}"))

    def test_array(self):
        self.assertIn("release_mismatch", self.risks("void f(){\n int *p=new int[8];\n delete p;\n}", "cpp"))

    def test_lock(self):
        self.assertIn("blocking_under_lock", self.risks("void f(){\n pthread_mutex_lock(&mu);\n sleep(5);\n pthread_mutex_unlock(&mu);\n}"))

    def test_forward(self):
        code = "int inner(int x){return x;}\nstatic int proxy(int x){return inner(x);}\nint main(){return proxy(3);}"
        def ids():
            return {f["rule_id"] for f in self.review(code)["findings"]}
        self.assertIn("single_use_forwarder", ids())
        self.args.policy = self.source("policy.json", '{"boundaries":["sample.c"]}')
        self.assertNotIn("single_use_forwarder", ids())

    def test_layers(self):
        self.source("src/domain/d.c", '#include "../driver/a.h"\nint d(void){return a();}\n')
        self.source("src/driver/a.h", "int a(void);\n")
        self.args.policy = str(Path(__file__).with_name("policy.json"))
        self.args.model = str(Path(__file__).with_name("example.json"))
        data = scan(self.args, self.root)
        self.assertIn("forbidden_dependency", {f["rule_id"] for f in data["findings"]})
        self.assertIn("layer_violation", {f["rule"] for f in data["architecture"]["candidates"]})
        cmd = [self.args.binary, "--dir", str(self.root), "--policy", self.args.policy, "--focus", "src/driver"]
        trimmed = json.loads(subprocess.check_output(cmd))
        self.assertEqual(2, trimmed["summary"]["modules"])
        self.assertFalse(any(f["loc"]["file"].startswith("src/domain") for f in trimmed["findings"]))

    def test_git(self):
        self.source("a.py", "def foo(x):\n    return x\n\ndef bar():\n    return foo(4)\n")
        def git(*args):
            subprocess.run(["git", "-C", self.root, *args], check=True, capture_output=True)
        git("init")
        git("add", ".")
        git("-c", "user.name=fixture", "-c", "user.email=a@example.org", "commit", "-m", "fixture")
        self.source("a.py", "def foo(x):\n    return x+1\n\ndef bar():\n    return foo(4)\n")
        delta = compare(baseline(self.args, self.root), scan(self.args, self.root), 3)
        self.assertIn("returns", delta["changes"]["a.py::foo"])
        self.assertEqual(1, delta["impact"]["a.py::bar"])

    def test_reachability(self):
        edges = [("b","a"), ("a","b"), ("c","b")]
        self.assertEqual({"a":0, "b":1}, reachable(edges, ["a"], 1))

    def test_unreachable(self):
        data = self.review("int f(){\n return 1;\n return 2;\n}")
        self.assertIn("unreachable_candidate", {f["rule_id"] for f in data["findings"]})


if __name__ == "__main__":
    unittest.main()
