"""The writing-std skill (skills/writing-std): one place for every writing rule. Its check (check.py) lists the
sentences over 25 words and gives the reading grade; the skills that write for people point at it once instead of
repeating its rules, and it never points back: it names no skill, no outside script and no config key, and the Jira
details live in jira-ticket. Everything simple-message held moved in word for word, and no file the app ships names
simple-message but its own pointer. No sandbox: plain functions, one run of the script and the repository's files."""
import importlib.util
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import unittest

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
SKILLS = os.path.join(REPO, "skills")
CHECK = os.path.join(SKILLS, "writing-std", "check.py")
spec = importlib.util.spec_from_file_location("writing_check", CHECK)
check = importlib.util.module_from_spec(spec)
spec.loader.exec_module(check)

WRITING_SKILLS = ("pr-review", "jira-ticket")                 # the shipped skills that write for people
RULE_2 = "one idea per sentence"
RULE_11 = ("not colons or dashes", "colons as connectors")
BLUNT = "strongest true words"                                 # simple-message's Blunt rule, which pr-review repeated
SHIPPED = ("bin", "dashboard", "launchd", "skills", "presets", "support.json", "config.example.json", "install.sh",
           "uninstall.sh")                                     # what bin/build-app.sh copies, but CHANGELOG.md
SIMPLE_MESSAGE_BOLD = (                                        # every bold rule simple-message held at v1.107
    "Blunt. Lead with the conclusion as a flat fact, in the strongest true words.",
    "Jira", "Slack / chat",
    "The user corrects the same thing twice.",
    "A step turns out to be wrong, incomplete or in the wrong order",
    "Something cost real time to work out",
    "A decision was taken and an alternative rejected.",
    "The user states a preference about how the work is done",
    "No colons as connectors; write whole sentences joined by words.",
    "Only ask what the reader must decide.",
    "Cite the architecture as named links.",
    "Slack is compact and casual.",
    "Every line of a reply says what it answers and what happens next.",
    "Literal names and values in a Jira comment go in backticks, not double quotes.",
    "A Jira comment that reports a difference is labelled lines, not paragraphs.",
    "Never cite what only we have seen.",
    "A thread reply is two or three short lines.",
    "Tag someone only after checking their role.",
    "\"Eloquent\" or \"narrated\" still means compact.",
    "A Slack post about something the maintainer built follows their own format.",
    "Write a story label exactly as Jira shows it.",
    "When our work overlaps a colleague's, state the plan, don't ask for permission.",
    "On someone else's PR, write only what the author must change.",
    "A link written as `#N` opens that PR.",
    "A Jira comment that names a Slack decision links the Slack message.",
    "Write the draft in the colleague's language, and talk to the maintainer in English.",
)
MOVED_TO_JIRA_TICKET = "A story's status comment uses the status template."   # simple-message's, a Jira detail


def sentence(count, end="."):
    """A sentence of exactly `count` words."""
    return " ".join(["word"] * count) + end


def read(*parts):
    with open(os.path.join(REPO, *parts), encoding="utf-8") as source:
        return source.read()


class Check(unittest.TestCase):

    def long(self, text):
        return [(line, len(words)) for line, words in check.long_sentences(check.sentences(text))]

    def test_a_26_word_sentence_is_listed_with_its_line_and_a_25_word_one_passes(self):
        text = "# Title\n\n" + sentence(25) + "\n\n" + sentence(13) + "\n" + sentence(13)
        self.assertEqual(self.long(text), [], "25 words, then two sentences of 13")
        self.assertEqual(self.long("# Title\n\n" + sentence(25) + " " + sentence(26)), [(3, 26)])
        self.assertEqual(self.long("One.\n\nA wrapped " + sentence(10, "") + "\n" + sentence(14)), [(3, 26)],
                         "a sentence wrapped over two lines is one, at the line it starts on")

    def test_a_colon_or_a_semicolon_does_not_end_a_sentence(self):
        self.assertEqual(self.long(sentence(13, ":") + " " + sentence(13)), [(1, 26)])
        self.assertEqual(self.long(sentence(13, ";") + " " + sentence(13)), [(1, 26)])
        self.assertEqual(self.long(sentence(13, "?") + " " + sentence(13, "!")), [])

    def test_code_urls_and_quoted_text_are_skipped(self):
        fenced = "```\n" + sentence(40, "") + "\n```\n"
        url = sentence(24, "") + " https://example.com/a/b/c/d/e/f/g/h."
        quoted = sentence(20, "") + ' "' + sentence(10) + '"'
        code = sentence(24, "") + " `bin/a b c d e f.py`."
        link = "[" + sentence(5, "") + "](../docs/a/b/c/d.md) " + sentence(20)
        for text in (fenced, url, quoted, code, link):
            self.assertEqual(self.long(text), [], text)
        self.assertEqual(self.long(fenced + "\n" + sentence(26)), [(5, 26)],
                         "the lines after a block keep their numbers")

    def test_front_matter_comments_and_block_quotes_are_skipped(self):
        many = sentence(30, "")
        text = f"---\nname: {many}\n---\n\n<!-- {many}\n{many} -->\n<!-- {many} -->\n\n> {many}\n\nShort.\n"
        self.assertEqual(self.long(text + sentence(26)), [(12, 26)])
        self.assertEqual(self.long("---\n" + sentence(26)), [(2, 26)],
                         "a first line --- with no end is no front matter")
        self.assertEqual(self.long(f"\ufeff---\nname: {many}\n---\nShort."), [], "a byte order mark first")
        self.assertEqual(self.long("````\n```\n" + many + "\n````\n" + sentence(26)), [(5, 26)],
                         "a fence closes only on a fence as long")

    def test_abbreviations_and_numbers_do_not_split_a_sentence(self):
        self.assertEqual(self.long("Pick one, e.g. this or i.e. that, " + sentence(19)), [(1, 26)])
        self.assertEqual(self.long("We need apples, pears, etc. Then " + sentence(20)), [], "etc. may end a sentence")
        found = check.sentences("It runs v1.107.1 at 10:30 on 1,000 plates.")
        self.assertEqual(found, [(1, ["It", "runs", "v1.107.1", "at", "10:30", "on", "1,000", "plates"])])

    def test_a_name_in_backticks_shows_as_written(self):
        found = check.sentences("Run `bin/a b.py` and see \"a quote\" now.")
        self.assertEqual(found, [(1, ["Run", "`bin/a b.py`", "and", "see", '"a quote"', "now"])])
        lines, long = check.report("f.md", "Run `bin/a.py` " + sentence(25))
        self.assertTrue(long)
        self.assertEqual(lines[0], "f.md:1: 27 words, starting Run `bin/a.py` word word word word word word …")

    def test_list_items_headings_and_table_cells_each_end_a_sentence(self):
        items = "- " + sentence(20, "") + "\n- " + sentence(20, "") + "\n1. " + sentence(20, "")
        self.assertEqual(self.long(items), [])
        self.assertEqual(self.long("## " + sentence(20, "") + "\n" + sentence(20)), [])
        self.assertEqual(self.long("| " + sentence(20, "") + " | " + sentence(20, "") + " |\n|---|---|"), [])

    def test_the_grade_of_a_known_text_is_within_1_of_the_flesch_kincaid_formula(self):
        text = ("The review skips the file. You decide what happens next, because the reviewer cannot know your "
                "plans. People read short sentences faster than long ones.")
        words, sentences, syllables = 25, 3, 36                  # counted by hand
        published = 0.39 * words / sentences + 11.8 * syllables / words - 15.59   # the published formula: 4.65
        found = check.sentences(text)
        self.assertEqual(len(found), sentences)
        self.assertEqual(sum(len(w) for _, w in found), words)
        self.assertLess(abs(check.grade(found) - published), 1)
        self.assertIsNone(check.grade(check.sentences("```\ncode only\n```")), "no words, no grade")

    def test_the_command_lists_each_long_sentence_and_says_the_grade(self):
        folder = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, folder, True)
        long, short = os.path.join(folder, "long.md"), os.path.join(folder, "short.md")
        with open(long, "w") as out:
            out.write("# Notes\n\n" + sentence(26) + "\n")
        with open(short, "w") as out:
            out.write("Run the check. It reads the file.\n")
        run = subprocess.run([sys.executable, CHECK, long, short], capture_output=True, text=True, timeout=30)
        self.assertEqual(run.returncode, 1, run.stderr)
        self.assertIn(f"{long}:3: 26 words", run.stdout)
        self.assertIn(f"{long}: 1 sentence over 25 words. Reading grade", run.stdout)
        self.assertIn(f"{short}: no sentence over 25 words. Reading grade", run.stdout)
        self.assertEqual(subprocess.run([sys.executable, CHECK, short], capture_output=True, timeout=30).returncode, 0)
        self.assertTrue(os.access(CHECK, os.X_OK), "the skill calls it by its path")
        missing = subprocess.run([sys.executable, CHECK, os.path.join(folder, "none.md")], capture_output=True,
                                 text=True, timeout=30)
        self.assertEqual((missing.returncode, missing.stdout), (2, ""))
        self.assertIn("cannot read", missing.stderr)
        self.assertNotIn("Traceback", missing.stderr)
        self.assertEqual(subprocess.run([sys.executable, CHECK], capture_output=True, timeout=30).returncode, 2)


class Skills(unittest.TestCase):

    def test_the_skill_holds_the_rules_for_every_text_and_the_practices_by_kind(self):
        text = read("skills", "writing-std", "SKILL.md")
        self.assertIn("name: writing-std", text)
        rules = re.findall(r"^(\d+)\. ", text.split("## For every text")[1].split("\n## ")[0], re.M)
        self.assertEqual(rules, [str(n) for n in range(1, 14)], "13 rules for every text")
        for kind in ("Steps and instructions", "Screen text", "Messages, PR comments, Jira comments", "PR descriptions",
                     "Tickets", "Docs"):
            self.assertIn(f"- **{kind}**", text)
        self.assertIn(RULE_2, text.lower())
        self.assertIn(RULE_11[0], text)
        self.assertIn(BLUNT, text)
        self.assertIn("Always write the result **to a file** so it can be copied, and say the path.", text)
        self.assertIn("Every text an app or a tool shows or prints follows these too", text)
        self.assertIn("a system's own words", text)
        self.assertFalse(os.path.exists(os.path.join(SKILLS, "writing-std", "config.sh")),
                         "no config.sh: it reads nothing of the pr-watch config")

    def test_writing_std_names_no_skill_no_outside_script_and_no_config_key(self):
        text = read("skills", "writing-std", "SKILL.md")
        others = [name for name in os.listdir(SKILLS) if os.path.isdir(os.path.join(SKILLS, name))
                  and name != "writing-std"]
        self.assertTrue(others)
        self.assertEqual([name for name in others if re.search(rf"(?<![\w-]){re.escape(name)}(?![\w-])", text)], [])
        self.assertEqual(set(re.findall(r"skills/([\w-]+)", text)), {"writing-std"}, "only its own folder")
        scripts = re.findall(r"[\w./~<>-]+\.(?:py|sh)\b", text)
        self.assertEqual([path for path in scripts if "/" in path and "skills/writing-std/" not in path], [])
        self.assertEqual({os.path.basename(path) for path in scripts}, {"check.py"})
        with open(os.path.join(REPO, "config.example.json"), encoding="utf-8") as source:
            keys = [key for key in json.load(source) if "_" in key.strip("_")]   # one-word keys (me, title) are words
        self.assertIn("tickets_dir", keys)
        self.assertEqual([key for key in keys if re.search(rf"\b{key}\b", text)], [])
        for told in ("Follow the writing-std skill", "a mod draws", "ticket-writing skill", "the runners' own words",
                     "ALL CHECKS PASSED", "status template"):
            self.assertNotIn(told, text)
        self.assertIsNone(re.search(r"\bpanes?\b", text), "the rules that give way keep no pane and no story")

    def test_every_rule_of_simple_message_is_in_writing_std_word_for_word(self):
        text = read("skills", "writing-std", "SKILL.md")
        missing = [bold for bold in SIMPLE_MESSAGE_BOLD if f"- **{bold}**" not in text]
        self.assertEqual(missing, [])
        learned = text.split("\n## Learned rules\n")[1]
        self.assertIn("**No colons as connectors", learned, "the learned rules stay under Learned rules")
        self.assertIn(f"**{MOVED_TO_JIRA_TICKET}**", read("skills", "jira-ticket", "SKILL.md"), "its Jira detail")

    def test_jira_ticket_keeps_the_jira_details_writing_std_gave_up(self):
        text = read("skills", "jira-ticket", "SKILL.md")
        comment = " ".join(text.split("## 4b. Post a comment")[1].split("\n## ")[0].split())
        self.assertIn("Write the text to a file in the ticket folder, `<tickets_dir>/<service>/<EPIC-KEY>/<ROOT-KEY>/`",
                      comment)
        self.assertIn("`ARCHITECT-QUESTIONS.md`", comment, "any message written for a ticket goes there too")
        rule = comment.split(f"**{MOVED_TO_JIRA_TICKET}**")[1].split("**Why:**")[0]
        self.assertIn("Summary, Pull requests (a table), Differs from the ticket, Not changed, Waiting on, For QA", rule)
        self.assertIn("It is posted and edited in place with `jira-comment.py`", rule)
        self.assertIn("It is the one Jira text that is not plain text.", rule)
        self.assertIn("The QA part uses only the HTTP API and the database.", rule)
        self.assertTrue(os.access(os.path.join(SKILLS, "jira-ticket", "config.sh"), os.X_OK), "it reads the config")

    def test_each_writing_skill_names_writing_std_once_and_no_longer_repeats_its_rules(self):
        for name in WRITING_SKILLS:
            text = read("skills", name, "SKILL.md")
            self.assertEqual(text.count("writing-std"), 1, name)
            self.assertIn("Follow the `writing-std` skill", text, name)
            self.assertNotIn(RULE_2, text.lower(), name)
            for words in (*RULE_11, BLUNT):
                self.assertNotIn(words, text, name)

    def test_simple_message_is_a_short_pointer_to_writing_std(self):
        text = read("skills", "simple-message", "SKILL.md")
        body = text.split("-->", 1)[1].strip().split("\n")
        self.assertEqual(body[0], "This moved to writing-std; use that.")
        self.assertLessEqual(len(body), 3)
        self.assertNotIn("when_to_use", text, "it no longer offers itself for messages")

    def test_no_shipped_file_names_simple_message_but_its_own_pointer(self):
        named = []
        for part in SHIPPED:
            path = os.path.join(REPO, part)
            found = [path] if os.path.isfile(path) else [os.path.join(top, name) for top, _, names in os.walk(path)
                                                         if "__pycache__" not in top for name in names]
            for file in found:
                if os.path.relpath(file, SKILLS).startswith("simple-message" + os.sep) \
                        or os.path.relpath(file, SKILLS) == ".taken.json":   # hashes by file, no text for people
                    continue
                with open(file, "rb") as source:
                    if b"simple-message" in source.read():
                        named.append(os.path.relpath(file, REPO))
        self.assertEqual(named, [])

    def test_setup_and_the_reviews_page_name_writing_std(self):
        self.assertIn('"writing-std": "', read("bin", "setup.py"), "its line in the setup's Check step")
        self.assertIn("| `writing-std` |", read("docs", "reviews", "README.md"))


if __name__ == "__main__":
    unittest.main()
