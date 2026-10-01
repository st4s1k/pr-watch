"""The README and the docs, one folder per doc (docs/<doc>/README.md with its pictures, so GitHub shows it as soon as
the folder opens; docs/README.md lists them): the README stays short, and every link between them (a page, a
picture, a heading) lands somewhere that exists, as GitHub shows them."""
import glob
import os
import re
import subprocess
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
DOCS = sorted(os.path.relpath(path, REPO) for path in glob.glob(os.path.join(REPO, "docs", "*", "README.md")))
PAGES = ["README.md", "docs/README.md"] + DOCS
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


def links(page):
    """The relative links of a page, outside code blocks (a web address is not one), each with the file it lands on."""
    text = re.sub(r"```.*?```", "", read(page), flags=re.S)
    for match in LINK.finditer(text):
        target = match.group(1) or match.group(2)
        if not re.match(r"[a-z]+:", target):
            path = target.partition("#")[0]
            yield target, os.path.normpath(os.path.join(os.path.dirname(page), path)) if path else page


class Docs(unittest.TestCase):
    def test_the_readme_is_short_and_the_details_are_in_docs(self):
        """About 120 lines, with a link to each doc and to the list of them."""
        readme = read("README.md")
        self.assertLessEqual(len(readme.splitlines()), 130)
        for page in ["docs/README.md"] + DOCS:
            with self.subTest(page=page):
                self.assertIn(f"]({page})", readme)
        self.assertIn("docs/using/menubar-panel.png", readme)

    def test_one_folder_per_doc_listed_in_docs_readme(self):
        """docs/ holds README.md (the list) and one folder per doc; each folder has its README.md, and the list
        links to each."""
        self.assertGreaterEqual(len(DOCS), 7)
        loose = sorted(name for name in os.listdir(os.path.join(REPO, "docs"))
                       if not os.path.isdir(os.path.join(REPO, "docs", name)))
        self.assertEqual(loose, ["README.md"], "nothing directly in docs/ but its README.md")
        folders = sorted(name for name in os.listdir(os.path.join(REPO, "docs"))
                         if os.path.isdir(os.path.join(REPO, "docs", name)))
        self.assertEqual([f"docs/{name}/README.md" for name in folders], DOCS, "each folder has its README.md")
        listed = read("docs/README.md")
        for page in DOCS:
            with self.subTest(page=page):
                self.assertIn(f"]({os.path.relpath(page, 'docs')})", listed)

    def test_every_link_lands_on_a_page_a_picture_or_a_heading_that_exists(self):
        """Relative links only (a web address is not checked); #anchor on the page itself or the one linked."""
        for page in PAGES:
            for target, linked in links(page):
                with self.subTest(page=page, link=target):
                    self.assertTrue(os.path.exists(os.path.join(REPO, linked)), f"{page}: no {linked}")
                    anchor = target.partition("#")[2]
                    if anchor:
                        self.assertIn(anchor, anchors(read(linked)), f"{page}: no heading #{anchor} in {linked}")

    def test_every_picture_in_docs_is_shown(self):
        """Each picture under docs/ is shown by the README or a doc; none is left behind by a move."""
        shown = {linked for page in PAGES for _, linked in links(page)}
        pictures = sorted(os.path.relpath(path, REPO) for path in glob.glob(os.path.join(REPO, "docs", "**", "*.png"),
                                                                             recursive=True))
        self.assertGreaterEqual(len(pictures), 7)
        for picture in pictures:
            with self.subTest(picture=picture):
                self.assertIn(picture, shown)

    def test_the_picture_scripts_live_with_the_development_doc(self):
        """docs/development/ holds both; with no out-dir, --themes stops at once: its shots (dark.png...) belong
        to no doc."""
        for name in ("make-screenshots.sh", "make-theme-preview.sh"):
            self.assertTrue(os.access(os.path.join(REPO, "docs", "development", name), os.X_OK), name)
        done = subprocess.run([os.path.join(REPO, "docs", "development", "make-screenshots.sh"), "--version", "v1.0.0",
                               "--themes", "dark"], env=dict(os.environ, CHROME="/usr/bin/true"), cwd="/",
                              capture_output=True, text=True, timeout=30)
        self.assertEqual((done.returncode, done.stdout), (2, "--themes needs an out-dir\n"))

    def test_each_page_says_what_it_covers_and_links_back_to_the_readme(self):
        for page in PAGES[1:]:
            with self.subTest(page=page):
                back = os.path.relpath("README.md", os.path.dirname(page))
                self.assertIn(f"]({back})", "\n".join(read(page).splitlines()[:4]))


if __name__ == "__main__":
    unittest.main()
