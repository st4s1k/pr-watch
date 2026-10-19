"""Each PR Watch session knows the sessions it reaches, one level up and one down, from its skill: the story's session
(pr-implement) hands a PR's rebase, test run and push to its fix session and brings back the answer; a fix session
(pr-fix) and a private review (pr-review) answer to the story's session the first prompt names and name no level above
it. The maintainer, 2026-10-19: "it's a hierarchy", "you know only down to who you can reach ... review is out of your
reach". Reads the skills' files. Milliseconds."""
import os
import re
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
PART = "## Who you work with"


def skill(name):
    with open(os.path.join(REPO, "skills", name, "SKILL.md"), encoding="utf-8") as source:
        return " ".join(source.read().split())


def part(name):
    """The skill's "Who you work with" part, up to the next heading, or "" without it."""
    found = re.search(re.escape(PART) + r"(.*?)(?= ## |$)", skill(name))
    return found.group(1) if found else ""


class SessionChain(unittest.TestCase):

    def test_pr_fix_and_pr_review_name_no_level_above_the_story_session(self):
        for name in ("pr-fix", "pr-review"):
            with self.subTest(skill=name):
                text = part(name)
                self.assertIn("story's session", text)
                for above in ("pr-watch-dev", "maintainer", "dev session of PR Watch"):
                    self.assertNotIn(above, text)
                self.assertNotIn("pr-watch-dev", skill(name))

    def test_shipped_code_never_names_pr_watch_dev(self):
        named = []
        for folder, ends in (("skills", ("SKILL.md",)), ("bin", (".py", ".sh")), ("dashboard", (".js", ".html"))):
            for here, _, names in os.walk(os.path.join(REPO, folder)):
                if os.path.sep + "tests" in here:
                    continue
                for name in names:
                    if name.endswith(ends):
                        with open(os.path.join(here, name), encoding="utf-8", errors="replace") as source:
                            if "pr-watch-dev" in source.read():
                                named.append(os.path.relpath(os.path.join(here, name), REPO))
        self.assertEqual(named, [])

    def test_pr_implement_links_down_and_up(self):
        text = part("pr-implement")
        for words in ("fix session", "$CTL change", "not followed"):
            self.assertIn(words, text)
        self.assertIn("Who you work with", skill("pr-implement").split("7. **Then the private review.**")[1])


if __name__ == "__main__":
    unittest.main()
