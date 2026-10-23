"""The look the pages keep (dashboard/looks.py): ui.json's `sideWidth`, the side column's width the resize handle
(ui/sidegrip/) leaves. Digits only; anything else is dropped. No sandbox: a temp folder."""
import os
import shutil
import sys
import tempfile
import unittest

TESTS = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(os.path.dirname(TESTS), "dashboard"))
import looks  # noqa: E402


class SideWidth(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.dir, True)

    def test_keeps_digits_beside_the_theme(self):
        looks.save(self.dir, {"theme": "dark"})
        self.assertTrue(looks.save(self.dir, {"sideWidth": "432"})["ok"])
        self.assertEqual(looks.read(self.dir), {"theme": "dark", "sideWidth": "432"})

    def test_drops_anything_but_digits(self):
        for wrong in ("432px", "-5", "4.5", "", "12345", 432):
            self.assertFalse(looks.save(self.dir, {"sideWidth": wrong})["ok"], repr(wrong))
        self.assertEqual(looks.read(self.dir), {})


if __name__ == "__main__":
    unittest.main()
