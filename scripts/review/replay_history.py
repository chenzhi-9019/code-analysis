"""Replay checked-in source snapshots in an isolated local Git directory."""
from pathlib import Path
import os
import shutil
import subprocess
from tempfile import TemporaryDirectory
from types import SimpleNamespace

from index import compare, scan


def replay(binary, folder, sensitivity):
    expected = [["codec.py", "queue.py", 5, 5], ["codec.py", "timeout.py", 5, 5]]
    with TemporaryDirectory() as temp:
        base = Path(temp).resolve()
        root = base / "working"
        root.mkdir()
        # Avoid inherited index paths and hooks, including when run from CI or pre-commit.
        env = {k:v for k,v in os.environ.items() if not k.upper().startswith("GIT_")}
        env.update(GIT_CONFIG_NOSYSTEM="1", GIT_CONFIG_GLOBAL=os.devnull)
        empty = base / "empty"
        empty.mkdir()

        def git(*args):
            subprocess.run(["git", "-c", f"core.hooksPath={empty}", "-c", "user.name=Fixture",
                            "-c", "user.email=test@example.invalid", *args],
                           cwd=root, env=env, capture_output=True, check=True)

        git("init", f"--template={empty}")
        steps = sorted(folder.iterdir())
        if len(steps) != 10:
            raise ValueError("expected ten historical snapshots")
        options = SimpleNamespace(binary=binary, policy=None, model=None, libclang=None)
        previous = None
        movements = []
        for i, step in enumerate(steps, 1):
            for path in sorted(step.glob("*.py")):
                shutil.copyfile(path, root / path.name)
            if i <= 8:
                git("add", "--", ".")
                git("commit", "-m", step.name)
            current = scan(options, root, history=8, sensitivity=sensitivity)
            if current["summary"]["incomplete"]:
                raise ValueError(f"incomplete scan: {step.name}")
            if previous is not None and i <= 8:
                movements.append(compare(previous, current, 2)["changes"])
            if i == 8:
                baseline = current
            elif i == 9:
                partial = compare(baseline, current, 2)
            elif i == 10:
                complete = compare(baseline, current, 2)
            previous = current

        if partial["cochange_candidates"] != expected or complete["cochange_candidates"]:
            raise ValueError("unexpected cochange evidence")
        if set(movements[-2]) != {"preferences.py::display"} or set(movements[-1]) != {"preferences.py::save"}:
            raise ValueError("expected independent changes in display and persistence")
        return {"history": baseline["summary"]["history"], "separate_changes": movements[-2:],
                "partial": partial["cochange_candidates"], "complete": complete["cochange_candidates"]}
