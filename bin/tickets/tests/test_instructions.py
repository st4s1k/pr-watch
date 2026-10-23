"""Your instructions (instructions.py, extraprompt.py, through api.py): the list Settings › Tickets keeps in
<state_dir>/instructions/, a text saved as its own file, each change checked and in settings.log; at a start, every
repo's first and then the repo's own, written to the ticket's folder fresh, a skill of yours winning over pr-implement (only the
guard's limits stand above it), and a file that is gone stops the start (Gone). A temporary state folder and home; seconds."""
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
from tickets import api, extraprompt, instructions, skillload  # noqa: E402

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

    def test_add_keeps_a_texts_reach(self):
        story = {"kind": "text", "where": "", "value": "Tell the story's session.", "reach": "story"}
        self.assertEqual(instructions.add(self.state, story, REPOS, self.home), (200, {"ok": True}))
        self.add("text", "Cents.")
        kept = instructions.items(self.state)
        self.assertEqual([one.get("reach") for one in kept], ["story", None], "no reach asked, none kept")
        self.assertEqual(instructions.edit(self.state, {"id": 1, "value": "Tell it."}, REPOS, self.home)[0], 200)
        self.assertEqual(instructions.items(self.state)[0].get("reach"), "story", "an edit that says nothing keeps it")
        self.assertEqual(instructions.edit(self.state, {"id": 1, "value": "Tell it.", "reach": ""}, REPOS,
                                           self.home)[0], 200)
        self.assertNotIn("reach", instructions.items(self.state)[0], "every session again")
        for asked in ({"kind": "file", "value": "~/Notes/coding-rules.md", "reach": "story"},
                      {"kind": "text", "value": "x", "reach": "everyone"}):
            self.assertEqual(instructions.add(self.state, asked, REPOS, self.home)[0], 400, asked)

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

    def parts(self):
        """instructions.md's top, then each part's heading and words, in the page's order."""
        top, *rest = self.written().split("\n## ")
        return top, [tuple(one.split("\n\n", 1)) for one in rest]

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
        self.assertIn(extraprompt.OF_SKILL.format(name="ticket-workflow", skill="pr-implement"), page,
                      "a skill of yours, loaded and winning")
        self.assertIn("Trading: money in cents.", page)
        self.assertNotIn("Payments", page)
        self.assertIn("never merge, push to main or another branch than your own", page, "the limits stay above them all")

    def test_a_story_only_text_stays_out_of_the_shared_file(self):
        self.add("text", "Cents.")
        instructions.add(self.state, {"kind": "text", "value": "Tell the story's session.", "reach": "story"}, REPOS,
                         self.home)
        extraprompt.write(self.state, "trading", self.folder, "pr-implement", self.home)
        shared = os.path.join(self.folder, extraprompt.SHARED)
        with open(shared) as page:
            self.assertIn("Cents.", page.read())
        self.assertIn("Tell the story's session.", self.written())
        with open(shared) as page:
            self.assertNotIn("Tell the story's session.", page.read())
        instructions.remove(self.state, {"id": 1})
        extraprompt.write(self.state, "trading", self.folder, "pr-implement", self.home)
        self.assertFalse(os.path.exists(shared), "only texts for the story's session: nothing for the reviews")
        self.assertIn("Tell the story's session.", self.written())

    def test_a_skill_of_yours_wins_over_pr_implement_and_only_the_guard_s_limits_stand_above_it(self):
        self.add("skill", "ticket-workflow")
        line = extraprompt.write(self.state, "trading", self.folder, "pr-implement", self.home)
        top, [(head, words)] = self.parts()
        self.assertEqual(head, "1. Every repo: the skill ticket-workflow")
        self.assertIn("come on top of the pr-implement skill and win over it", top)
        for decided in ("the branch's name", "commits", "the PR's title and description", "scope", "the order of the work",
                        "what to check"):
            self.assertIn(decided, top, "what yours decide is named: the PR's description too")
        self.assertIn("Only pr-watch's limits stand above them", top)
        self.assertIn("never merge, push to main or another branch than your own", top)
        self.assertIn("in Jira, only a comment or a move on your own tickets", top)
        self.assertIn("leave a step the guard refuses out, never try it", top)
        self.assertNotIn("only adds checks", top + words + line, "the 2026-10-12 rule is replaced")
        self.assertIn("win over it", line, "the first prompt says so too")
        self.assertIn("loaded in your system prompt from the start", words)
        self.assertIn("Where it differs from the pr-implement skill, the ticket-workflow skill wins.", words)

    def test_where_a_skill_says_to_ask_or_wait_a_switch_of_pr_watch_s_that_is_on_wins(self):
        self.add("skill", "ticket-workflow")
        extraprompt.write(self.state, "trading", self.folder, "pr-implement", self.home)
        top, [(_, words)] = self.parts()
        for said in ("Build by itself", "Merge", "a Jira move set to by itself", "the switch wins",
                     "With the switch off, ask on the ticket's row with the ask command"):
            self.assertIn(said, top)
        self.assertIn("to ask or wait for your user's word follow that rule", words)

    def test_build_it_is_the_word_to_push_an_ide_step_is_left_out_and_a_skill_s_notes_never_go_in_the_tickets_folder(self):
        self.add("skill", "ticket-workflow")
        extraprompt.write(self.state, "trading", self.folder, "pr-implement", self.home)
        top, _ = self.parts()
        for said in ("Build it, or Build by itself on, is their word to push your branch and open its PR, ready",
                     "needs your user at their terminal or their IDE is left out",
                     "A skill's notes file in the tickets folder (such as a WORK.md) is never written there",
                     "$WORK/plan.md and notes.md stand for it"):
            self.assertIn(said, top)

    def test_a_text_added_after_a_skill_still_wins_where_they_differ(self):
        self.add("skill", "ticket-workflow")
        self.add("text", "Name the branch after the ticket only.")
        extraprompt.write(self.state, "trading", self.folder, "pr-implement", self.home)
        top, parts = self.parts()
        self.assertEqual([head for head, _ in parts], ["1. Every repo: the skill ticket-workflow",
                                                       "2. Every repo: their text"], "the text after the skill")
        self.assertEqual(parts[1][1].strip(), "Name the branch after the ticket only.", "a text as it is, no limit")
        self.assertIn("in this order: where two differ, the later one wins", top)
        self.assertIn("a file, a text and a skill alike", top, "a skill is no longer the lesser kind")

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


class Loaded(Folders):
    """The skills a start loads into the session's system prompt (skillload.py), written to <folder>/skills.md."""

    def setUp(self):
        super().setUp()
        self.folder = os.path.join(self.state, "tickets", "API-7")
        os.makedirs(self.folder)
        self.file(".claude/skills/pr-implement/SKILL.md", "---\nname: pr-implement\n---\nPLAN-THEN-BUILD-STEPS\n")
        self.file(".claude/skills/ticket-workflow/SKILL.md", "---\nname: ticket-workflow\n---\nBRANCH-IS-FEATURE-KEY, "
                  "check with `verify-changes` and write by `code-style-rules`.\n")
        self.file(".claude/skills/verify-changes/SKILL.md", "---\nname: verify-changes\n---\nRUN-THE-SMALLEST-CHECK\n")
        self.file(".claude/skills/code-style-rules/SKILL.md", "---\nname: code-style-rules\n---\nNO-FIELD-INJECTION\n")
        self.file(".claude/skills/writing-std/SKILL.md", "---\nname: writing-std\n---\nPOINT-FIRST\n")

    def loaded(self, repo="trading"):
        path = skillload.write(self.state, repo, self.folder, "pr-implement", self.home)
        self.assertEqual(path, os.path.join(self.folder, skillload.FILE))
        with open(path) as page:
            return page.read()

    def test_pr_implement_and_each_skill_your_instructions_name_are_in_the_file_before_the_first_tool_call(self):
        self.add("skill", "ticket-workflow")
        page = self.loaded()
        self.assertLess(page.index("PLAN-THEN-BUILD-STEPS"), page.index("BRANCH-IS-FEATURE-KEY"), "pr-implement first")
        self.assertIn("## Skill: ticket-workflow", page)

    def test_the_code_and_test_skills_a_named_skill_points_to_come_with_it_and_those_it_does_not_name_stay_out(self):
        self.add("skill", "ticket-workflow")
        page = self.loaded()
        self.assertIn("RUN-THE-SMALLEST-CHECK", page, "verify-changes: the skill names it")
        self.assertIn("NO-FIELD-INJECTION", page, "code-style-rules: the skill names it")
        self.assertNotIn("POINT-FIRST", page, "writing-std: no loaded skill names it")

    def test_with_no_skill_named_only_pr_implement_is_loaded(self):
        self.add("text", "Money in cents.")
        page = self.loaded()
        self.assertIn("PLAN-THEN-BUILD-STEPS", page)
        for other in ("BRANCH-IS-FEATURE-KEY", "RUN-THE-SMALLEST-CHECK", "NO-FIELD-INJECTION", "POINT-FIRST"):
            self.assertNotIn(other, page)

    def test_a_skill_of_another_repo_is_not_loaded(self):
        self.add("skill", "ticket-workflow", "payments")
        self.assertNotIn("BRANCH-IS-FEATURE-KEY", self.loaded("trading"))

    def test_a_pointed_to_skill_that_is_not_installed_is_left_out_and_each_skill_comes_once(self):
        self.add("skill", "ticket-workflow")
        self.add("skill", "ticket-workflow", "trading")
        shutil.rmtree(os.path.join(self.home, ".claude", "skills", "code-style-rules"))
        page = self.loaded()
        self.assertNotIn("NO-FIELD-INJECTION", page)
        self.assertEqual(page.count("BRANCH-IS-FEATURE-KEY, check"), 1)

    def test_a_pointed_to_skill_that_points_to_another_brings_it_whatever_the_order(self):
        self.add("skill", "ticket-workflow")
        self.file(".claude/skills/verify-changes/SKILL.md", "---\nname: verify-changes\n---\nRUN-IT, in `writing-std` words\n")
        self.assertIn("POINT-FIRST", self.loaded(), "writing-std is named by verify-changes, which comes after it")

    def test_a_start_with_pr_implement_gone_removes_an_old_skills_file(self):
        self.loaded()
        shutil.rmtree(os.path.join(self.home, ".claude", "skills", "pr-implement"))
        self.assertEqual(skillload.write(self.state, "trading", self.folder, "pr-implement", self.home), "")
        self.assertFalse(os.path.exists(os.path.join(self.folder, skillload.FILE)))

    def test_a_skill_s_own_folder_is_named_so_its_other_files_can_be_read(self):
        self.add("skill", "ticket-workflow")
        self.assertIn(os.path.join(self.home, ".claude", "skills", "ticket-workflow"), self.loaded())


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
