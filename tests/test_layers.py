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

    def test_three_features_in_a_circle_are_one_circle(self):
        planted = {"bin/a/api.py": "from b import api\n", "bin/b/api.py": "from c.api import x\n",
                   "bin/c/api.py": "import a.api\n"}
        self.assertEqual(layers.violations(planted, ["a", "b", "c"]), ["circle: a -> b -> c -> a"])

    def test_the_standard_library_and_the_tests_modules_are_not_ours(self):
        self.assertIsNone(layers.target("json", ["errors"], {"prwatch"}))
        self.assertIsNone(layers.target("kit", ["errors"], {"prwatch"}))
        self.assertEqual(layers.target("errors.api.report", ["errors"], {"prwatch"}), ("feature", "errors", "api"))


if __name__ == "__main__":
    unittest.main()
