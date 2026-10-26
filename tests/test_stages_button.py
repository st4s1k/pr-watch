"""The Stages button is the `stages` variant of ui/button: tinted blue, defined by four tokens."""
import os
import re
import unittest

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
UI = os.path.join(ROOT, "dashboard", "ui")


def read(*path):
    with open(os.path.join(*path), encoding="utf-8") as f:
        return f.read()


def rgb(hex6):
    return [int(hex6[i:i + 2], 16) for i in (1, 3, 5)]


def mix(top, base, share):
    return [share * a + (1 - share) * b for a, b in zip(rgb(top), rgb(base))]


def luminance(c):
    c = [((v / 255 + .055) / 1.055) ** 2.4 if v / 255 > .04045 else v / 255 / 12.92 for v in c]
    return 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]


def contrast(ink, fill):
    a, b = sorted((luminance(ink), luminance(fill)))
    return (b + .05) / (a + .05)


class StagesButton(unittest.TestCase):
    def test_tokens_are_defined_once_on_root_and_no_theme_redefines_them(self):
        tokens = read(UI, "tokens.css")
        for name in ("ink", "bg", "edge", "hover"):
            self.assertEqual(len(re.findall(rf"--btn-stages-{name}:", tokens)), 1, name)
        self.assertIn("--btn-stages-ink: color-mix(in srgb, var(--blue) 85%, var(--text))", tokens)
        for name, pct in (("bg", 14), ("edge", 38), ("hover", 22)):
            self.assertIn(f"--btn-stages-{name}: color-mix(in srgb, var(--blue) {pct}%, var(--panel))", tokens)

    def test_the_variant_reads_the_tokens(self):
        css = read(UI, "button", "button.css")
        rule = re.search(r"button\.stages \{([^}]*)\}", css)
        self.assertTrue(rule, "no button.stages rule")
        for name in ("ink", "bg", "edge"):
            self.assertIn(f"var(--btn-stages-{name})", rule.group(1))
        self.assertIn("var(--btn-stages-hover)", css)

    def test_the_tinted_colours_resolve_with_a_readable_word_in_every_theme(self):
        tokens = read(UI, "tokens.css")
        blocks = [b for b in re.split(r"/\* theme:", tokens)[1:] if "--blue:" in b and "--panel:" in b and "--text:" in b]
        themes = [tuple(re.search(rf"--{v}: (#[0-9a-f]{{6}})", b).group(1) for v in ("text", "panel", "blue")) for b in blocks]
        self.assertGreaterEqual(len(themes), 2)
        for text, panel, blue in themes:
            self.assertGreaterEqual(contrast(mix(blue, text, .85), mix(blue, panel, .14)), 4.5, (panel, blue))

    def test_the_gallery_lists_the_variant(self):
        self.assertIn('"stages"', read(UI, "button", "buttonstates.js"))

    def test_every_call_site_uses_the_variant(self):
        for path in ("statemap/statemap.js", "tourchapters/tourchapters.js"):
            js = read(UI, path)
            self.assertNotIn("small stages", js, path)
            for tag in re.findall(r'<button[^>]*>Stages</button>', js):
                self.assertRegex(tag, r'class="stages small\b', tag)
        self.assertNotIn("button.small.stages", read(UI, "statemap", "statemap.css"))


if __name__ == "__main__":
    unittest.main()
