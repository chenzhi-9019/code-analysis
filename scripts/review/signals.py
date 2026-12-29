"""Low-confidence structural evidence. No project imports or execution."""
import ast
from collections import defaultdict
import re

# Mask literals and comments without moving line numbers or braces.
TOKEN = re.compile(r"""//[^\n]*|/\*[\s\S]*?(?:\*/|\Z)|"(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*'|`(?:\\.|[^`\\])*`""")


def mask(text):
    def blank(m):
        return ''.join('\n' if c == '\n' else ' ' for c in m[0])
    return TOKEN.sub(blank, text)


def python_signals(code, emit):
    try:
        root = ast.parse(code)
    except (SyntaxError, ValueError, RecursionError):
        return
    for node in ast.walk(root):
        if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef)):
            defaults = node.args.defaults + node.args.kw_defaults
            if any(isinstance(d, (ast.List, ast.Dict, ast.Set)) for d in defaults):
                emit(node.lineno, "mutable_default", "可变默认值跨调用共享，核对生命周期")
        elif isinstance(node, ast.Global):
            emit(node.lineno, "global_binding", "核对全局绑定是否应由实例持有")
        elif isinstance(node, ast.Attribute):
            cursor = node
            for _ in range(4):
                if not isinstance(cursor, ast.Attribute):
                    break
                cursor = cursor.value
            else:
                if isinstance(cursor, ast.Name):
                    emit(node.lineno, "message_chain", "连续穿透四层属性，核对数据所有权")


def classes(code, emit):
    # Pair braces once, including nested methods and anonymous blocks.
    stack, ends, parents = [], {}, {}
    for match in re.finditer(r'[{}]', code):
        if match[0] == '{':
            stack.append(match.start())
        elif stack:
            ends[stack.pop()] = match.start()
    for m in re.finditer(r'\bclass\s+(\w+)([^{};]*)\{', code):
        start = m.end()-1
        if start not in ends:
            continue
        body = code[start+1:ends[start]]
        line = code.count('\n', 0, m.start()) + 1
        name, header = m.groups()
        parent = re.search(r'\bextends\s+(\w+)', header)
        if parent and not body.strip():
            parents[name] = (parent[1], line)
        generic = re.match(r'\s*<([\w,\s]+)>', header)
        if generic:
            unused = set(re.findall(r'\w+', generic[1])) - set(re.findall(r'\w+', body + header[generic.end():]))
            if unused:
                emit(line, 'unused_type_parameters', '类型参数未参与契约 ' + ', '.join(sorted(unused)))
        if re.search(r'\bstatic\s+'+re.escape(name)+r'\s+\w+\s*=\s*new\s+'+re.escape(name)+r'\s*\(', body):
            emit(line, 'mutable_singleton', '静态自实例字段可重赋值，核对共享状态')
        if re.fullmatch(r'\s*constructor\s*\(\s*public\s+\w+\s*:\s*(?:string|number|boolean)\s*\)\s*\{\s*\}\s*', body):
            emit(line, 'primitive_shell', '只有一个公开原始值，核对是否需要独立身份')
        if re.search(r'\bimplements\b', header) and len(re.findall(r'\{\s*throw\b', body)) >= 2:
            emit(line, 'throwing_implementation', '多个接口方法直接抛出异常，核对接口拆分')
        if re.fullmatch(r'\s*(?:public\s+)?(\w+)\s+\w+\s*\(\s*\)\s*\{\s*return\s+new\s+\1\s*\(\s*\)\s*;\s*\}\s*', body):
            emit(line, 'construction_proxy', '唯一操作是无参构造，检查是否承担替换或隔离责任')
        if len(re.findall(r'\breturn\s+\w+\s*;', body)) >= 2 and parent:
            identities = re.findall(r'\(\s*\w+\s+(\w+)\s*\)\s*\{\s*return\s+\1\s*;\s*\}', body)
            if len(identities) >= 2:
                emit(line, 'identity_hooks', '多个继承钩子原样返回入参')
    for name, (_, line) in parents.items():
        seen = set()
        while name in parents and name not in seen and len(seen) < 3:
            seen.add(name)
            name = parents[name][0]
        if len(seen) == 3 and name not in seen:
            emit(line, 'empty_inheritance', '连续三层空子类，核对层级是否有独立职责')


def javascript(body, line, emit):
    checks = [
        (r'\breturn\s+JSON\.parse\([^;]+?\)\s+as\s+\w+', 'unchecked_json_cast', '直接断言外部 JSON 类型，核对边界验证'),
        (r'\?\s*([\w.]+\s*[*+/-]\s*\w+)\s*:\s*\1\s*;', 'identical_branches', '两个策略分支计算相同'),
        (r'\bcatch\s*(?:\([^)]*\))?\s*\{\s*\}', 'empty_catch', '异常处理块为空，检查失败可见性'),
        (r'\bfor\s*\(\s*;\s*;\s*\)[\s\S]*?catch\s*\([^)]*\)\s*\{\s*continue\s*;\s*\}', 'retry_spin', '无限循环出错后立即重试，核对退避和终止条件'),
        (r'\bPromise\.all\(\s*\w+\.map\(', 'unbounded_fanout', '一次调度整个集合，核对并发预算'),
        (r'\.map\(\s*\w+\s*=>\s*\w+\.find\(', 'nested_lookup', '逐项线性查找，核对能否按键索引'),
        (r'\bawait\s+(\w+)\.(?:mark\w+|save|insert|update|delete)\([^;]*\);\s*await\s+(?!\1\.)\w+\.(?:publish|send|emit)\(', 'dual_write', '写入后跨对象发送，核对事务发件箱或补偿'),
        (r'\bawait\s+(\w+)\.\w+\([^;]*\);\s*(?:const|let)\s+\w+\s*=\s*await\s+\1\.\w+\([^;]*\);\s*return\s+\1\.\w+\(', 'serial_calls', '同一客户端连续三次调用，核对故障传播和延迟'),
    ]
    for pattern, rule, advice in checks:
        if re.search(pattern, body):
            emit(line, rule, advice)
    for receiver in set(re.findall(r'\b(\w+)\.on\(', body)):
        if not re.search(r'\b'+re.escape(receiver)+r'\.(?:off|removeListener)\(', body):
            emit(line, 'listener_lifetime', '当前函数未见配对注销，核对外部生命周期')


def detect(facts, sources):
    results = []
    functions = defaultdict(list)
    for f in facts["funcs"]:
        functions[f["file"]].append(f)
    for path, lines in sources.items():
        def emit(line, rule, advice):
            results.append(dict(file=path, line=line, rule=rule, advice=advice, confidence='low'))
        source = '\n'.join(lines)
        if path.endswith('.py'):
            python_signals(source, emit)
        if path.endswith(('.java', '.ts', '.js', '.tsx', '.jsx')):
            code = mask(source)
            classes(code, emit)
            if not path.endswith('.java'):
                clean = code.split('\n')
                for f in functions[path]:
                    javascript('\n'.join(clean[f['start']-1:f['end']]), f['start'], emit)
    return sorted(results, key=lambda r: (r['file'], r['line'], r['rule']))
