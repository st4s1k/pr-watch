"""The README and the docs, one folder per doc (docs/<doc>/README.md with its pictures, so GitHub shows it as soon as
the folder opens; docs/README.md lists them): the README stays short, and every link between them (a page, a
picture, a heading) lands somewhere that exists, as GitHub shows them. ARCHITECTURE.md says what it is, a plugin
architecture, by the name of its rule in DECISIONS.md, and every pointer into it lands on one of its headings."""
import glob
import json
import os
import re
import shutil
import subprocess
import tempfile
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
DOCS = sorted(os.path.relpath(path, REPO) for path in glob.glob(os.path.join(REPO, "docs", "*", "README.md")))
PARTS = sorted(os.path.relpath(path, REPO) for path in glob.glob(os.path.join(REPO, "docs", "*", "*", "README.md")))
PAGES = ["README.md", "docs/README.md"] + DOCS + PARTS
LINK = re.compile(r"\]\(([^)\s]+)\)|<img [^>]*src=\"([^\"]+)\"")


def read(page):
    with open(os.path.join(REPO, page)) as file:
        return file.read()


def headings(text):
    """A page's headings as written, outside code blocks."""
    return re.findall(r"^#{1,6} +(.+?) *$", re.sub(r"```.*?```", "", text, flags=re.S), flags=re.M)


def anchors(text):
    """GitHub's ids for a page's headings: lower case, the words' letters, digits, - and _, spaces as -."""
    found = set()
    for heading in headings(text):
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


POINTER = re.compile(r'\(ARCHITECTURE\.md,\s+"([^"]+)"\)')       # (ARCHITECTURE.md, "The test kit")
POINTED_FROM = ("bin", "tests", "dashboard", "docs")
WITH_POINTERS = (".py", ".js", ".sh", ".md")


def pointers():
    """Each (file, heading) where a file of ours points at a heading of ARCHITECTURE.md, as tests/kit.py does."""
    for top in POINTED_FROM:
        for folder, subfolders, files in os.walk(os.path.join(REPO, top)):
            subfolders[:] = [name for name in subfolders if name not in ("vendor", "__pycache__")]
            for name in files:
                if name.endswith(WITH_POINTERS):
                    path = os.path.relpath(os.path.join(folder, name), REPO)
                    yield from ((path, heading) for heading in POINTER.findall(read(path)))


def settings():
    """Settings as the page draws it: its sections [(id, name, folder)] (SECTIONS, in the sidebar's order; the folder
    is the name: "Repos & rules" is repos-and-rules) and its fields {key: section} (FIELDS, a section's rows kept
    in its component (ui/ticketsettings/, ui/minesettings/, ui/usagetab/; Automation's are the rows of the switch table,
    bin/settings/switchhelp.py, that ui/automation/ lists by id), and the parts drawn
    apart: the repos, rules and groups, the phone switch; and the old single model and effort, which no field shows
    and Save still checks: Model per review reads them as every kind's default)."""
    text = read("dashboard/index.html")
    listed = read("dashboard/ui/settingssections/settingssections.js").split("const SECTIONS = [", 1)[1].split("];", 1)[0]
    fields = text.split("const FIELDS = [", 1)[1].split("];", 1)[0]
    sections = [(id_, name, re.sub(r"[^a-z0-9]+", "-", name.lower().replace("&", "and")).strip("-"))
                for id_, name in re.findall(r'^  \["(\w+)", "([^"]+)", "', listed, flags=re.M)]
    keys = dict(re.findall(r'^  \["([\w.]+)", "[^"]*", "\w+", ".*", "(\w+)"\],$', fields, flags=re.M))
    assert len(keys) == fields.count('\n  ["'), "a row of FIELDS the pattern does not read"
    for part in ("ticketsettings", "minesettings", "usagetab"):                        # a section's own rows
        own = read(f"dashboard/ui/{part}/{part}.js").split("const FIELDS = [", 1)[1].split("];", 1)[0]
        keys.update(re.findall(r'^ +\["([\w.]+)", "[^"]*", "\w+", ".*", "(\w+)"\],$', own, flags=re.M))
    shown = re.findall(r'"(\w+)"', read("dashboard/ui/automation/automation.js").split("const IDS = [", 1)[1].split("];", 1)[0])
    table = dict(re.findall(r'^    Switch\("(\w+)", "([\w.]+)",', read("bin/settings/switchhelp.py"), flags=re.M))
    keys.update({table[id_]: "automation" for id_ in shown})                           # Automation's rows, by id
    keys.update({"repos": "repos", "rules": "repos", "groups": "repos", "phone_access": "phone",
                 "auto_review.model": "reviews", "auto_review.effort": "reviews"})
    return sections, keys


USING = ["header", "cards", "my-prs", "review-queue", "repos", "recent", "errors", "activity", "logs",
         "menu-bar-panel", "phone", "themes", "updates", "tour"]   # the dashboard's parts, in the overview's order
TASKS = ["how-do-i", "ticket-workflow-and-ticket-board"]   # pages of docs/using/ that are no part: tasks across them, and the optional extras
HEADER = {"everyBtn": "1m between checks", "updBtn": "Update", "versionBtn": "The version", "coffeeBtn": "Buy me a coffee",
          "themeBtn": "The theme button", "bellBtn": "The bell", "gearBtn": "⚙ Settings", "powerBtn": "Power",
          "runBtn": "Check now"}                       # each control of the header and the control bar: its words


def function(text, name):
    """The source of one function of the page, up to the next one."""
    body = text.split(f"\nfunction {name}(", 1)[1]
    return re.split(r"\n(?:async )?function |\nconst ", body, maxsplit=1)[0]


def config_rules():
    """bin/setup.py's RULES (what Save and the page check) and prwatch's defaults, read in a throwaway HOME."""
    home = tempfile.mkdtemp(prefix="pr-watch-docs-")
    try:
        code = ("import json, sys; sys.path.insert(0, 'bin'); import prwatch, setup; "
                "print(json.dumps({'rules': setup.RULES, 'defaults': prwatch.DEFAULTS, 'auto': prwatch.AUTO_DEFAULTS,"
                " 'errors': prwatch.ERRORS_DEFAULTS, 'features': prwatch.HOST.settings()}))")
        done = subprocess.run(["/usr/bin/python3", "-c", code], cwd=REPO, capture_output=True, text=True, timeout=30,
                              env={"HOME": home, "PATH": "/usr/bin:/bin", "PR_WATCH_CONFIG": os.path.join(home, "none")})
        assert done.returncode == 0, done.stderr
        found = json.loads(done.stdout)
    finally:
        shutil.rmtree(home, True)
    defaults = {**found["defaults"], **found["features"], "auto_review": found["auto"], "errors": found["errors"]}
    return found["rules"], defaults


def default_of(defaults, key):
    value = defaults
    for part in key.split("."):
        value = value[part]
    return value


def words(text):
    """The words a reader sees: a picture and a link's address are not read, a link's text is."""
    text = re.sub(r"!\[[^\]]*\]\([^)]*\)", "", text)
    return re.findall(r"[\w'’…-]+", re.sub(r"\]\([^)]*\)", "]", text))


HOW_DO_I = "docs/using/how-do-i/README.md"
QUESTIONS = {      # the README's old "To / Do this" table, a heading of the page each
    "Checking": ["Check right now", "Check more or less often", "Check slower at night",
                 "Stop the PR checks for a while", "Turn the watcher off", "Know when main breaks"],
    "Reviews": ["Review one PR now", "See what reviews next", "Run more reviews at once", "Choose what reviews next",
                "Watch a review that runs", "Ask a finished review about what it found", "Conflicts with main",
                "Failing checks"],
    "Your PRs": ["Check your own PR against its ticket", "Have PR Watch build a ticket of yours",
                 "Get the findings into your session", "Ask the review about its findings",
                 "Hold the reviews of your own PRs", "See when your PR's checks fail or still run",
                 "See your teammates' comments on your PRs", "See what merged today", "Merge your PRs by themselves",
                 "Keep your PRs on main"],
    "Settings": ["Set how PRs are reviewed per repo or author", "Pick the model per kind of review", "Change a setting",
                 "Use the keyboard"],
    "Logs and errors": ["Read the logs", "See every session it started, and any rogue one",
                        "Report a PR Watch problem from any session"],
}


class Docs(unittest.TestCase):
    def test_the_readme_is_short_and_the_details_are_in_docs(self):
        """The maintainer, 2026-10-12: "readme doesn't look friendly at all so much text". Under 400 words that a
        reader sees, the main page as its picture (2026-10-19: "need a nice theme there like spring night just showcasing
        the main page"; the themes picture lives on docs/using/themes), a link to each doc, to the list of them and to How do I…; no table: the
        tasks are How do I…'s, and why PR Watch is light is How it works'."""
        readme = read("README.md")
        self.assertLess(len(words(readme)), 400)
        for page in ["docs/README.md", HOW_DO_I] + DOCS:
            with self.subTest(page=page):
                self.assertIn(f"]({page})", readme)
        self.assertIn("](docs/using/dashboard-all.png)", readme)
        self.assertNotIn("themes.png", readme)
        self.assertNotIn("|---", readme)
        self.assertIn("## Why PR Watch is light", read("docs/how-it-works/README.md"))

    def test_how_do_i_answers_each_task_the_readme_s_table_had_in_two_lines(self):
        """Each task of the README's old table is a line of How do I…, under its heading, with a link to the page
        that tells the rest, its answer at most two lines; the docs list and the dashboard's overview link to it."""
        page = read(HOW_DO_I)
        self.assertEqual(sum(map(len, QUESTIONS.values())), 31)
        self.assertEqual(headings(page)[1:], list(QUESTIONS))
        for heading, asked in QUESTIONS.items():
            part = page.split(f"## {heading}\n", 1)[1].split("\n## ", 1)[0]
            answers = re.findall(r"^- \*\*(.+?)\*\*: (.*(?:\n  .*)*)", part, flags=re.M)
            self.assertEqual([question for question, _ in answers], asked, heading)
            for question, answer in answers:
                with self.subTest(question=question):
                    self.assertLessEqual(answer.count("\n"), 1, "one or two lines")
                    self.assertRegex(answer, r"\]\([^)\s]+\)", "a link to the page that tells the rest")
        self.assertIn("](using/how-do-i/README.md)", read("docs/README.md"))
        self.assertIn("](how-do-i/README.md)", read("docs/using/README.md"))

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

    def test_every_settings_section_has_its_page_and_its_picture(self):
        """docs/configuration/<section>/README.md per section of Settings, in the sidebar's order, nothing else
        there; each shows settings-<section>.png beside it; the overview and docs/README.md link to each, in order;
        the picture script takes one per section from the page's own SECTIONS."""
        sections, _ = settings()
        self.assertEqual([id_ for id_, _, _ in sections],
                         ["general", "github", "checking", "automation", "reviews", "usage", "mine", "tickets", "repos", "jira", "updates", "claude",
                          "phone", "advanced"])
        folders = [folder for _, _, folder in sections]
        self.assertEqual(sorted(folders), sorted(os.path.basename(os.path.dirname(page)) for page in PARTS
                                                 if page.startswith("docs/configuration/")))
        overview, listed = read("docs/configuration/README.md"), read("docs/README.md")
        for id_, name, folder in sections:
            with self.subTest(section=name):
                page = f"docs/configuration/{folder}/README.md"
                self.assertTrue(read(page).startswith(f"# Settings → {name}\n"))
                self.assertIn(f"`#settings/{id_}`", read(page))
                picture = f"docs/configuration/{folder}/settings-{folder}.png"
                self.assertIn(picture, {linked for _, linked in links(page)})
                self.assertTrue(os.path.exists(os.path.join(REPO, picture)), picture)
                self.assertIn(f"[{name}]({folder}/README.md)", overview)
                self.assertIn(f"[{name}](configuration/{folder}/README.md)", listed)
        for text, prefix in ((overview, ""), (listed, "configuration/")):
            at = [text.index(f"]({prefix}{folder}/README.md)") for folder in folders]
            self.assertEqual(at, sorted(at), "in the sidebar's order")
        script = read("docs/development/make-screenshots.sh")
        self.assertIn('page.js("SECTIONS.map(([id, name]) => [id, name])")', script)
        self.assertIn('shot(f"settings-{folder}"', script)

    def test_no_shipped_text_names_the_old_jira_and_references_section(self):
        """Settings' "Jira & references" became Jira, its Reference repos moved to Repos & rules: no page, doc, skill
        or message names the old section (dev/ and the history files keep it)."""
        listed = subprocess.run(["git", "ls-files"], cwd=REPO, capture_output=True, text=True, check=True).stdout.splitlines()
        old = [path for path in listed if not path.startswith(("dev/", "tests/")) and path not in ("CHANGELOG.md", "WORK.md")
               and path.endswith((".html", ".js", ".py", ".md", ".sh"))
               and re.search(r"Jira (&|&amp;) references|jira-and-references", read(path))]
        self.assertEqual(old, [])

    def test_every_settings_field_is_on_its_sections_page_once_with_its_default_and_rule(self):
        """Each field of Settings has one line "Key `<key>`, default `<value>`" in all the section pages, on its own
        section's page, its default prwatch's (a string bare, an empty one ""), and each key in RULES quotes its rule
        word for word: change a default or a rule, and its page must say so too."""
        sections, keys = settings()
        rules, defaults = config_rules()
        kinds = {key: rule for key, rule in rules.items() if key.startswith("auto_review.models.")}
        rules = {key: rule for key, rule in rules.items() if key not in kinds}   # Model per review: one line for all
        self.assertGreaterEqual(len(keys), 35)
        self.assertLessEqual(set(rules), set(keys), "every key in RULES is a field")
        pages = {id_: read(f"docs/configuration/{folder}/README.md") for id_, _, folder in sections}
        for key, section in keys.items():
            with self.subTest(key=key):
                line = re.compile(r"^Key `" + re.escape(key) + r"`, default `([^`]*)`", flags=re.M)
                self.assertEqual({id_: len(line.findall(text)) for id_, text in pages.items() if line.search(text)},
                                 {section: 1}, f"{key}: once, on the {section} page")
                value = default_of(defaults, key)
                said = line.search(pages[section]).group(1)
                if key == "state_dir":                   # the checkout's; the page names the app's after it
                    self.assertEqual(said, "~/.pr-watch")
                    continue
                self.assertEqual(said, value if isinstance(value, str) and value else json.dumps(value), key)
                if key in rules:
                    self.assertIn(f"Rule: {rules[key]['rule']}.", pages[section].split(f"Key `{key}`", 1)[1]
                                  .split("\n\n", 1)[0].replace("\n", " "))
        per_kind = pages["reviews"].split("Key `auto_review.models.<kind>`", 1)[1].split("\n\n", 1)[0].replace("\n", " ")
        for rule in {rule["rule"] for rule in kinds.values()}:
            self.assertIn(rule, per_kind, "each kind's rules, on the Reviews page's one line for them")

    def test_every_part_of_the_dashboard_has_its_page_and_its_picture(self):
        """docs/using/<part>/README.md per part of the dashboard, nothing else there but the task pages (TASKS);
        each shows at least one picture of its own folder, which is there; the overview and docs/README.md link to
        each, in the same order."""
        self.assertEqual(sorted(os.path.basename(os.path.dirname(page)) for page in PARTS
                                if page.startswith("docs/using/")), sorted(USING + TASKS))
        overview, listed = read("docs/using/README.md"), read("docs/README.md")
        for part in USING:
            with self.subTest(part=part):
                page = f"docs/using/{part}/README.md"
                self.assertTrue(read(page).startswith("# "))
                self.assertIn("](../README.md)", "\n".join(read(page).splitlines()[:4]), "back to the overview")
                own = [linked for _, linked in links(page) if linked.startswith(f"docs/using/{part}/")
                       and linked.endswith(".png")]
                self.assertTrue(own, f"{page} shows a picture of its own folder")
                for picture in own:
                    self.assertTrue(os.path.exists(os.path.join(REPO, picture)), picture)
        for text, prefix in ((overview, ""), (listed, "using/")):
            at = [text.index(f"]({prefix}{part}/README.md)") for part in USING]
            self.assertEqual(at, sorted(at), "in the overview's order")

    def test_every_control_of_the_header_is_named_on_its_page(self):
        """Each button and switch of the header and the control bar (the page shell, ui/shell/shell.js, from <header>
        to the end of the control bar, and the header's bell, ui/bell/) is named in bold on docs/using/header/README.md:
        a new control needs its words there."""
        page = read("dashboard/ui/shell/shell.js")
        top = page.split("<header>", 1)[1].split("const notices = ", 1)[0] + read("dashboard/ui/bell/bell.js")
        found = re.findall(r'<(?:button|label)\b[^>]*\bid="(\w+)"', top)
        self.assertEqual(sorted(found), sorted(HEADER), "a control with no words in HEADER, or one gone")
        text = read("docs/using/header/README.md")
        for control, words in HEADER.items():
            with self.subTest(control=control):
                self.assertIn(f"**{words}**", text)

    def test_every_button_and_pill_of_a_card_is_named_on_its_page(self):
        """The buttons a card draws (cardOf, reviewNowHtml, Approve in ui/approve/, Next's in ui/nextround/, the
        session's in ui/sessionline/) and its pills (cardOf's own, the level's words) are each named in bold on
        docs/using/cards/README.md, with a failing check's +N more, and its ⋯ menu."""
        page = read("dashboard/index.html")
        code = "".join(function(page, name) for name in ("cardOf", "reviewNowHtml"))
        code += read("dashboard/ui/approve/approve.js") + read("dashboard/ui/nextround/nextround.js")   # Approve; Skip, Back to the list
        code += read("dashboard/ui/sessionline/sessionline.js")   # Stop, Open terminal, Reopen terminal, Export, End session
        buttons = set(re.findall(r">([A-Z][\w ]*)</button>", code))
        buttons |= set(re.findall(r'reviewNowHtml\(pr, asked, "([^"]+)"\)', code))
        buttons |= set(re.findall(r'button\(pr, locks, "([^"]+)"', code))   # Approve, Approve again
        self.assertLessEqual({"Review now", "Go first", "Queued", "Approve", "Approve again", "Skip", "Open terminal", "Reopen terminal", "Export",
                              "Stop", "End session"}, buttons)
        buttons.add("⋯")
        pills = {label.strip() for _, label in re.findall(r'pill\("(\w*)", "([^"]+)"', function(page, "cardOf"))}
        pills |= set(re.findall(r'"([^"]+)"', page.split("const LEVEL_TEXT = {", 1)[1].split("}", 1)[0]))
        self.assertLessEqual({"Stale main", "Changes requested", "Conflicts", "Checks running", "→", "Comments only",
                              "Not reviewed"}, pills)
        text = read("docs/using/cards/README.md")
        for words in sorted(buttons | pills | {"+2 more"}):
            with self.subTest(words=words):
                self.assertIn(f"**{words}", text)

    def test_the_picture_script_takes_every_picture_of_the_parts(self):
        """Each picture in docs/using/ is taken by make-screenshots.sh (shot("<name>"), and named in its --help) or,
        themes.png, by make-theme-preview.sh: retaken at each release, none taken by hand."""
        script = read("docs/development/make-screenshots.sh")
        helped = script.split("\nset -euo pipefail", 1)[0]
        pictures = glob.glob(os.path.join(REPO, "docs", "using", "**", "*.png"), recursive=True)
        self.assertGreaterEqual(len(pictures), 18)
        for picture in pictures:
            name = os.path.basename(picture)
            with self.subTest(picture=name):
                if name == "themes.png":
                    self.assertIn("docs/using/themes/themes.png", read("docs/development/make-theme-preview.sh"))
                    continue
                self.assertIn(f'shot("{name[:-4]}"', script)
                self.assertIn(name, helped.replace("repos.png, recent.png", "repos.png recent.png"))

    def test_each_page_says_what_it_covers_and_links_back_to_the_readme(self):
        for page in PAGES[1:]:
            with self.subTest(page=page):
                back = os.path.relpath("README.md", os.path.dirname(page))
                self.assertIn(f"]({back})", "\n".join(read(page).splitlines()[:4]))


class Map(unittest.TestCase):
    """The maintainer (2026-10-06): "is there a better terminology than lego? a more proffessional one?", then "yes"
    to the plugin architecture."""

    def test_the_map_and_its_rule_say_plugin_architecture(self):
        text = read("ARCHITECTURE.md")
        self.assertNotIn("lego", text.lower(), "the map says plugin architecture")
        rule = re.search(r'\(DECISIONS\.md\)\s+\("([^"]+)"\)', text)
        self.assertIsNotNone(rule, "the map names its rule in DECISIONS.md")
        self.assertIn("plugin architecture", rule.group(1))
        title = re.search(r"^- \*\*" + re.escape(rule.group(1)) + r"[^*]*\*\*", read("DECISIONS.md"), flags=re.M)
        self.assertIsNotNone(title, f"DECISIONS.md has no rule \"{rule.group(1)}\"")
        self.assertNotIn("lego", title.group(0).lower())

    def test_every_pointer_into_the_map_lands_on_one_of_its_headings(self):
        found = set(headings(read("ARCHITECTURE.md")))
        named = list(pointers())
        self.assertIn(("tests/kit.py", "The test kit"), named)
        self.assertEqual([f"{path}: {heading}" for path, heading in named if heading not in found], [])


if __name__ == "__main__":
    unittest.main()
