"""Your instructions (instructions.py, extraprompt.py, through api.py): the list Settings › Tickets keeps in
<state_dir>/instructions/, a text saved as its own file, each change checked and in settings.log; at a start, every
repo's first and then the repo's own, written to the ticket's folder fresh, a skill as rules, and a file that is gone
stops the start (Gone). A temporary state folder and home; seconds."""
import os
import shutil
import sys
import tempfile
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from kit import Kit  # noqa: E402
from tickets import api, extraprompt, instructions  # noqa: E402

REPOS = ["trading", "payments"]


class Folders(unittest.TestCase):
    """A state folder, and a home with a rules file and two installed skills (one PR Watch's own)."""

    def setUp(self):
        self.state = tempfile.mkdtemp(prefix="pr-watch-instructions-")
        self.home = tempfile.mkdtemp(prefix="pr-watch-instructions-home-")
        self.addCleanup(shutil.rmtree, self.state, True)
        self.addCleanup(shutil.rmtree, self.home, True)
        self.rules = self.file("Notes/coding-rules.md", "Name tests after the rule they check.\n")
        for name in ("ticket-workflow", instructions.OWN):
            self.file(f".claude/skills/{name}/SKILL.md", f"---\nname: {name}\n---\n")

    def file(self, where, text):
        path = os.path.join(self.home, where)
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "w") as out:
            out.write(text)
        return path

    def add(self, kind, value, where=""):
        return instructions.add(self.state, {"kind": kind, "where": where, "value": value}, REPOS, self.home)


class Instructions(Folders):

    def test_a_file_a_skill_and_a_text_are_kept_in_order_the_text_in_a_file_of_its_own(self):
        self.assertEqual(self.add("file", "~/Notes/coding-rules.md"), (200, {"ok": True}))
        self.assertEqual(self.add("text", "Use AssertJ, never Hamcrest.\nNo mocks of our own code."), (200, {"ok": True}))
        self.assertEqual(self.add("skill", "ticket-workflow", "trading"), (200, {"ok": True}))
        kept = instructions.items(self.state)
        self.assertEqual([(one["id"], one["where"], one["kind"], one["value"]) for one in kept],
                         [(1, "", "file", "~/Notes/coding-rules.md"), (2, "", "text", "use-assertj-never-hamcrest-no"),
                          (3, "trading", "skill", "ticket-workflow")])
        with open(os.path.join(self.state, "instructions", "use-assertj-never-hamcrest-no.md")) as text:
            self.assertEqual(text.read(), "Use AssertJ, never Hamcrest.\nNo mocks of our own code.\n",
                             "a text is a file beside the list, never in config.json")
        shown = instructions.listed(self.state, REPOS, self.home)
        self.assertEqual([one["gone"] for one in shown["items"]], ["", "", ""])
        self.assertEqual(shown["items"][1]["text"], "Use AssertJ, never Hamcrest.\nNo mocks of our own code.\n")
        self.assertEqual((shown["repos"], shown["skills"]), (REPOS, ["ticket-workflow"]),
                         "PR Watch's own skill always runs: it is never one of yours")
        with open(os.path.join(self.state, "settings.log")) as log:
            lines = log.read().splitlines()
        self.assertEqual(len(lines), 3)
        self.assertTrue(lines[2].endswith("config changed: your instructions: skill ticket-workflow (trading) added"),
                        lines[2])

    def test_what_cannot_be_kept_is_refused_with_why(self):
        refused = [self.add("file", "~/Notes/gone.md"), self.add("file", "Notes/coding-rules.md"),
                   self.add("skill", "not-installed"), self.add("skill", instructions.OWN),
                   self.add("text", "  \n "), self.add("file", "~/Notes/coding-rules.md", "elsewhere"),
                   self.add("prompt", "anything")]
        self.assertEqual([status for status, _ in refused], [400] * 7)
        self.assertEqual([said["message"] for _, said in refused[:6]],
                         ["No file at ~/Notes/gone.md", "Write the file's whole path, from / or ~/",
                          "No installed skill named not-installed", "No installed skill named pr-implement",
                          "Write the text", "elsewhere is not one of your repos"])
        self.assertEqual(instructions.items(self.state), [], "nothing kept")
        self.assertFalse(os.path.exists(os.path.join(self.state, "settings.log")))

    def test_edit_keeps_the_kind_and_writes_a_text_to_its_file_and_remove_takes_the_file_with_it(self):
        self.add("text", "Use AssertJ.")
        self.add("file", self.rules)
        name = instructions.items(self.state)[0]["value"]
        self.assertEqual(instructions.edit(self.state, {"id": 1, "where": "payments", "value": "Use AssertJ only.",
                                                        "kind": "file"}, REPOS, self.home), (200, {"ok": True}))
        self.assertEqual(instructions.items(self.state)[0], {"id": 1, "where": "payments", "kind": "text", "value": name})
        self.assertEqual(instructions.text_of(self.state, name), "Use AssertJ only.\n")
        self.assertEqual(instructions.edit(self.state, {"id": 2, "where": "", "value": "~/Notes/gone.md"}, REPOS,
                                           self.home)[1]["message"], "No file at ~/Notes/gone.md")
        self.assertEqual(instructions.remove(self.state, {"id": 1}), (200, {"ok": True}))
        self.assertFalse(os.path.exists(instructions.text_file(self.state, name)))
        self.assertEqual([one["id"] for one in instructions.items(self.state)], [2])
        self.assertEqual(instructions.remove(self.state, {"id": 1})[0], 400, "gone already")
        self.add("text", "Use AssertJ.")
        self.assertEqual(instructions.items(self.state)[-1]["id"], 3, "an id is never given twice while the list holds it")

    def test_a_repo_no_longer_watched_is_said_and_an_edit_keeps_it(self):
        self.add("text", "Cents.", "trading")
        shown = instructions.listed(self.state, ["payments"], self.home)["items"]
        self.assertEqual(shown[0]["watched"], False, "it applies to no start: the list greys it")
        self.assertEqual(instructions.edit(self.state, {"id": 1, "where": "trading", "value": "Cents only."}, ["payments"],
                                           self.home), (200, {"ok": True}), "its own repo stays")
        self.assertEqual(instructions.edit(self.state, {"id": 1, "where": "web", "value": "x"}, ["payments"],
                                           self.home)[1]["message"], "web is not one of your repos")
        self.assertEqual(instructions.listed(self.state, REPOS, self.home)["items"][0]["watched"], True)

    def test_a_file_or_skill_gone_says_so_on_the_list(self):
        self.add("file", "~/Notes/coding-rules.md")
        self.add("skill", "ticket-workflow")
        os.remove(self.rules)
        shutil.rmtree(os.path.join(self.home, ".claude", "skills", "ticket-workflow"))
        self.assertEqual([one["gone"] for one in instructions.listed(self.state, REPOS, self.home)["items"]],
                         ["your rules file is gone: ~/Notes/coding-rules.md", "your skill is gone: ticket-workflow"])


class Extra(Folders):
    """The extra prompt of a start: extraprompt.write(), as api.extra() runs it."""

    def setUp(self):
        super().setUp()
        self.folder = os.path.join(self.state, "tickets", "API-7")
        os.makedirs(self.folder)

    def written(self):
        with open(os.path.join(self.folder, extraprompt.FILE)) as page:
            return page.read()

    def test_every_repo_s_come_first_then_the_repo_s_own_and_another_repo_s_never(self):
        self.add("text", "Trading: money in cents.", "trading")
        self.add("file", "~/Notes/coding-rules.md")
        self.add("text", "Payments: never log a card.", "payments")
        self.add("skill", "ticket-workflow")
        line = extraprompt.write(self.state, "trading", self.folder, "pr-implement", self.home)
        self.assertEqual(line, extraprompt.LINE.format(skill="pr-implement",
                                                       path=os.path.join(self.folder, "instructions.md")))
        page = self.written()
        heads = [one for one in page.splitlines() if one.startswith("## ")]
        self.assertEqual(heads, ["## 1. Every repo: the file ~/Notes/coding-rules.md", "## 2. Every repo: the skill "
                                 "ticket-workflow", "## 3. trading: their text"], "the repo's own last: it wins")
        self.assertIn("Name tests after the rule they check.", page)
        self.assertIn(extraprompt.AS_RULES.format(name="ticket-workflow"), page, "a skill as rules, never its steps")
        self.assertIn("Trading: money in cents.", page)
        self.assertNotIn("Payments", page)
        self.assertIn("never merge, push to main or another branch", page, "the limits stay above them all")

    def test_a_file_is_read_fresh_at_each_start(self):
        self.add("file", self.rules)
        extraprompt.write(self.state, "trading", self.folder, "pr-implement", self.home)
        self.file("Notes/coding-rules.md", "Use AssertJ.\n")
        extraprompt.write(self.state, "trading", self.folder, "pr-implement", self.home)
        self.assertIn("Use AssertJ.", self.written())
        self.assertNotIn("Name tests after", self.written())

    def test_a_gone_file_stops_the_start_and_says_which(self):
        self.add("file", "~/Notes/coding-rules.md")
        os.remove(self.rules)
        with self.assertRaises(api.Gone) as gone:
            extraprompt.write(self.state, "trading", self.folder, "pr-implement", self.home)
        self.assertEqual(str(gone.exception), "your rules file is gone: ~/Notes/coding-rules.md")

    def test_none_for_the_repo_adds_nothing_and_an_old_page_goes(self):
        self.add("text", "Payments only.", "payments")
        open(os.path.join(self.folder, extraprompt.FILE), "w").close()
        self.assertEqual(extraprompt.write(self.state, "trading", self.folder, "pr-implement", self.home), "")
        self.assertFalse(os.path.exists(os.path.join(self.folder, extraprompt.FILE)))


class Routes(unittest.TestCase):
    """Settings › Tickets' addresses (api.routes()): each change answers the list after it."""

    def test_add_edit_and_remove_answer_the_list(self):
        kit = Kit(config={"repos": [{"name": "trading", "repo": "acme/trading"}]}).plug(api)
        self.addCleanup(kit.close)
        table = api.routes(kit, lambda config: {}, None)
        status, got = table["POST", api.INSTRUCTIONS + "/add"]({"kind": "text", "where": "trading", "value": "Cents."},
                                                               kit.state_dir)
        self.assertEqual((status, got["ok"], got["repos"], [one["text"] for one in got["items"]]),
                         (200, True, ["trading"], ["Cents.\n"]))
        status, got = table["POST", api.INSTRUCTIONS + "/edit"]({"id": 1, "where": "web", "value": "x"}, kit.state_dir)
        self.assertEqual((status, got["message"], len(got["items"])), (400, "web is not one of your repos", 1))
        status, got = table["POST", api.INSTRUCTIONS + "/remove"]({"id": 1}, kit.state_dir)
        self.assertEqual((status, got["items"]), (200, []))
        self.assertEqual(table["GET", api.INSTRUCTIONS]({}, kit.state_dir)[1]["items"], [])

    def test_its_changes_answer_only_on_the_mac(self):
        self.assertEqual(api.LOCAL, ("/api/tickets/instructions/", "/api/tickets/mine"))
        self.assertTrue(all(path.startswith(api.LOCAL) for path in api.CHANGES), "a path on the Mac, a text it follows")
        self.assertFalse(api.INSTRUCTIONS.startswith(api.LOCAL), "the list itself shows on the phone too")


if __name__ == "__main__":
    unittest.main()
