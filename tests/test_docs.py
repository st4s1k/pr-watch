"""The README and docs/*.md: the README stays short, and every link between them (a page, a picture, a heading) lands
somewhere that exists, as GitHub shows them."""
import glob
import os
import re
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
PAGES = ["README.md"] + sorted(os.path.relpath(path, REPO) for path in glob.glob(os.path.join(REPO, "docs", "*.md")))
LINK = re.compile(r"\]\(([^)\s]+)\)|<img [^>]*src=\"([^\"]+)\"")


def read(page):
    with open(os.path.join(REPO, page)) as file:
        return file.read()


def anchors(text):
    """GitHub's ids for a page's headings: lower case, the words' letters, digits, - and _, spaces as -."""
    text = re.sub(r"```.*?```", "", text, flags=re.S)
    found = set()
    for heading in re.findall(r"^#{1,6} +(.+?) *$", text, flags=re.M):
        heading = re.sub(r"[*`]", "", heading).strip().lower()
        found.add(re.sub(r"[^\w\- ]", "", heading).replace(" ", "-"))
    return found


class Docs(unittest.TestCase):
    def test_the_readme_is_short_and_the_details_are_in_docs(self):
        """About 120 lines, with a link to each page under docs/."""
        readme = read("README.md")
        self.assertLessEqual(len(readme.splitlines()), 130)
        for page in PAGES[1:]:
            with self.subTest(page=page):
                self.assertIn(f"]({page})", readme)
        self.assertIn("docs/menubar-panel.png", readme)

    def test_every_link_lands_on_a_page_a_picture_or_a_heading_that_exists(self):
        """Relative links only (a web address is not checked); #anchor on the page itself or the one linked."""
        for page in PAGES:
            text = re.sub(r"```.*?```", "", read(page), flags=re.S)
            for match in LINK.finditer(text):
                target = match.group(1) or match.group(2)
                if re.match(r"[a-z]+:", target):
                    continue
                with self.subTest(page=page, link=target):
                    path, _, anchor = target.partition("#")
                    linked = os.path.normpath(os.path.join(os.path.dirname(page), path)) if path else page
                    self.assertTrue(os.path.exists(os.path.join(REPO, linked)), f"{page}: no {linked}")
                    if anchor:
                        self.assertIn(anchor, anchors(read(linked)), f"{page}: no heading #{anchor} in {linked}")

    def test_each_page_says_what_it_covers_and_links_back_to_the_readme(self):
        for page in PAGES[1:]:
            with self.subTest(page=page):
                self.assertIn("](../README.md)", "\n".join(read(page).splitlines()[:4]))


if __name__ == "__main__":
    unittest.main()
