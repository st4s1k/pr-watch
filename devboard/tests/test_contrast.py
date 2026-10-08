"""shoot.py --scan reads a colour from color-mix(): Chrome gives it as color(srgb r g b / a), its channels 0 to 1.
On 2026-10-08 the scan stopped with "Cannot read properties of null" on the new look's title colour and tab count.
A colour it cannot read is skipped and never stops the scan. The scan (pictures/contrast.js) on a page in a temp
folder, in PR Watch's headless browser (tests/browser.py), skipped when it is missing.

    /usr/bin/python3 -m unittest discover -s ~/Workspace/pr-watch-tools/devboard/tests -p 'test_contrast.py'
"""
import os
import shutil
import tempfile
import unittest

from headless import PICTURES, Box, browser

with open(os.path.join(PICTURES, "contrast.js")) as source:
    SCAN = source.read()

PAGE = """<!doctype html><html><head><meta charset="utf-8">
<style>body { background: #fff; margin: 0; font: 14px sans-serif; }</style></head><body>
<p id="title" style="color: color-mix(in srgb, #000 10%, #fff)">Merged today</p>
<p id="count" style="background: color-mix(in srgb, #000 5%, #fff); color: color-mix(in srgb, #ccc 50%, transparent)">2</p>
<p id="stop" style="background: linear-gradient(color-mix(in srgb, #000 40%, #fff), #fff); color: #666">On a gradient</p>
<p id="odd" style="color: oklch(0.95 0.01 250)">A colour it cannot read</p>
<p id="dark" style="background: oklch(0.2 0 0); color: #fff">On a background it cannot read</p>
<p id="none" style="color: color(srgb none 0.5 0.5)">A channel with no number</p>
<p id="nonestop" style="background: linear-gradient(color(srgb none 0 0 / 0.5), #fff); color: #ddd">
A gradient stop with no number</p>
<p id="fine" style="color: #000">Readable</p>
</body></html>"""


def contrast(a, b):
    """WCAG's contrast of two greys, 0 to 255."""
    def lum(v):
        v /= 255
        return v / 12.92 if v <= 0.03928 else ((v + 0.055) / 1.055) ** 2.4
    x, y = lum(a), lum(b)
    return (max(x, y) + 0.05) / (min(x, y) + 0.05)


class ColorMix(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.browser = browser()
        if cls.browser is None:
            raise unittest.SkipTest("no PR Watch headless Chrome here")

    def scan(self, html):
        folder = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, folder, True)
        path = os.path.join(folder, "page.html")
        with open(path, "w") as out:
            out.write(html)
        with self.browser.Browser(Box(), width=600, height=400) as page:
            page.open("file://" + path)
            return {hit["path"]: hit for hit in page.js(SCAN)}

    def test_a_text_coloured_by_color_mix_gets_its_contrast(self):
        hit = self.scan(PAGE)["p#title"]
        self.assertEqual((hit["color"], hit["background"]), ("#e6e6e6", "#ffffff"))
        self.assertAlmostEqual(hit["ratio"], contrast(0.9 * 255, 255), delta=0.01)   # the scan rounds to two places

    def test_a_background_and_a_see_through_text_from_color_mix_count(self):
        hit = self.scan(PAGE)["p#count"]
        self.assertEqual((hit["color"], hit["background"]), ("#cccccc@0.50", "#f2f2f2"))
        under = 0.95 * 255
        self.assertAlmostEqual(hit["ratio"], contrast(0.5 * 0.8 * 255 + 0.5 * under, under), delta=0.01)

    def test_a_gradient_stop_from_color_mix_counts(self):
        hit = self.scan(PAGE)["p#stop"]
        self.assertEqual(hit["background"], "#999999")

    def test_a_colour_it_cannot_read_is_skipped_and_the_scan_goes_on(self):
        hits = self.scan(PAGE)
        for skipped in ("p#odd", "p#dark", "p#none"):
            self.assertNotIn(skipped, hits)
        self.assertNotIn("p#fine", hits)
        self.assertIn("p#title", hits)


if __name__ == "__main__":
    unittest.main()
