"""ARCHITECTURE.md's map, read from the code: the layer of each Python file (core, a feature, the top), what it
imports of PR Watch, and the imports the rules forbid. tests/test_layers.py holds the code to the rules;
tests/changed.py reads the same map backwards (which tests cover a change).

    core       bin/core/: imports only core
    features   bin/<name>/ with an api.py: import core, their own modules, and another feature's api only
    top        every other file of bin/ and dashboard/: may import anything, but a feature only through its api
and no two features import each other's api round in a circle. An add-on is a feature whose api.py names NEEDS, the
features it needs (api.py's POINTS are the hook points it offers, named after it); it:
    imports another feature's api only if that feature is in its NEEDS, and hooks only its needs' points
    stands on needs two levels deep at most (an add-on of an add-on of a feature)
    needs no circle of features"""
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


def declared(files):
    """{feature: (its NEEDS, the points it offers)}, from the top-level NEEDS and POINTS of each bin/<name>/api.py."""
    found = {}
    for path, source in files.items():
        parts = path.split("/")
        if len(parts) != 3 or parts[0] != "bin" or parts[2] != "api.py" or parts[1] == CORE:
            continue
        values = {"NEEDS": (), "POINTS": {}}
        for node in ast.parse(source, path).body:
            targets = node.targets if isinstance(node, ast.Assign) else [getattr(node, "target", None)]
            name = getattr(targets[0], "id", "") if len(targets) == 1 else ""
            if isinstance(node, (ast.Assign, ast.AnnAssign)) and name in values:
                values[name] = ast.literal_eval(node.value)
        found[parts[1]] = (tuple(values["NEEDS"]), tuple(values["POINTS"]))
    return found


def strings(source, path=""):
    """[(line, text)]: each string constant of the file."""
    return [(node.lineno, node.value) for node in ast.walk(ast.parse(source, path))
            if isinstance(node, ast.Constant) and isinstance(node.value, str)]


def add_on_violations(files, names, needs, offered):
    """An add-on (a feature with NEEDS) importing another feature's api that it does not need; any feature hooking
    the point another feature offers without needing it."""
    top, found = tops(files), []
    for path, source in sorted(files.items()):
        kind, feature = layer(path, names)
        if kind != "feature":
            continue
        for line, name in imports(source, path):
            reached = target(name, names, top)
            if (needs[feature] and reached and reached[0] == "feature" and reached[1] != feature
                    and reached[2] == "api" and reached[1] not in needs[feature]):
                found.append(f"{path}:{line}: {name}: {feature} needs only {', '.join(needs[feature])}: "
                             f"name {reached[1]} in NEEDS")
        for line, text in strings(source, path):
            owner = offered.get(text)
            if owner and owner != feature and owner not in needs[feature]:
                found.append(f"{path}:{line}: {text}: hooks {owner}'s point: name {owner} in NEEDS")
    return found


def deep_needs(needs):
    """["too deep: d -> c -> b -> a: ..."]: the longest chain of needs from each add-on nothing else needs, when it has
    more than three features."""
    def longest(node, trail):
        chains = [longest(following, trail + [node])
                  for following in sorted(needs.get(node, ())) if following not in trail]
        return [node] + max(chains, key=len, default=[])
    wanted = set().union(*needs.values()) if needs else set()
    chains = [longest(node, []) for node in sorted(needs) if node not in wanted]
    return [f"too deep: {' -> '.join(chain)}: two levels of add-ons at most" for chain in chains if len(chain) > 3]


def violations(files=None, names=None):
    """["path:line: name: why"] for every import the rules forbid, then the add-on rules (add_on_violations,
    "too deep: ...", "needs circle: a -> b -> a"), then "circle: a -> b -> a" for each cycle."""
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
    named = declared(files)
    needs = {name: set(named.get(name, ((), ()))[0]) for name in names}
    unknown = [f"needs a feature that does not exist: {name} needs {need}"
               for name in names for need in sorted(needs[name] - set(names))]
    offered = {point: name for name, (_, points) in named.items() for point in points}
    return (found + add_on_violations(files, names, needs, offered) + unknown + deep_needs(needs)
            + ["needs circle: " + " -> ".join(circle) for circle in cycles(needs)]
            + ["circle: " + " -> ".join(circle) for circle in cycles(edges(files, names))])


DOOR = {"send": ("messenger", "messages", "reviews"), "type_into": ("paneinput",)}   # attribute -> names it is read on
DOOR_FILES = ("bin/reviews/tell.py", "bin/reviews/messages.py")


def door_strays(files=None):
    """["path:line: name.attr"] for every send to a session, or typing into its window, outside the one door
    (bin/reviews/tell.py, its messenger bin/reviews/messages.py) and core: the tests' files are left out."""
    files = sources() if files is None else files
    found = []
    for path, source in sorted(files.items()):
        if path in DOOR_FILES or path.startswith("bin/core/") or "/tests/" in path or path.startswith("tests/"):
            continue
        for node in ast.walk(ast.parse(source, path)):
            if isinstance(node, ast.Attribute) and isinstance(node.value, ast.Name) \
                    and node.value.id in DOOR.get(node.attr, ()):
                found.append(f"{path}:{node.lineno}: {node.value.id}.{node.attr}")
    return found
