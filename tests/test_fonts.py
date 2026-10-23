"""The page's two fonts (one look across the app; the maintainer, 2026-10-08: "go with Ubuntu Sans" for titles, "noto it
is" for the rest): shipped in dashboard/fonts/ with their licences, named by every page's @font-face (dashboard/fonts.css),
served by dashboard/fontfiles.py as the one public address. No server, no browser: the served page is put together by
dashboard/pages.py, as the server does; test_server and test_pages check the answers and the page."""
import os
import re
import sys
import unittest

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
DASHBOARD = os.path.join(REPO, "dashboard")
sys.path.insert(0, DASHBOARD)
import fontfiles  # noqa: E402
import pages  # noqa: E402


def read(*path):
    with open(os.path.join(DASHBOARD, *path), encoding="utf-8") as source:
        return source.read()


class Fonts(unittest.TestCase):

    def test_every_page_names_each_font_file_and_each_is_a_woff2_on_disk(self):
        for name in ("index.html", "setup.html", "gallery.html"):
            with self.subTest(page=name):
                served = pages.page(name, {}, "PR Watch")
                self.assertEqual(sorted(set(re.findall(r"url\((/fonts/[^)]+)\)", served))), sorted(fontfiles.PATHS))
        for name in fontfiles.FILES:
            with self.subTest(font=name), open(os.path.join(fontfiles.FOLDER, name), "rb") as font:
                self.assertEqual(font.read(4), b"wOF2")

    def test_each_file_is_named_at_400_500_600_and_700_as_in_the_accepted_picture(self):
        """A face per weight, as mockups/fontpairs/b6-noto: a weight between two takes the heavier one (550 shows as
        600), so the page reads as the picture the maintainer chose. Each family has its Latin and Cyrillic file."""
        faces = re.findall(r"@font-face \{(.*?)\}", read("fonts.css"), re.S)
        named = sorted((re.search(r'font-family: "([^"]+)"', face).group(1), re.search(r"url\(/fonts/([^)]+)\)", face).group(1),
                        re.search(r"font-weight: (\d+);", face).group(1)) for face in faces)
        self.assertEqual(named, sorted((family, name, weight) for family, prefix in (("Ubuntu Sans", "ubuntu-sans"), ("Noto Sans", "noto-sans"))
                                       for name in fontfiles.FILES if name.startswith(prefix) for weight in ("400", "500", "600", "700")))
        for face in faces:
            with self.subTest(face=face[:90]):
                script = "cyrillic" if "-cyrillic-" in face else "latin"
                self.assertIn({"latin": "unicode-range: U+0000-00FF,", "cyrillic": "unicode-range: U+0301, U+0400-045F,"}[script], face)

    def test_the_licences_sit_beside_the_files(self):
        self.assertIn("UBUNTU FONT LICENCE Version 1.0", read("fonts", "LICENCE.txt"))
        self.assertIn("SIL Open Font License, Version 1.1", read("fonts", "OFL.txt"))

    def test_titles_take_ubuntu_sans_the_rest_noto_sans_and_the_panel_the_system_font(self):
        tokens = read("ui", "tokens.css")
        self.assertIn('--font-title: "Ubuntu Sans", -apple-system, system-ui, sans-serif;', tokens)
        self.assertIn('--font-text: "Noto Sans", -apple-system, system-ui, sans-serif;', tokens)
        common = read("common.css")
        self.assertRegex(common, r"body \{[^}]*font: var\(--size-title\)/1\.4 var\(--font-text\)")
        self.assertRegex(common, r"\bh2 \{[^}]*font-family: var\(--font-title\)")
        self.assertRegex(read("index.html"), r"body\.panel \{ --font-text: -apple-system[^}]*font: var\(--size-small\)/1\.35 var\(--font-text\)")

    def test_only_a_get_of_a_font_file_is_public(self):
        self.assertTrue(fontfiles.public("GET", "/fonts/noto-sans-latin-variable.woff2"))
        for method, path in (("POST", "/fonts/noto-sans-latin-variable.woff2"), ("GET", "/fonts/other.woff2"),
                             ("GET", "/fonts/"), ("GET", "/fonts/../config.json"), ("GET", "/api/status"), ("GET", "/")):
            with self.subTest(method=method, path=path):
                self.assertFalse(fontfiles.public(method, path))


if __name__ == "__main__":
    unittest.main()
