"""ARCHITECTURE.md's map, read from the code: the layer of each Python file (core, a feature, the top), what it
imports of PR Watch, and the imports the rules forbid. tests/test_layers.py holds the code to the rules;
tests/changed.py reads the same map backwards (which tests cover a change).

    core       bin/core/: imports only core
    features   bin/<name>/ with an api.py: import core, their own modules, and another feature's api only
    top        every other file of bin/ and dashboard/: may import anything, but a feature only through its api
and no two features import each other's api round in a circle."""
import ast
import glob
import os

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
CORE = "core"
PATTERNS = ("bin/*.py", "bin/*/*.py", "bin/*/*/*.py", "dashboard/*.py")


def features(repo=REPO):
    """The features' names: each folder bin/<name>/ with an api.py."""
    return sorted(os.path.basename(os.path.dirname(path)) for path in glob.glob(os.path.join(repo, "bin", "*", "api.py")))


def sources(repo=REPO):
    """{path from the repo: its source}: every Python file of bin/ (core's and the features' folders too) and
    dashboard/."""
    found = {}
    for pattern in PATTERNS:
        for path in glob.glob(os.path.join(repo, pattern)):
            with open(path, encoding="utf-8") as source:
                found[os.path.relpath(path, repo)] = source.read()
    return found


def tops(paths):
    """The top's module names: bin/<name>.py and dashboard/<name>.py, as an import names them."""
    return {os.path.splitext(path.split("/")[1])[0] for path in paths if path.count("/") == 1}


def layer(path, names):
    """(layer, feature) of a file: ("core", None), ("feature", its name) or ("top", None). names: the features'."""
    parts = path.split("/")
    if parts[0] == "bin" and len(parts) > 2:
        if parts[1] == CORE:
            return "core", None
        if parts[1] in names:
            return "feature", parts[1]
    return "top", None


def imports(source, path=""):
    """[(line, dotted name)]: each absolute import of the file, also one inside a function, as the name it reaches:
    "prwatch", "core.clock", "errors.api.report" (from errors.api import report), "errors.records" (from errors
    import records). A relative import stays inside its own package: left out."""
    found = []
    for node in ast.walk(ast.parse(source, path)):
        if isinstance(node, ast.Import):
            found += [(node.lineno, alias.name) for alias in node.names]
        elif isinstance(node, ast.ImportFrom) and not node.level and node.module:
            found += [(node.lineno, f"{node.module}.{alias.name}") for alias in node.names]
    return found


def target(name, names, top):
    """What an imported name reaches: (layer, feature, part) for PR Watch's own, part being the feature's module
    ("api", "records"; None for the package itself); None for the standard library and the tests' modules."""
    parts = name.split(".")
    if parts[0] == CORE:
        return "core", None, None
    if parts[0] in names:
        return "feature", parts[0], parts[1] if len(parts) > 1 else None
    if parts[0] in top:
        return "top", None, None
    return None


def edges(files, names):
    """{feature: the other features whose api it imports}."""
    top, found = tops(files), {name: set() for name in names}
    for path, source in files.items():
        kind, feature = layer(path, names)
        for _, name in imports(source, path):
            reached = target(name, names, top)
            if kind == "feature" and reached and reached[0] == "feature" and reached[1] != feature:
                found[feature].add(reached[1])
    return found


def broken(path, kind, feature, reached):
    """Why an import breaks the rules, or None."""
    to, other, part = reached
    if kind == "core" and to != "core":
        return "core imports up: core imports only core"
    if kind == "feature" and to == "top":
        return f"the feature {feature} imports the top: a feature gets what it needs from the host or core"
    if to == "feature" and other != feature and part != "api":
        return f"reaches into the feature {other}'s insides: only {other}.api"
    return None


def cycles(graph):
    """Each circle of features importing each other's api, once: ["a", "b", "a"]."""
    found, seen = [], set()

    def walk(node, trail):
        for following in sorted(graph.get(node, ())):
            if following in trail:
                circle = trail[trail.index(following):] + [following]
                key = frozenset(circle)
                if key not in seen:
                    seen.add(key)
                    found.append(circle)
            else:
                walk(following, trail + [following])
    for start in sorted(graph):
        walk(start, [start])
    return found


def violations(files=None, names=None):
    """["path:line: name: why"] for every import the rules forbid, then "circle: a -> b -> a" for each cycle."""
    files = sources() if files is None else files
    names = features() if names is None else names
    top, found = tops(files), []
    for path, source in sorted(files.items()):
        kind, feature = layer(path, names)
        for line, name in imports(source, path):
            reached = target(name, names, top)
            why = reached and broken(path, kind, feature, reached)
            if why:
                found.append(f"{path}:{line}: {name}: {why}")
    return found + ["circle: " + " -> ".join(circle) for circle in cycles(edges(files, names))]
