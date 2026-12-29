"""Read only fixed inputs and handwritten oracles. The process executes once per language."""
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parent
DATA = ROOT / "cases"


def read_cases():
    keys = (DATA / "requests.txt").read_text().split()
    if len(set(keys)) != 100 or len(keys) != 100 or any(len(k) != 2 or not k.isdigit() for k in keys):
        raise ValueError("request manifest")
    names, profiles, rows = set(), set(), []
    for file in ("routes.txt", "sessions.txt"):
        for line in (DATA / file).read_text().splitlines():
            left, right = line.split("|")
            name, reserve, channels, *events = left.split()
            if name in names or len(reserve) != 1 or len(channels) != 10 or set(reserve+channels)-set("0123456789FX"):
                raise ValueError(name)
            names.add(name)
            if file == "routes.txt":
                if events or (reserve, channels) in profiles or [len(x) for x in right.split()] != [10]*10:
                    raise ValueError(name)
                profiles.add((reserve, channels))
                events = keys
            expected = "".join(right.split())
            if len(events) != len(expected) or set(expected)-set("PBQUDCKE"):
                raise ValueError(name)
            rows.append((name, reserve, channels, events, expected))
    if len(profiles) != 100 or len(rows) != 150:
        raise ValueError("missing fixtures")
    return rows


def run(command):
    rows = read_cases()
    payload = "".join(" ".join([b, cap, *ops])+"\n" for _, b, cap, ops, _ in rows)
    proc = subprocess.run(command, input=payload, text=True, capture_output=True, timeout=60)
    if proc.returncode:
        raise SystemExit(proc.stderr or proc.returncode)
    results = proc.stdout.splitlines()
    if len(results) != len(rows):
        raise SystemExit(f"received {len(results)} lines, expected {len(rows)}")
    errors = []
    for (name, _, _, ops, expected), result in zip(rows, results):
        if len(result) != len(expected):
            errors.append((name, "length", len(expected), len(result)))
            continue
        for step, (op, want, got) in enumerate(zip(ops, expected, result), 1):
            if want != got:
                errors.append((name, step, op, want, got))
    if errors:
        raise SystemExit(f"{len(errors)} differences: {errors[:20]}")
    print(command[0], "10000 route cells,",len(rows)-100,"independent session traces passed")


if __name__ == "__main__":
    run(sys.argv[1:])
