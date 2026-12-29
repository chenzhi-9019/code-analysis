"""Definite assignment and error-path candidates in the represented local CFG."""
from collections import deque
import re


def check(flow, lines, filename):
    blocks = flow["blocks"]
    if flow["entry"] is None:
        return []
    uninitialized = {}
    for i, b in enumerate(blocks):
        line = lines[b["line"]-1].strip()
        if b["kind"] in {"declaration", "local_variable_declaration", "lexical_declaration", "let_declaration"}:
            match = re.fullmatch(r"(?:int|char|float|double|bool|long|short|let|let mut)\s+(\w+)\s*(?::\s*\w+)?;", line)
            if match:
                uninitialized[i] = match[1]
    result = []
    for origin, var in uninitialized.items():
        seen = set()
        queue = deque([(origin, [])])
        while queue:
            idx, trail = queue.popleft()
            if idx in seen:
                continue
            seen.add(idx)
            block = blocks[idx]
            path = trail+[block["line"]]
            if idx != origin:
                if var in block["uses"]:
                    result.append(dict(rule="possibly_uninitialized", symbol=flow["function"], file=filename,
                                       resource=var, origin=blocks[origin]["line"], path=path, confidence="low"))
                    break
                if var in block["defines"]:
                    continue
            queue.extend((n, path) for n in block["successors"])
    return result
