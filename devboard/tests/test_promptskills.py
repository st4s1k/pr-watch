"""The runners' texts (runner/*.md, runner/ts/*.ts) name, as "the <name> skill", only skills a session can start.
On 2026-10-12 the build prompt said "run the update-skill skill", a skill marked disable-model-invocation: the Skill
tool refuses it in a build, so every build that changed a skill skipped the step. Now a build runs that skill's own
check by its path, and update-skill itself waits for the maintainer.

    /usr/bin/python3 -m unittest discover -s ~/Workspace/pr-watch-tools/devboard/tests -p 'test_promptskills.py'
"""
import glob
import os
import re
import shutil
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
PROMPT = os.path.join(ROOT, "runner", "prompt.md")
INSTALLED = os.path.expanduser("~/.claude/skills")                    # read only, never written
NAMED = re.compile(r"\bthe `?([a-z0-9]+(?:-[a-z0-9]+)*)`? skill\b", re.I)  # "the writing-std skill", "The `x` skill"
AUDIT = re.compile(r"`(~/\.claude/skills/update-skill/[^`]+?\.sh)")


def flat(path):
    with open(path) as source:
        return " ".join(source.read().split())


def texts():
    """Each runner text a session reads or a runner builds a prompt from, its words on one line."""
    paths = glob.glob(os.path.join(ROOT, "runner", "*.md")) + glob.glob(os.path.join(ROOT, "runner", "ts", "*.ts"))
    return {os.path.relpath(path, ROOT): flat(path) for path in sorted(paths)}


def only_the_maintainer(skills, name):
    """True when that installed skill is marked disable-model-invocation: the Skill tool refuses it in a session."""
    path = os.path.join(skills, name, "SKILL.md")
    if not os.path.isfile(path):
        return False
    with open(path) as source:
        lines = source.read().split("\n")
    if lines[0].strip() != "---":
        return False
    front = lines[1:lines.index("---", 1)] if "---" in lines[1:] else []
    return any(re.match(r"disable-model-invocation:\s*true\b", line) for line in front)


def refused(skills, text):
    """The skills a text names that only the maintainer can start."""
    return sorted({name for name in NAMED.findall(text) if only_the_maintainer(skills, name)})


class Refused(unittest.TestCase):
    def setUp(self):
        self.skills = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.skills)
        for name, flag in (("update-skill", "disable-model-invocation: true\n"), ("create-skill", "")):
            os.makedirs(os.path.join(self.skills, name))
            with open(os.path.join(self.skills, name, "SKILL.md"), "w") as out:
                out.write(f"---\nname: {name}\ndescription: d\n{flag}---\n\n# {name}\n")

    def test_the_old_step_is_caught(self):
        old = "A skill you change: run the update-skill skill on it before the commit."
        self.assertEqual(refused(self.skills, old), ["update-skill"])

    def test_a_capital_or_a_name_in_backticks_is_caught_too(self):
        for text in ("The update-skill skill runs.", "run the `update-skill` skill on it"):
            self.assertEqual(refused(self.skills, text), ["update-skill"], text)

    def test_a_skill_a_session_can_start_passes(self):
        self.assertEqual(refused(self.skills, "write it with the create-skill skill"), [])

    def test_a_skill_not_installed_passes(self):
        self.assertEqual(refused(self.skills, "follows the writing-std skill"), [])

    def test_the_flag_counts_only_in_the_frontmatter(self):
        with open(os.path.join(self.skills, "create-skill", "SKILL.md"), "a") as out:
            out.write("disable-model-invocation: true\n")
        self.assertEqual(refused(self.skills, "the create-skill skill"), [])


class ThePrompt(unittest.TestCase):
    def test_a_changed_skill_gets_the_check_and_update_skill_waits_for_the_maintainer(self):
        text = flat(PROMPT).lower()
        self.assertNotIn("run the update-skill skill", text)
        for words in ("a skill you change: run update-skill's own check on it before and after your change",
                      "../pr-watch-dev/skills/<name>", "fix each check that fails after your change but passed before",
                      "do not start update-skill itself: only the maintainer can",
                      "its knowledge refresh and version stamp wait for them"):
            self.assertIn(words, text)


@unittest.skipUnless(os.path.isdir(INSTALLED), "no installed skills here")
class Installed(unittest.TestCase):
    def test_no_runner_text_names_a_skill_only_the_maintainer_can_start(self):
        for path, text in texts().items():
            self.assertEqual(refused(INSTALLED, text), [], path)

    @unittest.skipUnless(os.path.isdir(os.path.join(INSTALLED, "update-skill")), "update-skill not installed")
    def test_the_check_the_prompt_names_is_there_and_can_run(self):
        found = AUDIT.findall(flat(PROMPT))
        self.assertTrue(found)
        script = os.path.expanduser(found[0])
        self.assertTrue(os.access(script, os.X_OK), script)


if __name__ == "__main__":
    unittest.main()
