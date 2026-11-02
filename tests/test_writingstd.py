"""The writing-std skill (skills/writing-std): one place for every writing rule. Its check (check.py) lists the
sentences over 25 words and gives the reading grade; the skills that write for people point at it once instead of
repeating its rules, and it never points back: it names no skill, no outside script and no config key, and the Jira
details live in jira-ticket. Everything simple-message held moved in word for word, and no file the app ships names
simple-message but its own pointer. Each rule names the standard behind it, kept in references/ with its address, date
and licence; references/fetch.py fetches the copies again, through a network function the tests swap. No sandbox:
plain functions, one run of the script and the repository's files."""
import importlib.util
import io
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import unittest
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
SKILLS = os.path.join(REPO, "skills")
CHECK = os.path.join(SKILLS, "writing-std", "check.py")
spec = importlib.util.spec_from_file_location("writing_check", CHECK)
check = importlib.util.module_from_spec(spec)
spec.loader.exec_module(check)
REFERENCES = os.path.join(SKILLS, "writing-std", "references")
FETCH = os.path.join(REFERENCES, "fetch.py")
spec = importlib.util.spec_from_file_location("writing_fetch", FETCH)
fetch = importlib.util.module_from_spec(spec)
spec.loader.exec_module(fetch)
readers = fetch.readers
html2md = readers.html2md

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
    "Slack is compact and plain",                             # was "casual": see "Slack is plain sentences"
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
    "A Jira comment or ticket body that names a decision links its source, on the line that names it.",   # any source
    "Write the draft in the colleague's language, and talk to the maintainer in English.",
)
MOVED_TO_JIRA_TICKET = "A story's status comment uses the status template."   # simple-message's, a Jira detail
NOT_PASSED_ON = ("ste100", "iso-24495")                       # their texts may not be copied: where to get them only
SOURCE_LINES = (r"^- \*\*Official source:\*\* https://\S+", r"^- \*\*(?:Fetched|Checked):\*\* \d{4}-\d{2}-\d{2}\b",
                r"^- \*\*Licence:\*\* \S")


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
        self.assertIn("Every text an app or a tool shows or prints follows these too", " ".join(text.split()))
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
        self.assertEqual({os.path.basename(path) for path in scripts}, {"check.py"},
                         "the fetch runs where the skill is built, so the skill does not tell its readers to run it")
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

    def test_no_shipped_file_names_simple_message(self):
        named = []
        for part in SHIPPED:
            path = os.path.join(REPO, part)
            found = [path] if os.path.isfile(path) else [os.path.join(top, name) for top, _, names in os.walk(path)
                                                         if "__pycache__" not in top for name in names]
            for file in found:
                with open(file, "rb") as source:
                    if b"simple-message" in source.read():
                        named.append(os.path.relpath(file, REPO))
        self.assertEqual(named, [])

    def test_no_shipped_skill_folder_is_left_for_simple_message(self):
        for top in ("skills", "skills-prw"):
            self.assertFalse(os.path.exists(os.path.join(REPO, top, "simple-message")), top)

    def test_each_shipped_skill_loads_at_most_400_characters_of_description(self):
        for top in ("skills", "skills-prw"):
            for name in sorted(os.listdir(os.path.join(REPO, top))):
                path = os.path.join(REPO, top, name, "SKILL.md")
                if not os.path.isfile(path):
                    continue
                head = read(top, name, "SKILL.md").split("\n---\n", 1)[0]
                fields = {key: value for key, value in re.findall(r"^(description|when_to_use): (.*)$", head, re.M)}
                loaded = sum(len(value.strip("'")) for value in fields.values())
                self.assertTrue(fields.get("description"), f"{top}/{name}")
                self.assertLessEqual(loaded, 400, f"{top}/{name} loads {loaded} characters")

    def test_setup_and_the_reviews_page_name_writing_std(self):
        self.assertIn('"writing-std": "', read("bin", "skills", "skillfiles.py"), "its line in the setup's Check step")
        self.assertIn("| `writing-std` |", read("docs", "reviews", "README.md"))


def folders():
    return sorted(name for name in os.listdir(REFERENCES) if os.path.isdir(os.path.join(REFERENCES, name))
                  and not name.startswith((".", "__")))


class References(unittest.TestCase):

    def test_every_source_folder_says_where_it_comes_from_when_and_under_which_licence(self):
        self.assertGreaterEqual(len(folders()), 8)
        for name in folders():
            text = read("skills", "writing-std", "references", name, "SOURCE.md")
            for line in SOURCE_LINES:
                self.assertRegex(text, re.compile(line, re.M), name)

    def test_the_standards_that_may_not_be_passed_on_hold_no_text_of_theirs(self):
        for name in NOT_PASSED_ON:
            self.assertEqual(os.listdir(os.path.join(REFERENCES, name)), ["SOURCE.md"], name)
            text = read("skills", "writing-std", "references", name, "SOURCE.md")
            self.assertIn("Nothing is copied here.", text, name)
            self.assertIn("in our own words", text, name)
        self.assertNotIn("ste100", [source["folder"] for source in fetch.SOURCES])
        self.assertNotIn("iso-24495", [source["folder"] for source in fetch.SOURCES])

    def test_the_copied_folders_are_the_ones_the_fetch_keeps_fresh(self):
        copied = [name for name in folders() if os.listdir(os.path.join(REFERENCES, name)) != ["SOURCE.md"]]
        self.assertEqual(sorted(copied), sorted(source["folder"] for source in fetch.SOURCES))
        for source in fetch.SOURCES:
            text = read("skills", "writing-std", "references", source["folder"], "SOURCE.md")
            self.assertIn(f"- **Official source:** {source['home']}", text)
            self.assertIn(f"[{source['licence']}]({source['licence_url']})", text)
        self.assertTrue(os.access(FETCH, os.X_OK), "it is run by its path")

    def test_every_path_the_skill_cites_exists_and_every_source_is_named(self):
        text = read("skills", "writing-std", "SKILL.md")
        cited = set(re.findall(r"references/[\w./-]*[\w/]", text))
        self.assertTrue(cited)
        here = os.path.join(SKILLS, "writing-std")
        self.assertEqual([path for path in sorted(cited) if not os.path.exists(os.path.join(here, path))], [])
        self.assertEqual([name for name in folders() if f"references/{name}/" not in text], [])
        self.assertIn("## Sources", text)

    def test_each_rule_for_every_text_and_each_kind_of_text_names_its_source(self):
        text = read("skills", "writing-std", "SKILL.md")
        rules = re.split(r"\n(?=\d+\. )", text.split("## For every text\n")[1].split("\n## ")[0].strip())
        self.assertEqual(len(rules), 13)
        kinds = re.split(r"\n(?=- \*\*)", text.split("## By kind of text")[1].split("\n## ")[0].strip())[1:]
        kinds = [kind for kind in kinds if not kind.startswith("- **Where a rule gives way**")]
        self.assertEqual(len(kinds), 6)
        for rule in rules + kinds:
            self.assertRegex(rule, r"\((?:[^()]*;\s+references/[^()]+|our own rule)\)", rule)


def page(body, title="A page", footer="licensed under CC-BY-4.0"):
    return (f"<html><head><title>x</title></head><body><nav>Menu</nav><h1>{title}</h1>"
            f"<div class='article-body'>{body}</div><footer>{footer}</footer></body></html>")


def source(**changes):
    found = {"folder": "guide", "name": "A guide", "home": "https://example.org/style/", "kind": "html",
             "root": ("div", "class", "article-body"), "skip": ("feedback",),
             "pages": [("one.md", "https://example.org/style/one"), ("two.md", "https://example.org/style/two")],
             "marker": "CC-BY-4.0", "licence": "CC BY 4.0",
             "licence_url": "https://creativecommons.org/licenses/by/4.0/",
             "licence_note": "Each page says so.", "kept": "Two pages.", "changes": "Converted to Markdown."}
    found.update(changes)
    return found


class Fetch(unittest.TestCase):

    def setUp(self):
        self.root = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.root, True)
        self.web = {"https://example.org/style/one": page("<p>Use <b>active</b> voice.</p>", "One"),
                    "https://example.org/style/two": page("<p>Write short.</p>", "Two")}
        self.moved = {}

    def get(self, url):
        if url not in self.web:
            raise fetch.Stop(f"{url} answers 404, so the page is gone or moved.")
        return self.moved.get(url, url), self.web[url]

    def run_fetch(self, *sources, names=()):
        out, err = io.StringIO(), io.StringIO()
        with mock.patch.object(fetch, "SOURCES", list(sources)), mock.patch("sys.stdout", out), \
                mock.patch("sys.stderr", err):
            code = fetch.main(["fetch.py", *names], get=self.get, root=self.root, today="2026-10-09")
        return code, out.getvalue(), err.getvalue()

    def file(self, *parts):
        with open(os.path.join(self.root, *parts), encoding="utf-8") as found:
            return found.read()

    def test_a_page_becomes_markdown_without_its_menus_and_with_its_links_made_whole(self):
        html = page("<p>See <a href='/style/two'>two</a> and <a href='#top'>top</a>.</p>"
                    "<div class='feedback'>Was this helpful?</div><devsite-thumb-rating>Yes</devsite-thumb-rating>"
                    "<ul><li>Run <code>make</code><ul><li>then <em>wait</em></li></ul></li><li>Stop</li></ul>"
                    "<ol><li>First</li><li>Second</li></ol><table><tr><th>Word</th><th>Use</th></tr>"
                    "<tr><td>abort</td><td>stop | end</td></tr></table><dl><dt>agenda</dt><dd>Say plan.</dd></dl>"
                    "<pre>a  b\n  c</pre><h2>Next <a class='headerlink' href='#n'>¶</a></h2>",
                    "Title <span>here</span>")
        title, text = html2md.convert(html, "https://example.org/style/one", ("div", "class", "article-body"),
                                      ("feedback", "headerlink"))
        self.assertEqual(title, "Title here")
        self.assertEqual(text, "# Title here\n\nSee [two](https://example.org/style/two) and top.\n\n"
                               "- Run `make`\n  - then *wait*\n- Stop\n\n1. First\n2. Second\n\n"
                               "| Word | Use |\n|---|---|\n| abort | stop \\| end |\n\n- **agenda**\n  Say plan.\n\n"
                               "```\na  b\n  c\n```\n\n## Next\n")
        self.assertNotIn("Menu", text)
        self.assertNotIn("helpful", text)
        self.assertEqual(html2md.convert(html, "https://example.org/", ("main", "id", "content")), ("Title here", None))

    def convert(self, body, skip=(), marks=None):
        return html2md.convert(page(body), "https://example.org/style/one", ("div", "class", "article-body"), skip,
                               marks)[1]

    def test_code_stays_even_when_its_class_is_left_out(self):
        text = self.convert("<ol><li><p>Plan it:</p><devsite-code><pre class='devsite-click'>plan -out=<var>NAME</var>"
                            "</pre></devsite-code><p>Run <code class='devsite-x'>plan</code>.</p></li></ol>",
                            skip=("devsite-",))
        self.assertEqual(text, "# A page\n\n1. Plan it:\n\n   ```\n   plan -out=NAME\n   ```\n\n   Run `plan`.\n")

    def test_a_description_that_ends_in_a_table_keeps_the_next_one_apart(self):
        text = self.convert("<dl><dt>master</dt><dd>Avoid it.</dd><dd><table><thead><th>Guidance</th><th>Use</th>"
                            "</thead><tr><td>No</td><td>primary</td></tr></table></dd><dd>See also slave.</dd>"
                            "<dt>Markdown</dt><dd>Capitalize it.</dd></dl>")
        self.assertEqual(text, "# A page\n\n- **master**\n  Avoid it.\n\n  | Guidance | Use |\n  |---|---|\n"
                               "  | No | primary |\n\n  See also slave.\n\n- **Markdown**\n  Capitalize it.\n",
                         "a header row straight under thead, and a blank line before each later entry")

    def test_an_icon_only_mark_is_written_in_words(self):
        text = self.convert("<dl><dt id='a'><span class='icon-avoid'></span>&amp; (ampersand)</dt><dd>Use and.</dd>"
                            "</dl>", marks={"icon-avoid": "(Use with caution)"})
        self.assertIn("- **(Use with caution) & (ampersand)**\n", text)

    def test_inline_code_that_holds_a_backtick_stays_one_span(self):
        self.assertEqual(self.convert("<p>Use backticks (<code>`</code>) or <code>a``b</code>.</p>"),
                         "# A page\n\nUse backticks (`` ` ``) or ```a``b```.\n")

    def test_a_page_whose_text_holder_is_empty_gives_nothing(self):
        self.assertIsNone(self.convert("<div class='feedback'>Was this helpful?</div>", skip=("feedback",)))

    def test_a_fetch_writes_each_page_and_its_source_md_then_says_what_changed(self):
        code, out, err = self.run_fetch(source())
        self.assertEqual((code, err), (0, ""))
        self.assertEqual(out, "guide: one.md new; two.md new.\n")
        self.assertEqual(self.file("guide", "one.md"), "# One\n\nUse **active** voice.\n")
        about = self.file("guide", "SOURCE.md")
        for line in SOURCE_LINES:
            self.assertRegex(about, re.compile(line, re.M))
        self.assertIn("- **Fetched:** 2026-10-09", about)
        self.assertIn("| two.md | https://example.org/style/two |", about)
        self.assertEqual(self.run_fetch(source())[1], "guide: 2 files the same.\n")
        self.web["https://example.org/style/two"] = page("<p>Write shorter.</p>", "Two")
        self.assertEqual(self.run_fetch(source())[1], "guide: two.md changed (+1 −1 lines); 1 file the same.\n")
        code, out, _ = self.run_fetch(source(pages=[("one.md", "https://example.org/style/one")]))
        self.assertEqual(out, "guide: two.md removed, because the source no longer has it; 1 file the same.\n")
        self.assertFalse(os.path.exists(os.path.join(self.root, "guide", "two.md")))

    def test_a_source_that_moved_went_or_changed_its_licence_stops_and_writes_nothing(self):
        self.run_fetch(source())
        before = self.file("guide", "one.md"), self.file("guide", "SOURCE.md")
        self.web["https://example.org/style/one"] = page("<p>New words.</p>", "One")
        self.moved["https://example.org/style/two"] = "https://example.org/guide/two"
        code, out, err = self.run_fetch(source())
        self.assertEqual((code, out), (1, ""))
        self.assertIn("guide: stopped, nothing written. https://example.org/style/two moved to "
                      "https://example.org/guide/two.", err)
        self.assertEqual((self.file("guide", "one.md"), self.file("guide", "SOURCE.md")), before)
        self.moved.clear()
        self.web["https://example.org/style/two"] = page("<p>Write short.</p>", "Two", footer="All rights reserved")
        code, _, err = self.run_fetch(source())
        self.assertEqual(code, 1)
        self.assertIn("no longer says \"CC-BY-4.0\", so the licence may have changed.", err)
        del self.web["https://example.org/style/two"]
        self.assertIn("answers 404", self.run_fetch(source())[2])
        self.assertEqual(self.file("guide", "one.md"), before[0])

    def test_one_stopped_source_does_not_hold_back_the_others(self):
        other = source(folder="other", pages=[("one.md", "https://example.org/style/one")])
        broken = source(pages=[("gone.md", "https://example.org/style/gone")])
        code, out, err = self.run_fetch(broken, other)
        self.assertEqual(code, 1)
        self.assertEqual(out, "other: one.md new.\n")
        self.assertIn("guide: stopped", err)
        self.assertFalse(os.path.exists(os.path.join(self.root, "guide")))

    def test_a_guide_spread_over_files_is_joined_in_its_menu_order(self):
        raw = "https://raw.githubusercontent.com/org/guide/main/"
        self.web.update({
            raw + "LICENSE.md": "CC0 1.0 Universal",
            "https://api.github.com/repos/org/guide/commits/main": json.dumps({"sha": "0123456789abcdef"}),
            raw + "_data/navigation.yml": "about:\n  - href: /about/\nguide:\n  - text: Words\n"
                                          "    href: /guide/words/\n    subnav:\n      - href: '/guide/words/short/'\n"
                                          "      - href: '/guide/words/plain/'\nfooter:\n  - href: /x/\n",
            raw + "_pages/guide/index.md": "---\ntitle: The guide\n---\nWrite for {{ site.name }} readers.\n",
            raw + "_pages/guide/words/index.md": "---\ntitle: 'Words'\nsources:\n  - author: A\n---\n## Why\n\nWords "
                                                "matter.{% include note.html %}\n",
            raw + "_pages/guide/words/short.md": "---\ntitle: Short words\n---\n## Example\n\n#### Detail\n\n"
                                                "```\n# not a heading\n```\n| a   |   b |\n",
            raw + "_pages/guide/words/plain.md": "---\ntitle: Plain words\n---\nUse them.\n",
        })
        guide = {"folder": "plain", "name": "A plain guide", "home": "https://example.org/", "kind": "repo-guide",
                 "repo": "org/guide", "branch": "main", "licence_file": "LICENSE.md",
                 "navigation": "_data/navigation.yml", "menu": "guide", "pages_dir": "_pages", "joined": "guide.md",
                 "marker": "CC0 1.0 Universal", "licence": "Public domain", "licence_url": "https://example.org/cc0",
                 "licence_note": "", "kept": "All.", "changes": "Joined."}
        code, out, err = self.run_fetch(guide)
        self.assertEqual((code, err), (0, ""))
        self.assertEqual(self.file("plain", "guide.md"),
                         "# The guide\n\nWrite for  readers.\n\n## Words\n\n### Why\n\nWords matter.\n\n"
                         "### Short words\n\n#### Example\n\n###### Detail\n\n```\n# not a heading\n```\n| a | b |\n\n"
                         "### Plain words\n\nUse them.\n")
        self.assertIn("- **Version:** Commit 0123456789ab of org/guide, branch main.", self.file("plain", "SOURCE.md"))
        self.web[raw + "LICENSE.md"] = "All rights reserved"
        self.assertEqual(self.run_fetch(guide)[0], 1)

    def test_a_page_with_no_text_left_stops_its_source(self):
        self.web["https://example.org/style/two"] = page("<div class='feedback'>Rate this page</div>", "Two")
        code, _, err = self.run_fetch(source())
        self.assertEqual(code, 1)
        self.assertIn("https://example.org/style/two has no text in a div whose class holds \"article-body\" any more, "
                      "so its layout changed.", err)
        self.assertEqual(os.listdir(self.root), [])

    def test_a_licence_page_is_checked_once_instead_of_every_page(self):
        licence = "https://example.org/LICENSE.rst"
        self.web[licence] = "Creative Commons Attribution-ShareAlike 4.0 International"
        shared = source(licence_page=licence, marker="Creative Commons Attribution-ShareAlike 4.0 International")
        self.assertEqual(self.run_fetch(shared)[:2], (0, "guide: one.md new; two.md new.\n"),
                         "the pages' own footers do not name it")
        self.web[licence] = "All rights reserved"
        code, _, err = self.run_fetch(shared)
        self.assertEqual(code, 1)
        self.assertIn(f"{licence} no longer says", err)

    def test_only_the_folders_named_are_fetched(self):
        other = source(folder="other", pages=[("one.md", "https://example.org/style/one")])
        self.assertEqual(self.run_fetch(source(), other, names=("other",))[:2], (0, "other: one.md new.\n"))
        self.assertEqual(os.listdir(self.root), ["other"])

    def test_a_repositorys_files_keep_their_title_and_their_links_work_from_the_copy(self):
        raw = "https://raw.githubusercontent.com/org/docs/main/"
        self.web.update({
            raw + "LICENSE": "Attribution 4.0 International",
            "https://api.github.com/repos/org/docs/commits/main": json.dumps({"sha": "fedcba9876543210"}),
            raw + "guide/steps/write.md": "---\ntitle: Write steps\nms.date: 1\n---\nSee [voice](~/voice.md), "
                                          "[tips](../tips.md#short), [home](https://example.org/) and "
                                          "[top](#top).\n![A picture](media/steps.png)\n",
        })
        docs = {"folder": "docs", "name": "Docs", "home": "https://docs.example.org/guide/", "kind": "repo-files",
                "repo": "org/docs", "branch": "main", "licence_file": "LICENSE", "repo_dir": "guide/",
                "live_root": "https://docs.example.org/guide/", "pages": [("steps.md", "guide/steps/write.md")],
                "marker": "Attribution 4.0 International", "licence": "CC BY 4.0", "licence_url": "https://x.org/by",
                "licence_note": "", "kept": "One page.", "changes": "Links made whole."}
        self.assertEqual(self.run_fetch(docs)[:2], (0, "docs: steps.md new.\n"))
        self.assertEqual(self.file("docs", "steps.md"),
                         "# Write steps\n\nSee [voice](https://docs.example.org/guide/voice), "
                         "[tips](https://docs.example.org/guide/tips#short), [home](https://example.org/) and top.\n"
                         "![A picture](https://docs.example.org/guide/steps/media/steps.png)\n")
        about = self.file("docs", "SOURCE.md")
        self.assertIn("| steps.md | https://github.com/org/docs/blob/main/guide/steps/write.md |", about)
        self.assertIn("- **Version:** Commit fedcba987654 of org/docs, branch main.", about)

    def test_with_no_live_site_a_link_keeps_its_words_and_an_image_goes(self):
        text = "Ask [us](mailto:), read [rules](/guidelines/words/) or [mail](mailto:a@b.org).\n![Chart](/img/c.png)"
        self.assertEqual(readers.whole_links(text, None, None),
                         "Ask us, read rules or [mail](mailto:a@b.org).\n")

    def test_images_and_links_in_raw_html_are_made_whole_too(self):
        html = '| Go to | <img src="media/x.png" alt="X"/> <a href="../tips.md">tips</a> |'
        self.assertEqual(readers.whole_links(html, "https://docs.example.org/guide/steps/write",
                                             "https://docs.example.org/guide/"),
                         '| Go to | <img src="https://docs.example.org/guide/steps/media/x.png" alt="X"/> '
                         '<a href="https://docs.example.org/guide/tips">tips</a> |')
        self.assertEqual(readers.whole_links(html, None, None), '| Go to |  <a href="../tips.md">tips</a> |',
                         "with no live site the image goes")

    def test_an_unknown_source_is_named_and_nothing_is_fetched(self):
        code, out, err = self.run_fetch(source(), names=("nope",))
        self.assertEqual((code, out), (2, ""))
        self.assertIn("No source is called nope. The sources are guide.", err)
        self.assertEqual(os.listdir(self.root), [])


if __name__ == "__main__":
    unittest.main()
