"""Explain observed dependency structure without inventing extension requirements."""
from collections import defaultdict, deque


def design(facts, model):
    layers = model.get("layers", {})
    routes = defaultdict(set)
    groups = defaultdict(set)
    issues = []
    signatures = defaultdict(set)

    def group(path):
        matches = [(len(p), name) for name, spec in layers.items()
                   for p in spec["paths"] if path == p or path.startswith(p+"/")]
        return max(matches)[1] if matches else path.split("/")[0]

    for m in facts["modules"]:
        groups[group(m["id"])].add(m["id"])
    for ref in facts["refers"]:
        if ref["resolved"]:
            signatures[ref["from_module"]].add(ref["to_module"])
    for path, targets in signatures.items():
        a = group(path)
        for target in sorted(targets):
            b = group(target)
            if a == b:
                continue
            routes[a].add(b)
            if a in layers and b not in layers[a].get("allow", []):
                issues.append(dict(rule="layer_violation", source=path, target=target,
                                   advice=f"将对 {b} 的操作移至有权访问的调用层，优先复用已有入口。"))
    for source, direct in sorted(routes.items()):
        for dest in sorted(direct):
            queue = deque([(dest, [source, dest])])
            seen = {dest}
            while queue:
                current, trail = queue.popleft()
                if current == source:
                    if source == min(trail):
                        issues.append(dict(rule="layer_cycle", path=trail,
                                           advice="核对反向依赖。先移动共享数据定义或上移编排，仅在确有替换需求时提取接口。"))
                    break
                for nxt in sorted(routes.get(current, set())-seen):
                    seen.add(nxt)
                    queue.append((nxt, trail+[nxt]))
    callers, outgoing = defaultdict(set), defaultdict(set)
    for c in facts["calls"]:
        if c.get("target"):
            outgoing[c["caller"]].add(c["target"])
            callers[c["target"]].add(c["caller"])
    wrappers = set()
    for f in facts["funcs"]:
        key = f"{f['file']}:{f['start']}:{f['qualified']}"
        if f["is_public"] or f["in_test_module"] or f["in_trait_impl"] or f["branches"]:
            continue
        if f["code_lines"] <= 4 and len(callers[key]) == len(outgoing[key]) == 1:
            if group(f["file"]) not in model.get("preserve", []):
                wrappers.add(key)
    for start in sorted(wrappers):
        if callers[start] & wrappers:
            continue
        chain = [start]
        while chain[-1] in wrappers:
            nxt = next(iter(outgoing[chain[-1]]))
            if nxt in chain:
                break
            chain.append(nxt)
        if len(chain) >= 3:
            issues.append(dict(rule="delegation_chain_candidate", path=chain,
                               advice="逐层核对转换、隔离、副作用和测试接缝。仅合并未承担独立职责的转发层。"))
    return dict(groups={k:sorted(v) for k,v in groups.items()},
                edges={k:sorted(v) for k,v in routes.items()}, candidates=issues)
