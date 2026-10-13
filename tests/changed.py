#!/usr/bin/python3
"""The tests that cover changed files, for tests/run.sh --changed <path>...: ARCHITECTURE.md's map read backwards
(tests/layers.py). Prints their names for tests/parallel.py, one per line; nothing when no test covers them (a note,
the changelog); ALL when a source file maps to none, so nothing is skipped by mistake. A path is from the repo's
folder (bin/errors/model.py), or absolute.

    a feature's file, bin/<f>/...    its own tests (bin/<f>/tests/), those of each feature that imports its api,
                                     tests/test_<f>.py when there is one, each test module that imports it, and
                                     PARTS for it
    a core file, bin/core/...        the kit's tests, every feature's, each test module that imports core, and
                                     PARTS for it
    tests/kit.py                     the kit's tests and every feature's, and PARTS for it
    a test file                      itself (a feature's own too: bin/<f>/tests/test_x.py)
    a helper of tests/               each test module that imports it, and PARTS
    any other file                   tests/test_<name>.py and each test module that imports it (Python), PARTS for
                                     its folder or file, and each test module that names it ("pr-watchd.py")
A source file (bin/, dashboard/) also runs the guard tests: test_architecture and test_layers."""
import glob
import os
import sys

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, TESTS)
import layers  # noqa: E402

ALL = "ALL"                                            # run everything: tests/run.sh with no names
GUARDS = ("test_architecture", "test_layers")
RUNNER = ("test_harness", "test_changed")
SOURCES = ("bin/", "dashboard/", "tests/", "app/", "launchd/", "skills/", "install.sh", "uninstall.sh")
PARTS = {                                              # files no import names: the tests that read them
    "dashboard/ui/": ("test_components",),
    **{f"dashboard/ui/{part}/": ("test_carets",) for part in ("caret", "foldlast", "prrow", "bandfold", "minerow")},   # a fold's caret, a row's button
    "dashboard/index.html": ("test_pages",),
    "dashboard/setup.html": ("test_pages",),
    "app/": ("test_app",),
    "launchd/": ("test_install",),
    "install.sh": ("test_install",),
    "uninstall.sh": ("test_install",),
    "skills/": ("test_sessions",),
    "skills/writing-std/": ("test_writingstd",),       # its references' readers, which no test names by path
    "docs/": ("test_docs",),
    "README.md": ("test_docs",),
    "ARCHITECTURE.md": ("test_architecture", "test_docs"),   # its pointers; each loose file's row
    "DECISIONS.md": ("test_architecture", "test_docs"),
    "tests/kit.py": ("test_docs",),                    # its pointer into ARCHITECTURE.md
    "bin/core/host.py": ("test_docs",),                # the same
    "tests/architecture.json": GUARDS,
    "tests/run.sh": RUNNER,
    "tests/parallel.py": RUNNER,
    "tests/slowest.py": RUNNER,
    "tests/layers.py": ("test_changed",),
    "bin/updates/": ("test_update", "test_app", "test_newcode", "test_updaterestart"),   # run bin/update.py by path
    "dev/memory/": ("test_devmemory",),                # the rest of dev/ and plugins/: their own checks, never the app's
    "bin/build-app.sh": ("test_devtree",),
}


def feature_tests(name, repo=REPO):
    """bin/<name>/tests/test_*.py, as unittest names them: <name>.tests.test_x."""
    return sorted(f"{name}.tests." + os.path.splitext(os.path.basename(path))[0]
                  for path in glob.glob(os.path.join(repo, "bin", name, "tests", "test_*.py")))


def test_modules(repo=REPO):
    """{name: source} of every tests/test_*.py."""
    found = {}
    for path in sorted(glob.glob(os.path.join(repo, "tests", "test_*.py"))):
        with open(path, encoding="utf-8") as source:
            found[os.path.splitext(os.path.basename(path))[0]] = source.read()
    return found


def old_tests(name, repo=REPO):
    """tests/test_<name>.py, when there is one: [test_<name>]."""
    return [f"test_{name}"] if os.path.isfile(os.path.join(repo, "tests", f"test_{name}.py")) else []


def importers(module, modules):
    """The test modules that import `module` (or one of its modules: core.clock is core's)."""
    return [name for name, source in modules.items()
            if any(found.split(".")[0] == module for _, found in layers.imports(source, name))]


def naming(path, modules):
    """The test modules whose text names a source file ("pr-watchd.py", "install.sh"): those that run it as a
    process. A name without a dot ("gh") names too much to tell; test_changed names files only to map them."""
    name = os.path.basename(path)
    if not path.startswith(SOURCES) or "." not in name:
        return []
    return [test for test, source in modules.items() if name in source and test != "test_changed"]


def every_feature(names, repo=REPO):
    return ["test_kit"] + [test for name in names for test in feature_tests(name, repo)]


def covering(path, names, graph, modules, repo=REPO):
    """The tests of one changed path (from the repo's folder)."""
    parts, stem = path.split("/"), os.path.splitext(os.path.basename(path))[0]
    in_bin = parts[0] == "bin" and len(parts) > 2
    found = [test for start, tests in PARTS.items() if path == start or path.startswith(start) for test in tests]
    if path == "tests/kit.py":
        return every_feature(names, repo) + found
    if in_bin and parts[1] == layers.CORE:
        return every_feature(names, repo) + importers(layers.CORE, modules) + found
    if in_bin and parts[1] in names and len(parts) == 4 and parts[2] == "tests":
        return [f"{parts[1]}.tests.{stem}"] if stem.startswith("test_") else feature_tests(parts[1], repo)
    if in_bin and parts[1] in names:
        users = [other for other, used in sorted(graph.items()) if parts[1] in used]
        return [test for name in [parts[1]] + users for test in feature_tests(name, repo)] \
            + old_tests(parts[1], repo) + importers(parts[1], modules) + found
    if parts[0] == "tests" and len(parts) == 2 and stem.startswith("test_") and path.endswith(".py"):
        return [stem]
    if parts[0] == "tests" and len(parts) == 2 and path.endswith(".py"):
        return importers(stem, modules) + found
    if path.endswith(".py") and parts[0] in ("bin", "dashboard") and len(parts) == 2:
        found = old_tests(stem, repo) + importers(stem, modules) + found
    return found + naming(path, modules)


def tests_of(paths, repo=REPO):
    """Every test name that covers these paths, each once, in a fixed order; the guards when a source changed; [ALL]
    when a source file maps to no test."""
    names, modules = layers.features(repo), test_modules(repo)
    graph = layers.edges(layers.sources(repo), names)
    found = []
    for path in paths:
        path = os.path.relpath(path if os.path.isabs(path) else os.path.join(repo, path), repo)
        covered = covering(path, names, graph, modules, repo)
        if not covered and path.startswith(SOURCES):
            return [ALL]
        found += covered
        if path.startswith(("bin/", "dashboard/")) and not path.endswith(".md"):
            found += GUARDS
    return list(dict.fromkeys(found))


if __name__ == "__main__":
    print("\n".join(tests_of(sys.argv[1:])))
