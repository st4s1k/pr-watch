"""The layers hold (ARCHITECTURE.md): core imports only core; a feature imports core, its own modules and another
feature's api only, never the top; the top reaches a feature only through its api; no circle of features. The map
is read from the code (tests/layers.py), in a second, no process started."""
import os
import sys
import unittest

TESTS = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, TESTS)
import layers  # noqa: E402


class Layers(unittest.TestCase):

    def test_the_code_keeps_the_layers(self):
        self.assertEqual(layers.violations(), [], "see ARCHITECTURE.md: calls go down only, a feature through its api")

    def test_errors_and_core_are_where_the_map_says(self):
        self.assertIn("errors", layers.features())
        self.assertEqual(layers.layer("bin/core/clock.py", ["errors"]), ("core", None))
        self.assertEqual(layers.layer("bin/errors/model.py", ["errors"]), ("feature", "errors"))
        self.assertEqual(layers.layer("bin/errors/tests/test_plugin.py", ["errors"]), ("feature", "errors"))
        self.assertEqual(layers.layer("bin/prwatch.py", ["errors"]), ("top", None))
        self.assertEqual(layers.layer("dashboard/server.py", ["errors"]), ("top", None))

    def test_a_planted_wrong_import_is_named_with_its_file_and_line(self):
        planted = {
            "bin/prwatch.py": "import json\n",
            "dashboard/server.py": "import prwatch\nfrom shop import api\nfrom errors import records\n",
            "bin/core/clock.py": "import os\nimport prwatch\n",
            "bin/core/github.py": "from core import clock\n\ndef run():\n    from errors.api import report\n",
            "bin/errors/api.py": "from core import clock\nfrom errors import model\nfrom shop.api import cart\n",
            "bin/errors/model.py": "import prwatch\nfrom shop import cart\n",
            "bin/shop/api.py": "from errors import api\n",
            "bin/shop/cart.py": "import json\n",
        }
        self.assertEqual(layers.violations(planted, ["errors", "shop"]), [
            "bin/core/clock.py:2: prwatch: core imports up: core imports only core",
            "bin/core/github.py:4: errors.api.report: core imports up: core imports only core",
            "bin/errors/model.py:1: prwatch: the feature errors imports the top: a feature gets what it needs from "
            "the host or core",
            "bin/errors/model.py:2: shop.cart: reaches into the feature shop's insides: only shop.api",
            "dashboard/server.py:3: errors.records: reaches into the feature errors's insides: only errors.api",
            "circle: errors -> shop -> errors"])

    def test_only_the_door_sends_or_types_to_a_session(self):
        self.assertEqual(layers.door_strays(), [], "a message to a session goes through reviews.tell (bin/reviews/tell.py)")
        planted = {
            "bin/reviews/tell.py": "messages.send(1)\npaneinput.type_into(1)\n",
            "bin/core/paneinput.py": "paneinput.type_into(1)\n",
            "bin/reviews/tests/test_x.py": "messenger.send(1)\n",
            "bin/pausepass.py": "from core import paneinput\npaneinput.type_into(1)\npaneinput.key(1)\n",
            "bin/threadsender.py": "reviews.send(1)\nmessenger.send(1)\nsocket.send(1)\n",
        }
        self.assertEqual(layers.door_strays(planted), [
            "bin/pausepass.py:2: paneinput.type_into", "bin/threadsender.py:1: reviews.send",
            "bin/threadsender.py:2: messenger.send"])

    def test_three_features_in_a_circle_are_one_circle(self):
        planted = {"bin/a/api.py": "from b import api\n", "bin/b/api.py": "from c.api import x\n",
                   "bin/c/api.py": "import a.api\n"}
        self.assertEqual(layers.violations(planted, ["a", "b", "c"]), ["circle: a -> b -> c -> a"])

    def test_an_add_on_imports_and_hooks_only_what_it_needs(self):
        planted = {
            "bin/a/api.py": "POINTS = {'a.step': ''}\n",
            "bin/b/api.py": "NEEDS = ('a',)\nfrom a import api\n",
            "bin/c/api.py": "NEEDS = ('a',)\nfrom a import api\nfrom d.api import x\nHOOK = 'e.go'\nOWN = 'a.step'\n",
            "bin/d/api.py": "import json\n",
            "bin/e/api.py": "POINTS = {'e.go': ''}\n",
        }
        self.assertEqual(layers.declared(planted), {"a": ((), ("a.step",)), "b": (("a",), ()), "c": (("a",), ()),
                                                    "d": ((), ()), "e": ((), ("e.go",))})
        self.assertEqual(layers.violations(planted, ["a", "b", "c", "d", "e"]), [
            "bin/c/api.py:3: d.api.x: c needs only a: name d in NEEDS",
            "bin/c/api.py:4: e.go: hooks e's point: name e in NEEDS"])

    def test_needs_go_two_levels_deep_and_never_round(self):
        def planted(**needs):
            return {f"bin/{name}/api.py": f"NEEDS = {tuple(found)!r}\n" for name, found in needs.items()}
        names = ["a", "b", "c", "d", "x", "y"]
        self.assertEqual(layers.violations(planted(a=(), b=("a",), c=("b",)), names), [])
        self.assertEqual(layers.violations(planted(a=(), b=("a",), c=("b",), d=("c",)), names),
                         ["too deep: d -> c -> b -> a: two levels of add-ons at most"])
        self.assertEqual(layers.violations(planted(x=("y",), y=("x",)), names), ["needs circle: x -> y -> x"])
        self.assertEqual(layers.violations(planted(a=("zzz",)), names),
                         ["needs a feature that does not exist: a needs zzz"])
        self.assertEqual(layers.declared({"bin/a/api.py": "POINTS: dict = {'a.x': ''}\n"}), {"a": ((), ("a.x",))})

    def test_the_standard_library_and_the_tests_modules_are_not_ours(self):
        self.assertIsNone(layers.target("json", ["errors"], {"prwatch"}))
        self.assertIsNone(layers.target("kit", ["errors"], {"prwatch"}))
        self.assertEqual(layers.target("errors.api.report", ["errors"], {"prwatch"}), ("feature", "errors", "api"))


if __name__ == "__main__":
    unittest.main()
