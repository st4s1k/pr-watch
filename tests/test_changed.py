"""Tests by changed files (tests/run.sh --changed, tests/changed.py: ARCHITECTURE.md's map read backwards), and the
runner finding each feature's own tests in bin/<feature>/tests/ (tests/parallel.py)."""
import glob
import json
import os
import re
import subprocess
import sys
import unittest

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, TESTS)
import changed  # noqa: E402
import parallel  # noqa: E402

GUARDS = ["test_architecture", "test_layers"]


def every_features_tests():
    """Each feature's own tests (bin/<f>/tests/test_*.py of a folder with an api.py), as unittest names them, found
    here so the test does not trust the code it checks; a feature added with its tests joins the list."""
    found = []
    for path in glob.glob(os.path.join(REPO, "bin", "*", "tests", "test_*.py")):
        feature = os.path.basename(os.path.dirname(os.path.dirname(path)))
        if os.path.isfile(os.path.join(REPO, "bin", feature, "api.py")):
            found.append((feature, os.path.splitext(os.path.basename(path))[0]))
    return [f"{feature}.tests.{module}" for feature, module in sorted(found)]


def users_tests(feature):
    """The own tests of each other feature whose files import `feature`'s api ("from errors import api"), found by
    their text so the test does not trust the code it checks; a feature that starts using it joins the list."""
    uses = re.compile(rf"^\s*(from {feature} import api\b|from {feature}\.api import|import {feature}\.api\b)", re.M)
    users = set()
    for path in glob.glob(os.path.join(REPO, "bin", "*", "**", "*.py"), recursive=True):
        user = os.path.relpath(path, os.path.join(REPO, "bin")).split(os.sep)[0]
        if user == feature:
            continue
        with open(path, encoding="utf-8") as source:
            if uses.search(source.read()):
                users.add(user)
    return [test for test in every_features_tests() if test.split(".")[0] in users]


def importing_tests(module):
    """The test modules (tests/test_*.py) that import a top module ("import updatetop"), sorted, found by their text so
    the test does not trust the code it checks; a test that starts importing it joins the list."""
    imports = re.compile(rf"^\s*(import {module}\b|from {module} import)", re.M)
    found = []
    for path in sorted(glob.glob(os.path.join(TESTS, "test_*.py"))):
        with open(path, encoding="utf-8") as source:
            if imports.search(source.read()):
                found.append(os.path.splitext(os.path.basename(path))[0])
    return found


class Changed(unittest.TestCase):

    def test_a_features_file_runs_its_own_tests_its_older_module_those_that_import_it_and_the_guards(self):
        users = users_tests("errors")
        self.assertIn("netpause.tests.test_netpause", users, "netpause imports errors' api")
        own = [test for test in every_features_tests() if test.startswith("errors.tests.")]
        self.assertIn("errors.tests.test_plugin", own)
        head = own + users + ["test_errors"]
        found = changed.tests_of(["bin/errors/model.py"])
        self.assertEqual(found[:len(head)] + found[-2:], head + GUARDS)
        self.assertIn("test_faults", found, "it imports errors.model")

    def test_a_core_file_runs_the_kits_tests_every_features_and_those_that_import_core(self):
        kit = ["test_kit"] + every_features_tests()
        self.assertIn("errors.tests.test_plugin", kit)
        found = changed.tests_of(["bin/core/github.py"])
        self.assertEqual(found[:len(kit)] + found[-2:], kit + GUARDS)
        self.assertIn("test_ghreads", found, "it imports core.github: the real gh_run")
        self.assertEqual(changed.tests_of(["tests/kit.py"]), kit + ["test_docs"],
                         "test_docs reads its pointer into ARCHITECTURE.md")
        self.assertIn("test_docs", changed.tests_of(["bin/core/host.py"]), "the same")

    def test_a_features_file_runs_the_tests_that_read_its_folder(self):
        self.assertTrue(os.path.isfile(os.path.join(REPO, "bin", "updates", "api.py")), "updates is a feature")
        self.assertTrue({"test_update", "test_app"} <= set(changed.tests_of(["bin/updates/swap.py"])),
                        "the updates run bin/update.py by its path: no import names them")

    def test_a_test_file_runs_itself(self):
        self.assertEqual(changed.tests_of(["tests/test_server.py", "bin/errors/tests/test_plugin.py"]),
                         ["test_server", "errors.tests.test_plugin"] + GUARDS)

    def test_a_top_module_runs_its_module_those_that_import_it_and_those_that_run_it(self):
        importing = importing_tests("updatetop")
        self.assertIn("test_jobwait", importing, "test_jobwait imports updatetop")
        head = ["test_updatetop"] + [test for test in importing if test != "test_updatetop"]
        found = changed.tests_of(["bin/updatetop.py"])
        self.assertEqual(found[:len(head)] + found[-2:], head + GUARDS)
        self.assertIn("test_errors", changed.tests_of(["bin/prwatch.py"]), "test_errors imports prwatch")
        self.assertIn("test_faults", changed.tests_of(["bin/prwatch.py"]),
                      "test_faults imports prwatch and never names prwatch.py: only the import rule finds it")
        self.assertIn("test_watcher", changed.tests_of(["bin/pr-watchd.py"]), "test_watcher runs pr-watchd.py")
        self.assertIn("test_changed", changed.tests_of(["tests/layers.py"]), "changed.py reads the map")

    def test_the_rest_by_its_table_and_a_path_may_be_absolute(self):
        self.assertEqual(changed.tests_of(["README.md"]), ["test_docs"])
        self.assertEqual(changed.tests_of([os.path.join(REPO, "dashboard", "ui", "card", "card.js")]),
                         ["test_components"] + GUARDS)
        self.assertEqual(changed.tests_of(["CHANGELOG.md"]), [], "a note: no test")
        self.assertEqual(changed.tests_of(["ARCHITECTURE.md"]), ["test_architecture", "test_docs"],
                         "test_docs reads its headings, test_architecture its files' rows")
        self.assertEqual(changed.tests_of(["DECISIONS.md"]), ["test_architecture", "test_docs"])
        self.assertEqual(changed.tests_of(["skills/writing-std/references/html2md.py"]),
                         ["test_sessions", "test_writingstd"], "its own tests too, though they name only fetch.py")

    def test_a_source_file_no_rule_maps_runs_everything(self):
        self.assertEqual(changed.tests_of(["README.md", "tests/fake-gh/gh"]), [changed.ALL])

    def test_each_name_once(self):
        self.assertEqual(changed.tests_of(["bin/errors/model.py", "bin/errors/routes.py"]),
                         changed.tests_of(["bin/errors/model.py"]))

    def test_run_sh_says_when_no_test_covers_the_files(self):
        done = subprocess.run(["bash", os.path.join(TESTS, "run.sh"), "--changed", "CHANGELOG.md"], cwd=REPO,
                              capture_output=True, text=True, timeout=60)
        self.assertEqual((done.returncode, done.stdout), (0, "no tests cover these files\n"), done.stderr)


class FeatureTests(unittest.TestCase):

    def listed(self, *names):
        done = subprocess.run([sys.executable, os.path.join(TESTS, "parallel.py"), "--list", *names], cwd=REPO,
                              capture_output=True, text=True, timeout=120)
        self.assertEqual(done.returncode, 0, done.stderr)
        return [json.loads(line)["id"] for line in done.stdout.splitlines()]

    def test_a_features_own_tests_are_found_by_their_full_name(self):
        self.assertEqual(parallel.full("errors.tests.test_plugin"), "errors.tests.test_plugin")
        self.assertEqual(parallel.full("test_server.Changes"), "tests.test_server.Changes")
        found = self.listed("errors.tests.test_plugin")
        self.assertTrue(found and all(test.startswith("errors.tests.test_plugin.Plugin.test_") for test in found), found)
        own = [test for test in every_features_tests() if test.startswith("errors.tests.")]
        self.assertEqual(self.listed("errors.tests"), self.listed(*own), "the feature's whole tests folder")

    def test_a_full_run_lists_them_beside_tests(self):
        found = self.listed()
        self.assertIn("errors.tests.test_plugin.Plugin.test_not_registered_nothing_is_written", found)
        self.assertIn("tests.test_layers.Layers.test_the_code_keeps_the_layers", found)


if __name__ == "__main__":
    unittest.main()
