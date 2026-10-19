"""Start in my session (mysession.py, through api.py): the skill Settings › Tickets keeps, checked and in
settings.log; each row's ⋯ menu, Start in my session or Open terminal; the press claims the ticket before your
session opens, keeps what opened and says it in actions.log, and refuses with why while a session is on the ticket,
without a skill, or when the session does not open (its claim goes again). On the test kit with fake acts and a home
of its own; seconds."""
import os
import shutil
import sys
import tempfile
import unittest
from unittest import mock

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from core import fakes, files  # noqa: E402
from kit import Kit  # noqa: E402
from tickets import api, claims, instructions, mysession, read, starts  # noqa: E402

SITE = "https://acme.atlassian.net"
REPOS = [{"name": "api", "repo": "acme/api", "host": "github.com"}]
MENU = [{"label": "Start in my session", "act": "mine"}]
AGAIN = [{"label": "Open terminal", "act": "term"}]


def row(key, parent="ABC-1", subtask=False):
    return {"key": key, "title": f"{key}'s title", "url": f"{SITE}/browse/{key}", "status": "To Do", "category": "new",
            "type": "Sub-task" if subtask else "Story", "subtask": subtask, "priority": "Medium",
            "parent": {"key": parent, "title": "The story"} if parent else None, "points": 3, "sprint": None,
            "blockedBy": []}


class FakeActs:
    """start.Acts' mine and runs as said: `opened` what it was asked; `fails` the why it raises; `live` the windows
    that run."""

    def __init__(self):
        self.opened, self.fails, self.live = [], None, set()

    def mine(self, config, key, repo, name, prompt):
        if self.fails:
            raise RuntimeError(self.fails)
        self.opened.append((key, repo, name, prompt))
        return {"session": "s-1", "name": name, "tmux": f"pr-watch+mine-{key}", "where": f"/work/{repo}"}

    def runs(self, record):
        return record.get("tmux") in self.live

    def ended(self, config, record):
        return ""

    def prompted(self, record):
        return False

    def live(self, state_dir, record):
        return None

    def dialog(self, record):
        return None


class Setup(unittest.TestCase):
    """A kit with a Jira login and a read of two tickets, and a home with two skills installed (one PR Watch's)."""

    def setUp(self):
        self.home = tempfile.mkdtemp(prefix="pr-watch-mysession-home-")
        self.addCleanup(shutil.rmtree, self.home, True)
        for name in ("ticket-workflow", instructions.OWN):
            path = instructions.skill_file(name, self.home)
            os.makedirs(os.path.dirname(path))
            with open(path, "w") as out:
                out.write(f"---\nname: {name}\n---\n")
        patched = mock.patch.object(instructions, "home", lambda: self.home)
        patched.start()
        self.addCleanup(patched.stop)
        self.jira = fakes.Jira({})
        self.kit = Kit(config={"jira_site": SITE, "repos": REPOS}, jira=self.jira)
        self.addCleanup(self.kit.close)
        self.state, self.acts = self.kit.state_dir, FakeActs()
        files.write_json(read.path(self.state), {"at": "2026-10-06T09:58:00Z", "site": SITE,
                                                 "rows": [row("ABC-8"), row("ABC-11", subtask=True)]})

    def pick(self, skill="ticket-workflow"):
        return mysession.choose(self.state, {"skill": skill})

    def start(self, key="ABC-8", on=None):
        return mysession.start(self.kit, self.state, lambda config: on or {}, self.acts, key)

    def menus(self, found=None):
        return mysession.menus(self.state, read.kept(self.state)["rows"], found or {}, self.acts.runs)


class Choice(Setup):

    def test_an_installed_skill_is_kept_and_said_in_settings_log_none_clears_it(self):
        self.assertEqual(self.pick(), (200, {"ok": True}))
        self.assertEqual(mysession.shown(self.state), {"skill": "ticket-workflow", "gone": ""})
        self.assertEqual(self.pick(""), (200, {"ok": True}))
        self.assertEqual(mysession.skill(self.state), "")
        with open(os.path.join(self.state, "settings.log")) as log:
            said = [line.split(" ", 1)[1].strip() for line in log]
        self.assertEqual(said, ["config changed: Start in my session: ticket-workflow",
                                "config changed: Start in my session: none"])

    def test_a_skill_not_installed_and_pr_watch_s_own_are_refused(self):
        for name in ("nothing-here", instructions.OWN):
            with self.subTest(name=name):
                self.assertEqual(self.pick(name), (400, {"ok": False, "message": f"No installed skill named {name}"}))
        self.assertEqual(mysession.skill(self.state), "")

    def test_a_skill_uninstalled_since_shows_gone(self):
        self.pick()
        shutil.rmtree(os.path.dirname(instructions.skill_file("ticket-workflow", self.home)))
        self.assertEqual(mysession.shown(self.state)["gone"], "your skill is gone: ticket-workflow")

    def test_settings_reads_it_with_the_list_and_picks_it_through_its_address(self):
        routes = api.routes(self.kit, lambda config: {}, self.acts)
        status, said = routes[("POST", api.INSTRUCTIONS + "/mine")]({"skill": "ticket-workflow"}, self.state)
        self.assertEqual((status, said["ok"], said["mine"]["skill"]), (200, True, "ticket-workflow"))
        self.assertEqual(routes[("GET", api.INSTRUCTIONS)]({}, self.state)[1]["mine"],
                         {"skill": "ticket-workflow", "gone": ""})
        self.assertIn(api.MINE, api.LOCAL, "the press answers on the Mac only")


class Menus(Setup):

    def test_no_skill_no_menu_a_skill_gives_every_row_start_in_my_session(self):
        self.assertEqual(self.menus(), {})
        self.pick()
        self.assertEqual(self.menus(), {"ABC-8": MENU, "ABC-11": MENU})

    def test_a_done_ticket_has_no_menu_and_opens_nothing(self):
        finished = dict(row("ABC-9"), status="Done", category="done")
        files.write_json(read.path(self.state), {"at": "2026-10-06T09:58:00Z", "site": SITE,
                                                 "rows": [row("ABC-8"), finished]})
        self.pick()
        self.assertEqual(self.menus(), {"ABC-8": MENU})
        self.assertEqual(self.start("ABC-9"), (404, {"ok": False, "message": "ABC-9 is done"}))
        self.assertEqual((self.acts.opened, claims.kept(self.state)), ([], {}))

    def test_a_session_on_the_ticket_or_its_story_has_no_start(self):
        self.pick()
        self.assertEqual(self.menus({"ABC-8": {"session": "notes"}, "ABC-1": {"session": "story"}}), {})
        starts.claim(self.state, "ABC-8", {"key": "ABC-8", "state": "started"})
        self.assertEqual(self.menus(), {"ABC-11": MENU}, "PR Watch's own session runs on ABC-8")

    def test_the_session_it_opened_gives_open_terminal_while_its_window_runs_whatever_its_name(self):
        self.pick()
        self.assertEqual(self.start(), (200, {"ok": True}))
        self.acts.live.add("pr-watch+mine-ABC-8")
        self.assertEqual(self.menus({"ABC-8": {"session": "ABC-8 · ticket-workflow"}})["ABC-8"], AGAIN)
        self.assertEqual(self.menus()["ABC-8"], AGAIN, "renamed to one without the key: still yours")
        self.assertEqual(self.start(), (409, {"ok": False, "message": "Your session on it runs already: Open terminal "
                                                                      "is in its row's menu"}))
        self.acts.live.clear()
        self.assertEqual(self.menus()["ABC-8"], MENU, "it ended: Start in my session again, the claim kept")

    def test_a_skill_gone_hides_start_in_my_session(self):
        self.pick()
        shutil.rmtree(os.path.dirname(instructions.skill_file("ticket-workflow", self.home)))
        self.assertEqual(self.menus(), {})

    def test_the_tab_s_rows_carry_their_menu_a_story_s_never_its_subtask_s(self):
        self.pick()
        rows = [shown for group in api.answer(self.kit, self.state, lambda config: {}, self.acts)["groups"]
                for one in group["rows"] for shown in [one, *one.get("subtasks", [])]]
        self.assertEqual({one["key"]: one["menu"] for one in rows}, {"ABC-8": MENU, "ABC-1": MENU, "ABC-11": []},
                         "ABC-11's story ABC-1 has it")

    def test_start_in_my_session_on_a_story_someone_else_has_works_on_the_story(self):
        files.write_json(read.path(self.state), {
            "at": "2026-10-06T09:58:00Z", "site": SITE, "rows": [row("ABC-11", subtask=True)],
            "family": [dict(row("ABC-1", parent="EPIC-1"), assignee="Ana Lopes")]})
        self.pick()
        self.assertEqual(self.start("ABC-1"), (200, {"ok": True}))
        self.assertEqual(self.acts.opened, [("ABC-1", "api", "ABC-1 · ticket-workflow",
                                             "Use the ticket-workflow skill: let's work on ABC-1")])
        self.assertEqual(claims.kept(self.state)["ABC-1"]["by"], mysession.BY, "the story's claim holds its subtasks")


class Start(Setup):

    def test_it_claims_the_ticket_then_opens_your_session_with_the_skill_and_keeps_it(self):
        self.pick()
        self.assertEqual(self.start(), (200, {"ok": True}))
        self.assertEqual(self.acts.opened, [("ABC-8", "api", "ABC-8 · ticket-workflow",
                                             "Use the ticket-workflow skill: let's work on ABC-8")])
        self.assertEqual(claims.kept(self.state)["ABC-8"]["by"], mysession.BY, "PR Watch keeps off it")
        self.assertEqual(mysession.kept(self.state), {"ABC-8": {
            "session": "s-1", "name": "ABC-8 · ticket-workflow", "tmux": "pr-watch+mine-ABC-8",
            "where": "/work/api", "repo": "api", "skill": "ticket-workflow", "at": "2026-10-06T10:00:00Z"}})
        self.assertEqual(self.kit.lines, ["ABC-8: Start in my session on My tickets: your session opened in /work/api "
                                          "with the ticket-workflow skill (tmux pr-watch+mine-ABC-8)"])
        self.assertEqual(api.taken(self.kit, self.state, lambda config: {}, "ABC-8")["text"], "You claimed it",
                         "PR Watch's Start is refused there")

    def test_no_skill_or_a_gone_one_opens_nothing(self):
        self.assertEqual(self.start(), (409, {"ok": False, "message": mysession.PICK_FIRST}))
        self.pick()
        shutil.rmtree(os.path.dirname(instructions.skill_file("ticket-workflow", self.home)))
        self.assertEqual(self.start(), (409, {"ok": False, "message": "Your skill is gone: ticket-workflow"}))
        self.assertEqual((self.acts.opened, claims.kept(self.state)), ([], {}))

    def test_a_session_on_it_or_a_ticket_not_yours_opens_nothing(self):
        self.pick()
        self.assertEqual(self.start(on={"ABC-8": {"session": "notes"}}),
                         (409, {"ok": False, "message": "Your session is on it already: notes"}))
        starts.claim(self.state, "ABC-1", {"key": "ABC-11", "state": "starting"})
        self.assertEqual(self.start("ABC-11"), (409, {"ok": False, "message": "PR Watch's session is on ABC-1: Stop it "
                                                                              "on its card first"}))
        self.assertEqual(self.start("ABC-9")[0], 404)
        self.assertEqual((self.acts.opened, claims.kept(self.state)), ([], {}))

    def test_a_session_that_does_not_open_says_why_and_its_claim_goes(self):
        self.pick()
        self.acts.fails = "no local folder of yours for api: set it with the repo's ⋯ in Settings › Repos & rules"
        self.assertEqual(self.start()[1]["message"], "Your session did not open: no local folder of yours for api: "
                                                     "set it with the repo's ⋯ in Settings › Repos & rules")
        self.assertEqual((claims.kept(self.state), mysession.kept(self.state)), ({}, {}))

    def test_pr_watch_s_session_started_just_before_the_claim_opens_nothing(self):
        self.pick()
        claim = claims.claim

        def meanwhile(state_dir, key, by, at):           # Plan by itself, between the first look and the claim
            starts.claim(state_dir, key, {"key": key, "state": "starting"})
            return claim(state_dir, key, by, at)
        with mock.patch.object(claims, "claim", meanwhile):
            self.assertEqual(self.start(), (409, {"ok": False, "message": "PR Watch's session is on ABC-8: Stop it on "
                                                                          "its card first"}))
        self.assertEqual((self.acts.opened, claims.kept(self.state)), ([], {}), "its claim went again")

    def test_a_claim_made_before_stays_when_the_session_does_not_open(self):
        self.pick()
        claims.claim(self.state, "ABC-8", "a terminal", self.kit.clock())
        self.acts.fails = "tmux: no server"
        self.assertEqual(self.start()[0], 409)
        self.assertEqual(claims.kept(self.state)["ABC-8"]["by"], "a terminal")

    def test_the_press_answers_with_the_tab(self):
        self.pick()
        press = api.routes(self.kit, lambda config: {}, self.acts)[("POST", api.MINE)]
        status, said = press({"key": "ABC-8"}, self.state)
        self.assertEqual((status, said["ok"]), (200, True))
        self.assertIn("groups", said["answer"])


if __name__ == "__main__":
    unittest.main()
