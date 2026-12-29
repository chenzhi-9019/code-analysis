"""Optional compiler facts. Never replay compile database commands or load project plugins."""
from pathlib import Path


def extract(root, files, library, includes):
    from clang import cindex as ci
    ci.Config.set_library_file(library)
    index = ci.Index.create()
    out = {}
    for path in sorted(files):
        if Path(path).suffix.lower() not in {".c", ".cc", ".cpp", ".cxx", ".h", ".hpp"}:
            continue
        args = ["-x", "c" if path.endswith(".c") else "c++"] + ["-I"+i for i in includes]
        unit = index.parse(str(root / path), args=args)
        rows = []
        stack = [unit.cursor]
        while stack:
            node = stack.pop()
            if node.location.file and Path(node.location.file.name) != root/path:
                continue
            if node.location.file and node.kind.name in {
                    "CLASS_DECL", "STRUCT_DECL", "CXX_BASE_SPECIFIER", "CXX_METHOD",
                    "FUNCTION_DECL", "FIELD_DECL", "CONSTRUCTOR", "DESTRUCTOR",
                    "VAR_DECL", "CALL_EXPR", "CXX_NEW_EXPR", "CXX_DELETE_EXPR",
                    "CXX_THROW_EXPR", "CXX_CATCH_STMT", "DECL_REF_EXPR", "MEMBER_REF_EXPR"}:
                target = node.referenced
                rows.append(dict(kind=node.kind.name, line=node.location.line,
                                 name=node.spelling, type=node.type.spelling,
                                 usr=node.get_usr(), target=target.get_usr() if target else None))
            stack.extend(reversed(list(node.get_children())))
        out[path] = dict(nodes=rows, diagnostics=[d.spelling for d in unit.diagnostics])
    return out
