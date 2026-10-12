"""No test class names one thing twice. Python keeps only the last: a second helper of the same name gives the tests of
the first one its text (two `ANSWER`s in test_pages.Pages broke two tests), and a second test of the same name drops
the first unseen. Reads the test files only, nothing runs. Seconds."""
import ast
import collections
import glob
import os
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
FILES = ("tests/test_*.py", "bin/*/tests/test_*.py")


def bound_twice(source):
    """[(class, name)] for each name a class's own body binds more than once: a value or a method."""
    twice = []
    for cls in (node for node in ast.walk(ast.parse(source)) if isinstance(node, ast.ClassDef)):
        names = collections.Counter()
        for node in cls.body:
            if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef)):
                names[node.name] += 1
            elif isinstance(node, (ast.Assign, ast.AnnAssign)):
                targets = node.targets if isinstance(node, ast.Assign) else [node.target]
                names.update(name.id for target in targets for name in ast.walk(target)   # M, H = …: each of them
                             if isinstance(name, ast.Name) and isinstance(name.ctx, ast.Store))
        twice += [(cls.name, name) for name, count in names.items() if count > 1]
    return twice


class Names(unittest.TestCase):

    def test_a_second_binding_of_a_name_is_found(self):
        source = ("class Pages:\n    ANSWER = 1\n    def test_a(self): pass\n    M, H = 1, 2\n    D = {}\n"
                  "    ANSWER = 2\n    def test_a(self): pass\n    H = 3\n    D['k'] = 1\n")
        self.assertEqual(bound_twice(source), [("Pages", "ANSWER"), ("Pages", "test_a"), ("Pages", "H")],
                         "D['k'] = 1 binds no second D")

    def test_no_test_class_names_one_thing_twice(self):
        found = {}
        for path in sorted(p for pattern in FILES for p in glob.glob(os.path.join(REPO, pattern))):
            with open(path) as f:
                twice = bound_twice(f.read())
            if twice:
                found[os.path.relpath(path, REPO)] = twice
        self.assertEqual(found, {}, "rename one of each pair: the last one silently replaces the first")


if __name__ == "__main__":
    unittest.main()
