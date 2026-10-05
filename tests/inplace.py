"""The tests' writes, in place, of a file a running app reads: the clock file (PR_WATCH_NOW=<file>), the fake gh's
fixtures/flaky.json and its other fixtures. Written in place (truncate, then write), a dashboard, watcher or fake gh
that read it between the two found it empty or half (471b116: a fixture the fake gh wrote back over the test's change;
9673fa8: a clock read empty). They go through tests/sandbox.py, written whole, under the fake gh's lock where it reads
them: set_clock(), box.flaky(), box.change_fixture() (box.repo(), box.hosts()). found() names every other one, file
and line, for test_architecture's guard."""
import ast
import glob
import os
import re

ONE_WAY = "sandbox.py"                                   # the helpers themselves
READ_IN_PLACE = re.compile(r"flaky\.json|[\"']fixtures[\"']|PR_WATCH_NOW|\bclock\b|[\"']now[\"']")
WRITE_MODE = re.compile(r"[wax+]")
COPIES = {"copy", "copy2", "copyfile"}                   # shutil's: they write their target in place too
REMOVES = {"remove", "unlink"}                           # os's: a fake gh that read the file writes it back after
SCOPES = (ast.FunctionDef, ast.AsyncFunctionDef, ast.ClassDef)


def found(folder):
    """["tests/test_x.py:12: with open(clock, "w") as out:", …] for every test module in `folder` but sandbox.py."""
    hits = []
    for path in sorted(glob.glob(os.path.join(folder, "*.py"))):
        if os.path.basename(path) != ONE_WAY:
            with open(path, encoding="utf-8") as source:
                hits += writes(source.read(), os.path.relpath(path, os.path.dirname(folder)))
    return hits


def writes(text, name):
    """The in-place writes in one module's `text` whose target names a clock file, flaky.json or a fixture: in the
    target itself, or in what a name in it was set to: a variable in the functions around the write or on the
    module's own lines, self.<x> anywhere in its class."""
    module = Module(text)
    hits = []
    for call, chain in module.calls:
        target = written(call)
        if target is None:
            continue
        names = {key(node) for node in ast.walk(target)} - {None}
        said = [module.source(target)] + [value for each in names for value in module.values(each, chain)]
        if READ_IN_PLACE.search(" ".join(said)):
            hits.append(f"{name}:{call.lineno}: {module.lines[call.lineno - 1].strip()}")
    return hits


def written(call):
    """The file a call writes in place: open(x, "w"), x.write_text(…), x.write_bytes(…), shutil.copy(…, x); or
    takes away outside the fake gh's lock: os.remove(x)."""
    func = call.func
    if isinstance(func, ast.Name) and func.id == "open" and call.args:
        modes = call.args[1:2] + [k.value for k in call.keywords if k.arg == "mode"]
        if any(isinstance(m, ast.Constant) and isinstance(m.value, str) and WRITE_MODE.search(m.value) for m in modes):
            return call.args[0]
    if isinstance(func, ast.Attribute) and func.attr in ("write_text", "write_bytes"):
        return func.value
    if isinstance(func, ast.Attribute) and func.attr in COPIES and isinstance(func.value, ast.Name) \
            and func.value.id == "shutil" and len(call.args) > 1:
        return call.args[1]
    if isinstance(func, ast.Attribute) and func.attr in REMOVES and isinstance(func.value, ast.Name) \
            and func.value.id == "os" and call.args:
        return call.args[0]
    return None


def key(expression):
    """The name a value is kept under: x, or self.x."""
    if isinstance(expression, ast.Name):
        return expression.id
    if isinstance(expression, ast.Attribute) and isinstance(expression.value, ast.Name) and expression.value.id == "self":
        return "self." + expression.attr
    return None


def pairs(node):
    """(where, value) for what a statement sets: =, a for, a with … as."""
    if isinstance(node, ast.Assign):
        found_pairs = [(target, node.value) for target in node.targets]
    elif isinstance(node, ast.AnnAssign) and node.value is not None:
        found_pairs = [(node.target, node.value)]
    elif isinstance(node, (ast.For, ast.comprehension)):
        found_pairs = [(node.target, node.iter)]
    elif isinstance(node, ast.withitem) and node.optional_vars is not None:
        found_pairs = [(node.optional_vars, node.context_expr)]
    else:
        return []
    out = []
    for into, value in found_pairs:
        if isinstance(into, ast.Tuple) and isinstance(value, ast.Tuple) and len(into.elts) == len(value.elts):
            out += zip(into.elts, value.elts)
        else:
            out += [(each, value) for each in (into.elts if isinstance(into, ast.Tuple) else [into])]
    return out


class Module:
    """One walk of a module: its calls and every value set to a name, each with the functions and classes around it
    (innermost first; () on the module's own lines)."""

    def __init__(self, text):
        self.lines = text.splitlines()
        self.raw = [line.encode() for line in self.lines]   # the columns ast gives count bytes
        self.calls, self.sets = [], {}
        self.walk(ast.parse(text), ())

    def walk(self, node, chain):
        for child in ast.iter_child_nodes(node):
            if isinstance(child, ast.Call):
                self.calls.append((child, chain))
            for into, value in pairs(child):
                if key(into):
                    self.sets.setdefault(key(into), []).append((value, chain))
            self.walk(child, ((child,) + chain) if isinstance(child, SCOPES) else chain)

    def source(self, node):
        """The node's own text (ast.get_source_segment splits the whole module at every call)."""
        rows = self.raw[node.lineno - 1:node.end_lineno]
        if len(rows) == 1:
            return rows[0][node.col_offset:node.end_col_offset].decode()
        return b"\n".join([rows[0][node.col_offset:], *rows[1:-1], rows[-1][:node.end_col_offset]]).decode()

    def values(self, name, chain):
        """What `name` was set to where the write can see it."""
        if name.startswith("self."):
            classes = [scope for scope in chain if isinstance(scope, ast.ClassDef)][:1]
            seen = lambda where: bool(classes) and classes[0] in where
        else:
            functions = {scope for scope in chain if not isinstance(scope, ast.ClassDef)}
            seen = lambda where: not where or where[0] in functions
        return [self.source(value) for value, where in self.sets.get(name, []) if seen(where)]
