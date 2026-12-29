"""Bounded CFG traversal over v3 call sites. Reports witnesses, never executes targets."""
import re
from collections import defaultdict, deque
from definite import check

DEFAULT = {
    "new": ["delete"], "new[]": ["delete[]"],
    "malloc": ["free"], "calloc": ["free"], "fopen": ["fclose"],
    "socket": ["close", "closesocket"], "open": ["close"],
    "CreateSession": ["DestroySession"], "StartTimer": ["StopTimer"],
    "RegisterCallback": ["UnregisterCallback"],
    "pthread_mutex_lock": ["pthread_mutex_unlock"], "lock": ["unlock"]
}


def argument(line, name):
    m = re.search(r"\b" + re.escape(name) + r"\s*\(\s*&?([\w.]+)", line)
    return m[1] if m else ""


def examine(facts, sources, config):
    pairs = {**DEFAULT, **config.get("resources", {})}
    transfers = set(config.get("transfers", []))
    blocking = set(config.get("blocking", ["sleep", "recv", "accept", "wait", "join"]))
    calls = defaultdict(list)
    for call in facts["calls"]:
        calls[call["caller"], call["line"]].append(call)
    findings, limited, order, emitted = [], set(), {}, set()
    flows = {f["function"]: f for f in facts.get("flows", [])}
    owners = {f"{f['file']}:{f['start']}:{f['qualified']}": f for f in facts["funcs"]}
    # A callee releasing a named formal on its only statement is a direct release summary.
    summaries = {}
    for key, flow in flows.items():
        if key not in owners or len(flow["blocks"]) != 1:
            continue
        owner = owners[key]
        line = flow["blocks"][0]["line"]
        ops = calls[key, line]
        if len(ops) == 1 and owner["parameters"]:
            arg = argument(sources[owner["file"]][line-1], ops[0]["name"])
            if arg and owner["parameters"][0].split(":")[0] == arg:
                summaries[key] = ops[0]["name"]

    for key, flow in flows.items():
        if key not in owners or flow["entry"] is None:
            continue
        file = owners[key]["file"]
        findings.extend(check(flow, sources[file], file))
        blocks = flow["blocks"]
        queue = deque([(flow["entry"], (), (), ())])
        visited = set()

        def emit(rule, var, path, origin):
            token = (key, rule, var, path[-1], origin)
            if token not in emitted:
                emitted.add(token)
                findings.append(dict(rule=rule, symbol=key, file=file, resource=var,
                                     origin=origin, path=path, confidence="low"))

        while queue:
            idx, state, bindings, trail = queue.popleft()
            if (idx, state, bindings) in visited:
                continue
            if len(visited) >= 4096 or len(trail) >= 256:
                limited.add(key)
                break
            visited.add((idx, state, bindings))
            held, aliases = dict(state), dict(bindings)
            b = blocks[idx]
            line = b["line"]
            path = trail + (line,)
            text = sources[file][line-1]
            operations = calls[key, line]
            if b.get("byte_range"):
                start, end = b["byte_range"]
                text = text.encode("utf8")[start:end].decode("utf8")
                operations = [op for op in operations if start < op["column"] <= end]
            text = text.strip()
            if b["kind"] in ("declaration", "expression_statement", "local_variable_declaration"):
                alloc = re.search(r"\b(\w+)\s*=\s*new\s+[\w:]+\s*(\[)?", text)
                delete = re.match(r"delete\s*(\[\])?\s*(\w+)\s*;", text)
                if alloc and file.endswith((".cpp",".cc",".cxx",".hpp")):
                    held[alloc[1]] = ("new[]" if alloc[2] else "new", line, False)
                if delete:
                    variable = aliases.get(delete[2], delete[2])
                    if variable in held:
                        kind, origin, closed = held[variable]
                        if ("delete[]" if delete[1] else "delete") not in pairs[kind]:
                            emit("release_mismatch", variable, path, origin)
                        if closed:
                            emit("double_release_candidate", variable, path, origin)
                        held[variable] = (kind, origin, True)
            else:
                delete = None
            alias = re.search(r'\b(\w+)\s*=\s*(\w+)\s*;?$', text)
            if alias:
                aliases[alias[1]] = aliases.get(alias[2], alias[2])
            for name in b["uses"]:
                var = aliases.get(name, name)
                if var in held and held[var][2] and not operations and not delete:
                    emit("use_after_release_candidate", var, path, held[var][1])
            for c in sorted(operations, key=lambda x: x["column"]):
                name = c["name"]
                op = summaries.get(c.get("target"), name)
                raw = argument(text, name) or c["receiver"]
                var = aliases.get(raw, raw)
                locks = {v: x for v, x in held.items() if x[0] in ("lock", "pthread_mutex_lock") and not x[2]}
                if name in config.get("must_check", []) and b["kind"] == "expression_statement" and "=" not in text:
                    emit("ignored_result_candidate", name, path, line)
                if name in blocking:
                    for lock, info in locks.items():
                        emit("blocking_under_lock", lock, path, info[1])
                if name in pairs:
                    found = re.search(r'\b(\w+)\s*(?::=|=)\s*(?:[\w.]+\.)?'+re.escape(name)+r'\s*\(', text)
                    if found and name not in ("lock", "pthread_mutex_lock"):
                        var = found[1]
                        aliases.pop(var, None)
                    elif name not in ("lock", "pthread_mutex_lock", "RegisterCallback", "StartTimer"):
                        continue
                    if not var:
                        continue
                    if name in ("lock", "pthread_mutex_lock"):
                        for lock in locks:
                            if (var, lock) in order and lock != var:
                                emit("lock_order_candidate", var, path, order[var, lock])
                            order[lock, var] = (key, line)
                    if var in held and not held[var][2]:
                        emit("reacquire_candidate", var, path, held[var][1])
                    held[var] = (name, line, False)
                elif var in held:
                    kind, origin, closed = held[var]
                    if op in pairs[kind]:
                        if closed:
                            emit("double_release_candidate", var, path, origin)
                        held[var] = (kind, origin, True)
                    elif name in transfers:
                        held.pop(var)
                    elif closed:
                        emit("use_after_release_candidate", var, path, origin)
            if not b["successors"]:
                for var, (kind, origin, closed) in held.items():
                    if not closed and not re.search(r'\breturn\s+'+re.escape(var)+r'\b', text):
                        emit("resource_exit_candidate", var, path, origin)
            for nxt in b["successors"]:
                queue.append((nxt, tuple(sorted(held.items())), tuple(sorted(aliases.items())), path))
    return findings, sorted(limited), summaries
