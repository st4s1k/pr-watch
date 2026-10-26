"""One dev session per ticket (bin/ticketsession.py, bin/tickets/ticketroot.py): every PR of a ticket tells the same session,
chosen once; another one on the ticket gets nothing and the card says so; only the session's name's menu on the card (or a claim) changes it; when
it ends PR Watch says so once and asks. The maintainer (2026-10-07), on a card where two sessions on the branch stood
as round buttons: "this is error prone", then "one dev session per ticket". No sandbox: temporary folders, a fake
session list, a fake send and the clock given; Jira is never asked (no jira_site, or an ask given)."""
import contextlib
import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from datetime import datetime, timedelta, timezone
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "dashboard"))
import answerclock  # noqa: E402
from core import checkround, clock  # noqa: E402
from myprs import api as myprs  # noqa: E402
from devsession import devsession  # noqa: E402
import devtell  # noqa: E402
from health import api as health, sessionlist  # noqa: E402
import minethread  # noqa: E402
import selfreview  # noqa: E402
import tellcard  # noqa: E402
import threadcarry  # noqa: E402
import threadhint  # noqa: E402
import threadsays  # noqa: E402
from tickets import ticketroot  # noqa: E402
import ticketsession  # noqa: E402

T0 = datetime(2026, 10, 7, 9, 0, tzinfo=timezone.utc)
RETRY, DB = "feature/ABC-121-retry", "feature/ABC-122-db"   # two subtasks of the story ABC-120
TIE = "ABC-120 in api"                                 # the story's session in api (bin/devsession/tiekey.py)


def session(name, cwd, since="2026-10-07T08:00:00Z", messaging=True, **more):
    one = dict({"pid": 1000 + sum(map(ord, name)), "session": f"id-{name}", "name": name, "cwd": cwd, "busy": False,
                "tmux": "", "pr_watch": False, "headless": False, "messaging": messaging, "since": since}, **more)
    return dict(one, by_pr_watch=sessionlist.by_pr_watch(one["tmux"]))


@contextlib.contextmanager
def listed(found):
    """Claude Code's session list holds only `found` for any session: health's files_of() and the list's own reads
    (messaging(), named()) alike, never this Mac's real list."""
    with mock.patch.object(health, "files_of", return_value=found), \
            mock.patch.object(sessionlist, "files_of", return_value=found):
        yield


class Fixture:
    """The story ABC-120 with two subtasks in the tickets folder, PRs 199 and 200 on them, two sessions of yours and a
    fake send; tests/test_storynames.py builds on it too."""

    def setUp(self):
        self.tmp = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.tmp, True)
        patched = mock.patch.dict(os.environ, {"CLAUDE_CONFIG_DIR": os.path.join(self.tmp, "claude")})
        patched.start()
        self.addCleanup(patched.stop)
        never = mock.patch.object(ticketroot, "spawn", side_effect=AssertionError("Jira asked"))
        never.start()
        self.addCleanup(never.stop)
        self.config = {"state_dir": os.path.join(self.tmp, "state"), "tickets_dir": os.path.join(self.tmp, "tickets"),
                       "reference_repos": [], "auto_review": {}, "auto_fix": {"on": True},
                       "repos": [{"name": "api", "repo": "acme/api", "host": "github.com"}]}
        os.makedirs(self.config["state_dir"])
        story = os.path.join(self.config["tickets_dir"], "api", "ABC-100", "ABC-120")   # <service>/<EPIC>/<ROOT>
        os.makedirs(story)
        for key in ("ABC-120", "ABC-121", "ABC-122"):
            open(os.path.join(story, f"{key}.xml"), "w").close()
        self.save(199, RETRY)
        self.save(200, DB)
        self.found = [session("API-12", "/work/api", since="2026-10-07T08:30:00Z"), session("API-7", "/work/api-2")]
        self.sent = []

    def save(self, number, branch, **more):
        review = dict({"head": "1" * 40, "branch": branch, "title": "Retry the upload", "findings": [
            {"id": "f1", "file": "src/retry.py", "line": 42, "problem": "The retry never stops.", "fix": ""}]}, **more)
        os.makedirs(os.path.dirname(selfreview.record_path(self.config, "api", number)), exist_ok=True)
        with open(selfreview.record_path(self.config, "api", number), "w") as out:
            json.dump(review, out)
        myprs.put_auto_fix(self.config, "api", number, True, "test")

    def look(self, folder):
        return {"/work/api": ("api", RETRY), "/work/api-2": ("api", DB), "/work/api-3": ("api", "feature/ABC-200-x"),
                "/work/api-main": ("api", "main")}.get(folder, (None, ""))

    def send(self, config, target, text):
        self.sent.append(target["name"])
        return "sent", ""

    def run_once(self, number, at=T0):
        return threadcarry.run(self.config, "api", number, at, send=self.send, found=self.found, look=self.look)

    def chosen(self, number, at=T0):
        return ticketsession.chosen(self.config, "api", number, selfreview.read(self.config, "api", number),
                                    self.found, self.look, at)

    def card(self, number, at=T0):
        shown = self.chosen(number, at)
        return tellcard.card(self.config, "api", number, selfreview.read(self.config, "api", number)["branch"],
                             shown["sessions"], (), 1, shown["ticket"], shown["ended"], claimed=shown["claimed"],
                             menu=devsession.switchable(self.config, "api", self.found, shown["sessions"], self.look))

    def actions(self):
        try:
            with open(os.path.join(self.config["state_dir"], "actions.log")) as source:
                return source.read()
        except OSError:
            return ""


class TicketSession(Fixture, unittest.TestCase):

    # ---------- the ticket ----------

    def test_a_subtasks_story_comes_from_the_tickets_folder_and_is_kept(self):
        self.assertEqual(ticketroot.story(self.config, "ABC-121", T0), "ABC-120", "the folder its export is in")
        self.assertEqual(ticketroot.story(self.config, "ABC-120", T0), "ABC-120", "a story is its own")
        shutil.rmtree(self.config["tickets_dir"])
        self.assertEqual(ticketroot.story(self.config, "ABC-121", T0), "ABC-120", "kept per key")
        self.assertEqual(ticketroot.in_folder(self.config["tickets_dir"], "ABC-1"), None, "no folder: nothing found")

    def test_with_no_jira_site_a_key_found_nowhere_is_its_own_story_and_jira_is_never_asked(self):
        self.assertEqual(ticketroot.story(self.config, "ABC-999", T0), "ABC-999")
        self.assertEqual(ticketroot.read(self.config), {}, "nothing kept: the folder may get it later")

    def test_with_a_jira_site_a_key_found_nowhere_is_asked_once_per_check_and_its_answer_kept(self):
        config, asked = dict(self.config, jira_site="https://acme.atlassian.net"), []
        ask = lambda config, key: asked.append(key)   # noqa: E731
        checkround.begin(config["state_dir"], T0.strftime(clock.STAMP))
        self.assertIsNone(ticketroot.story(config, "ABC-999", T0, ask), "no story while Jira is asked")
        self.assertIsNone(ticketroot.story(config, "ABC-999", T0 + timedelta(minutes=1), ask), "still asked")
        self.assertEqual(ticketroot.story(config, "ABC-999", T0 + timedelta(minutes=30), ask), "ABC-999",
                         "no answer in time: the key itself")
        self.assertEqual(asked, ["ABC-999"], "once while it is asked")
        ran = lambda key: subprocess.CompletedProcess([key], 0, "ABC-999   Sub-task   -> ABC-900   (parent ABC-900 "   # noqa: E731
                                                      "is Story)\n", "")
        self.assertEqual(ticketroot.asked(config, "ABC-999", ran, T0), "ABC-900")
        self.assertEqual(ticketroot.story(config, "ABC-999", T0 + timedelta(minutes=31), ask), "ABC-900")
        failed = lambda key: subprocess.CompletedProcess([key], 3, "", "jira-fetch: no credentials at …\n")   # noqa: E731
        self.assertIsNone(ticketroot.asked(config, "ABC-888", failed, T0), "no Jira login")
        self.assertEqual(ticketroot.story(config, "ABC-888", T0 + timedelta(minutes=59), ask), "ABC-888")
        self.assertEqual(asked, ["ABC-999"], "not asked again within the same check")
        checkround.begin(config["state_dir"], (T0 + timedelta(minutes=1)).strftime(clock.STAMP))
        self.assertIsNone(ticketroot.story(config, "ABC-888", T0 + timedelta(minutes=1), ask))
        self.assertEqual(asked, ["ABC-999", "ABC-888"], "asked again at the next check")
        story = os.path.join(self.config["tickets_dir"], "api", "ABC-800")
        os.makedirs(story)
        open(os.path.join(story, "ABC-888.xml"), "w").close()
        ticketroot.walked.clear()                         # the folder's walk is kept a minute
        self.assertEqual(ticketroot.story(config, "ABC-888", T0 + timedelta(hours=1, minutes=1), ask), "ABC-800",
                         "an export filed later wins at once")

    def test_a_prs_ticket_is_the_story_of_the_key_it_names_else_the_pr_itself(self):
        review = selfreview.read(self.config, "api", 199)
        self.assertEqual(ticketsession.of_pr(self.config, "api", 199, review),
                         {"key": TIE, "ticket": "ABC-120", "keys": {"ABC-120", "ABC-121"}, "repo": "api"})
        self.assertEqual(ticketsession.of_pr(self.config, "api", 199, dict(review, ticket="ABC-122"))["ticket"],
                         "ABC-120", "the key its review read first")
        self.assertEqual(ticketsession.of_pr(self.config, "api", 7, {"branch": "fix/typo", "title": "Typo"}),
                         {"key": "api#7", "ticket": None, "keys": set(), "repo": "api"}, "no key: its own")

    # ---------- one session per ticket ----------

    def test_two_prs_of_one_ticket_tell_the_same_session(self):
        self.run_once(199)
        self.run_once(200)
        self.assertEqual(self.sent, ["API-12", "API-12"], "API-7, on #200's own branch, is told nothing")
        self.assertEqual(ticketsession.read(self.config)[TIE]["session"], "id-API-12")
        self.assertEqual(self.card(200)["state"], "telling")
        self.assertEqual((self.card(200)["name"], self.card(200)["ticket"]), ("API-12", "ABC-120"))

    def test_a_second_session_on_the_ticket_gets_nothing_and_its_warning_line(self):
        self.run_once(199)                                # API-12 is the ticket's before the others come
        self.found.append(session("ABC-120 docs", "/work/api-main", since="2026-10-07T07:30:00Z"))
        self.found.append(session("API-9", "/work/api-3"))   # another ticket: not on this one
        card = self.card(199)
        self.assertEqual([one["name"] for one in card["also"]], ["API-7", "ABC-120 docs"],
                         "on a branch of the ticket, or with its key in its name; the newest discussion first")
        self.assertNotIn("sessions", card, "no picker")
        threadsays.reviewed(self.config, "api", 199, selfreview.read(self.config, "api", 199), T0)
        self.run_once(199, T0 + timedelta(minutes=1))
        self.assertEqual(self.sent, ["API-12", "API-12"], "the others get nothing")

    def test_no_press_but_change_session_changes_who_is_told(self):
        self.run_once(199)
        for do in ("pick", "switch"):
            self.assertEqual(tellcard.press(self.config, "api", 199, do, "id-API-7", "API-7"),
                             (False, "which session?"), "the PR's own presses never change the ticket's session")
        self.assertEqual(ticketsession.read(self.config)[TIE]["session"], "id-API-12")
        self.assertIs(minethread.TELLS["switch"], minethread.give, "a pick in the name's menu: thread-tell, do switch")
        with mock.patch.object(ticketsession.health, "sessions", return_value=self.found):
            self.assertEqual(minethread.give(self.config, "api", 199, {"session": "id-API-7", "name": "API-7"}),
                             (True, "API-7 is the session from now on: every PR of ABC-120 in api tells "
                                    "it"))
            self.assertEqual(minethread.give(self.config, "api", 199, {"session": "id-gone", "name": "API-1"}),
                             (False, "API-1 no longer runs: pick another"))
        self.assertEqual(ticketsession.read(self.config)[TIE]["claimed"], "card", "you gave it: a claim")
        self.run_once(199, T0 + timedelta(minutes=1))
        self.run_once(200, T0 + timedelta(minutes=1))
        self.assertEqual(self.sent, ["API-12", "API-7", "API-7"], "both PRs of the ticket tell the one picked")

    def test_a_send_press_while_stopped_asks_which_session_and_picking_it_again_tells_it_again(self):
        """The maintainer (2026-10-08): Send all after Stop telling sent the findings to the session stopped."""
        self.run_once(199)                                # API-12, the ticket's own, told f1
        tellcard.press(self.config, "api", 199, "stop", "id-API-12", "API-12")
        self.run_once(199, T0 + timedelta(minutes=1))     # the stop, said once
        repos = [{"name": "api", "mine": [{"number": 199, "title": "Retry"}]}]
        with mock.patch.object(minethread.background, "listing", return_value={"sessions": {}}), \
                mock.patch.object(ticketsession.health, "sessions", return_value=self.found):
            self.assertEqual(minethread.send(self.config, repos, {"repo": "api", "pr": 199}),
                             (False, "api #199: you stopped telling API-12, so nothing goes to it. Which session gets "
                                     "it? Pick one in API-12's menu on the card, or choose Tell again there."))
            ok, said = minethread.auto_fix(self.config, repos, {"repo": "api", "pr": 199, "on": True})
            self.assertTrue(ok)
            self.assertIn("you stopped telling API-12: nothing goes to it", said)
            self.assertNotIn("findings", devtell.of(self.config, "api", 199), "nothing owed to it")
            self.run_once(199, T0 + timedelta(minutes=2))
            self.assertEqual(self.sent, ["API-12", "API-12"], "only the stop went")
            minethread.give(self.config, "api", 199, {"session": "id-API-7", "name": "API-7"})
            minethread.give(self.config, "api", 199, {"session": "id-API-12", "name": "API-12"})
        self.assertNotIn("stopped", devtell.of(self.config, "api", 199), "picked again: the stop is over")
        self.run_once(199, T0 + timedelta(minutes=3))
        self.assertEqual(self.sent, ["API-12", "API-12", "API-12"], "told again, the open findings first")

    def test_a_stop_follows_its_session_to_a_new_id_in_the_same_process(self):
        """/clear starts a new session id in the same window: the ticket's claim follows it, and so does the stop."""
        self.run_once(199)
        tellcard.press(self.config, "api", 199, "stop", "id-API-12", "API-12")
        self.run_once(199, T0 + timedelta(minutes=1))     # the stop, said once
        self.found[0] = dict(self.found[0], session="id-API-12-cleared")   # the same process (pid), a new id
        self.run_once(199, T0 + timedelta(minutes=2))
        self.assertEqual(ticketsession.read(self.config)[TIE]["session"], "id-API-12-cleared")
        self.assertEqual(devtell.of(self.config, "api", 199)["stopped"], "id-API-12-cleared")
        self.assertEqual(self.sent, ["API-12", "API-12"], "still stopped: nothing more")
        with mock.patch.object(answerclock.prwatch, "notify_by_rule") as notify:
            answerclock.due(self.config, T0 + timedelta(minutes=25))
            notify.assert_not_called()                    # f1, told at T0, waits: no nudge, no red

    def test_the_names_menu_lists_every_session_of_yours_in_the_repo_the_tickets_first(self):
        """The maintainer (2026-10-08), on a PR tied to a session that said it was not its PR, while the one doing it
        was on no branch of the ticket: "there's no tell another session". The menu lists the ticket's sessions, then
        the rest of yours in a clone of the repo, the most recent first; never one PR Watch started, a headless run
        or a session of another repo."""
        self.found += [session("API-9", "/work/api-3", since="2026-10-07T08:10:00Z"),
                       session("WEB-3", "/work/web", since="2026-10-07T08:20:00Z"),
                       session("pr-watch review", "/work/api", tmux="pr-watch-api-199", pr_watch=True),
                       session("a build", "/work/api", headless=True)]
        self.run_once(199)
        card = self.card(199)
        self.assertEqual((card["name"], [one["name"] for one in card["also"]]), ("API-12", ["API-7"]))
        self.assertEqual([one["name"] for one in card["menu"]], ["API-12", "API-7", "API-9"],
                         "the ticket's first, then another folder of the repo; WEB-3 is in another repo")
        self.assertEqual(set(card["menu"][0]), {"session", "name", "busy", "since", "asked"}, "the shape of `also`'s")

    def test_the_menu_lists_none_pr_watch_started_nor_another_repo_or_folder(self):
        """The card's name menu offered a session PR Watch started for another PR, and one of another repo. It lists
        only yours in a clone of the PR's repo, the ticket's first."""
        def look(folder):
            return ("api", "x") if folder.startswith("/work/api") or "/checkouts/.dev/api-" in folder else (None, "")
        fixes = [session(f"ABC-12{n}", f"/work/checkouts/.dev/api-ABC-12{n}", tmux=f"pr-watch+dev-api-ABC-12{n}")
                 for n in "1234"]
        found = fixes + [session("API-107", "/work/api-9", tmux="pr-watch+dev-api-107"),
                         session("pr-watch-dev", "/work/pr-watch"), session("OPS-77", "/work/ops", tmux="team-repo-ops-77")]
        self.assertEqual(devsession.switchable(self.config, "api", found, [], look), [], "PR Watch's, another repo's")
        found += [session("API-main", "/work/api-main", since="2026-10-07T08:30:00Z"),
                  session("ABC-120", "/work/api-3", tmux="pr-watch+mine-ABC-120", since="2026-10-07T08:00:00Z")]
        taken = [found[-1]]
        self.assertEqual([one["name"] for one in devsession.switchable(self.config, "api", found, taken, look)],
                         ["ABC-120", "API-main"], "yours in the repo: the ticket's first, then the most recent")
        rows = [devsession.row(one) for one in found]     # an ended ticket's menu takes the rows the telling keeps
        self.assertEqual([one["name"] for one in devsession.switchable(self.config, "api", rows, rows[-1:], look)],
                         ["ABC-120", "API-main"], "still none PR Watch started")

    def test_two_sessions_of_one_name_show_their_folders_on_the_card_and_in_its_menu(self):
        """The maintainer, 2026-10-10, on cards naming one session three times "on this ticket too" and a menu
        offering one name twice: "how do I know which session to choose?"."""
        self.found += [session("API-7", "/work/api-3", session="id-API-7-other"), session("WEB-3", "/work/api-main"),
                       session("WEB-3", "/work/api-3", session="id-WEB-3-other")]
        sessionlist.told_apart(self.found)                # as the list gives them
        self.run_once(199)
        card = self.card(199)
        self.assertEqual((card["name"], [one["name"] for one in card["also"]]), ("API-12", ["API-7 · api-2"]),
                         "a name of its own stays as it is")
        self.assertEqual(sorted(one["name"] for one in card["menu"]),
                         ["API-12", "API-7 · api-2", "API-7 · api-3", "WEB-3 · api-3", "WEB-3 · api-main"],
                         "the menu: each with its folder")

    def test_with_no_other_session_on_the_ticket_one_of_another_ticket_and_folder_can_be_picked(self):
        self.found = [self.found[0], session("WEB-3", "/work/api-main")]
        self.run_once(199)
        card = self.card(199)
        self.assertEqual((card["state"], card["also"], [one["session"] for one in card["menu"]]),
                         ("telling", [], ["id-API-12", "id-WEB-3"]), "nobody else on the ticket: the menu has one to pick")
        with mock.patch.object(ticketsession.health, "sessions", return_value=self.found):
            pick = {"do": "switch", "session": "id-WEB-3", "name": "WEB-3"}   # the menu's press, as the page sends it
            self.assertEqual(minethread.TELLS[pick["do"]](self.config, "api", 199, pick),
                             (True, "WEB-3 is the session from now on: every PR of ABC-120 in api tells "
                                    "it"))
        self.run_once(199, T0 + timedelta(minutes=1))
        self.run_once(200, T0 + timedelta(minutes=1))
        self.assertEqual(self.sent, ["API-12", "WEB-3", "WEB-3"], "told from then on, by every PR of the ticket")
        card = self.card(199, T0 + timedelta(minutes=2))
        self.assertEqual((card["name"], [one["name"] for one in card["also"]], [one["name"] for one in card["menu"]]),
                         ("WEB-3", ["API-12"], ["WEB-3", "API-12"]), "the one told before is in the menu now, after it")

    def test_with_nobody_on_the_ticket_the_line_auto_fix_draws_still_lists_your_sessions(self):
        self.found = [session("WEB-3", "/work/api-main"), session("OPS-1", "/work/web")]
        card = self.card(199)
        self.assertEqual((card["state"], [one["name"] for one in card["menu"]]), ("none", ["WEB-3"]),
                         "Auto-fix's starting line, which this becomes (bin/devstart.py), has the menu")

    def test_the_session_ending_says_so_once_and_asks(self):
        self.run_once(199)
        self.found = [one for one in self.found if one["name"] != "API-12"]
        card = self.card(199, T0 + timedelta(minutes=1))
        self.assertEqual((card["state"], card["ended"]), ("ended", {"name": "API-12", "at": "2026-10-07T09:01:00Z"}))
        self.assertEqual([one["name"] for one in card["also"]], ["API-7"], "the menu's candidates")
        self.assertEqual(self.card(200, T0 + timedelta(minutes=5))["ended"]["at"], "2026-10-07T09:01:00Z",
                         "seen once: the ticket's other PR asks the same question")
        self.assertEqual(self.actions().count("its dev session API-12 ended"), 1, "said once")
        self.run_once(199, T0 + timedelta(minutes=6))
        self.assertEqual(self.sent, ["API-12"], "nothing is told meanwhile, not even API-7 on the ticket")
        ticketsession.switch(self.config, "api", 199, "id-API-7", "API-7", found=self.found)
        self.assertEqual(self.card(199, T0 + timedelta(minutes=7))["state"], "telling", "answered: asked no more")
        self.assertEqual(self.actions().count("ended"), 1)

    def test_one_that_comes_back_is_the_tickets_again(self):
        self.run_once(199)
        back = self.found
        self.found = []
        self.assertEqual(self.card(199)["state"], "ended")
        self.found = back
        self.assertEqual(self.card(199)["state"], "telling")
        self.assertNotIn("ended", ticketsession.read(self.config)[TIE])

    def own_window(self):
        """The ticket's session as PR Watch's own fix session runs: in a "pr-watch+" window."""
        self.found[0] = dict(self.found[0], tmux="pr-watch+dev-api-199", by_pr_watch=True)

    def test_a_session_in_a_pr_watch_plus_window_that_runs_is_never_ended(self):
        self.run_once(199)
        self.own_window()
        shown = self.chosen(199, T0 + timedelta(minutes=1))
        self.assertEqual((shown["ended"], [one["name"] for one in shown["sessions"]][:1]), (None, ["API-12"]))
        self.assertNotIn("ended", self.actions())
        self.assertEqual([one["name"] for one in ticketsession.told(shown)][:1], ["API-12"], "still told")

    def test_a_record_ended_by_mistake_loses_its_end_while_its_session_runs(self):
        self.run_once(199)
        ticketsession.change(self.config, TIE, dict(ticketsession.read(self.config)[TIE], ended="2026-10-07T09:01:00Z"))
        self.own_window()
        self.assertIsNone(self.chosen(199, T0 + timedelta(minutes=5))["ended"])
        self.assertNotIn("ended", ticketsession.read(self.config)[TIE])

    def test_a_ready_for_review_card_of_an_ended_session_carries_the_ask(self):
        self.run_once(199)
        self.found = self.found[1:]
        shown = self.chosen(199, T0 + timedelta(minutes=1))
        card = tellcard.card(self.config, "api", 199, "feature/ABC-121-retry", shown["sessions"], (), 1, shown["ticket"],
                             shown["ended"], claimed=shown["claimed"])
        self.assertEqual((card["state"], card["ended"]["name"]), ("ended", "API-12"))

    def test_the_tickets_session_keeps_it_on_another_branch(self):
        self.run_once(199)
        self.found[0] = dict(self.found[0], cwd="/work/api-main")
        self.assertEqual(self.card(200)["name"], "API-12")

    def test_a_pr_with_no_ticket_key_has_one_session_of_its_own(self):
        self.save(201, "fix/typo", title="Fix a typo")
        self.found = [session("A", "/work/typo"), session("B", "/work/typo-2", since="2026-10-07T07:00:00Z")]
        look = lambda folder: {"/work/typo": ("api", "fix/typo"), "/work/typo-2": ("api", "fix/typo")}.get(folder, (None, ""))   # noqa: E731
        threadcarry.run(self.config, "api", 201, T0, send=self.send, found=self.found, look=look)
        self.assertEqual(self.sent, ["A"])
        self.assertEqual(ticketsession.read(self.config)["api#201"]["session"], "id-A")
        shown = ticketsession.chosen(self.config, "api", 201, selfreview.read(self.config, "api", 201), self.found, look)
        self.assertEqual((shown["ticket"], [one["name"] for one in shown["sessions"]]), (None, ["A", "B"]))
        ticketsession.change(self.config, TIE, {"session": "id-API-12", "name": "API-12"})
        threadcarry.forget(self.config, [{"name": "api", "mine": []}])
        self.assertNotIn("api#201", ticketsession.read(self.config), "a PR's own goes with it")
        self.assertIn(TIE, ticketsession.read(self.config), "a ticket's stays for its next PR")

    def test_the_hook_tells_only_the_tickets_session(self):
        with mock.patch.object(threadhint.prwatch, "session_repo", return_value={"name": "api"}), \
                mock.patch.object(threadhint.devsession, "branch_of", return_value=RETRY), \
                listed([{"name": "API-7", "pid": 7}]):
            ticketsession.change(self.config, TIE, {"session": "id-API-12", "name": "API-12"})
            self.assertEqual(threadhint.line(self.config, "id-API-7", "/work/api", T0), "", "not the ticket's own")
            ticketsession.change(self.config, TIE, None)
            self.assertIn("The retry never stops.", threadhint.line(self.config, "id-API-7", "/work/api", T0))
            self.assertEqual((ticketsession.read(self.config)[TIE]["session"],
                              ticketsession.read(self.config)[TIE]["pid"]), ("id-API-7", 7),
                             "the first to hear becomes it")
        config = dict(self.config, jira_site="https://acme.atlassian.net")
        ticketroot.keep(config, "ABC-140", {"asked": T0.strftime(ticketroot.clock.STAMP)})   # Jira asked now
        self.assertFalse(ticketsession.hears(config, "api", 203, {"branch": "feature/ABC-140-x"}, "id-API-9", T0),
                         "Jira still asked for the story: nobody hears, nobody becomes it")
        self.assertEqual(set(ticketsession.read(config)), {TIE})

    # ---------- what the review found ----------

    def test_while_jira_is_asked_nobody_is_chosen_and_a_choice_kept_under_the_subtask_moves_to_its_story(self):
        config = dict(self.config, jira_site="https://acme.atlassian.net")
        self.save(202, "feature/ABC-130-cache")
        self.found.append(session("API-30", "/work/api-4", since="2026-10-07T08:45:00Z"))
        look = lambda folder: ("api", "feature/ABC-130-cache") if folder == "/work/api-4" else self.look(folder)   # noqa: E731
        chosen = lambda: ticketsession.chosen(config, "api", 202, selfreview.read(config, "api", 202), self.found,   # noqa: E731
                                              look, T0)
        with mock.patch.object(ticketroot, "spawn") as asking:
            shown = chosen()
        asking.assert_called_once()
        self.assertEqual((shown["ticket"], shown["sessions"]), ("ABC-130", []), "nobody chosen while it is asked")
        self.assertEqual(ticketsession.read(config), {})
        ticketsession.change(config, "ABC-130 in api", {"session": "id-API-30", "name": "API-30"})   # kept first
        ticketroot.keep(config, "ABC-130", {"story": "ABC-120", "from": "jira"})
        self.assertEqual(chosen()["sessions"][0]["name"], "API-30", "the subtask's choice is the story's")
        self.assertEqual(set(ticketsession.read(config)), {TIE}, "moved, not kept twice")

    def test_a_turn_with_no_session_list_ends_nobody(self):
        ticketsession.change(self.config, TIE, {"session": "id-API-12", "name": "API-12"})
        with mock.patch.object(sessionlist, "sessions", return_value=None):   # the turn's health.once() reads it
            threadcarry.due(self.config, T0, start=lambda *pr: None, look=self.look)
        self.assertNotIn("ended", ticketsession.read(self.config)[TIE], "no list on this Mac: nobody seen gone")
        self.assertNotIn("ended", self.actions())

    def test_the_first_choice_after_the_update_keeps_the_session_the_pr_told(self):
        devtell.change(self.config, "api", 199, {"told": {"session": "id-API-7", "name": "API-7", "status": "delivered",
                                                          "at": "2026-10-07T08:50:00Z"}})
        self.run_once(199)
        self.assertEqual(ticketsession.read(self.config)[TIE]["session"], "id-API-7",
                         "not API-12, the newer discussion: no switch by itself")
        self.assertEqual(self.sent, [], "API-7 has the findings already")

    def test_a_session_cleared_in_its_window_stays_the_tickets(self):
        self.run_once(199)
        cleared = dict(self.found[0], session="id-API-12-after-clear")   # /clear: a new id, the same process
        self.found = [cleared, self.found[1]]
        card = self.card(199, T0 + timedelta(minutes=1))
        self.assertEqual((card["state"], card["session"]), ("telling", "id-API-12-after-clear"))
        self.assertNotIn("ended", self.actions())
        self.assertEqual(ticketsession.read(self.config)[TIE]["session"], "id-API-12-after-clear")

    def test_the_phone_never_gets_what_you_typed(self):
        tell = {"state": "telling", "name": "API-12", "asked": "fix it", "also": [{"name": "API-7", "asked": "x"}],
                "menu": [{"name": "WEB-3", "asked": "y"}]}
        body = {"ok": True, "status": {"myPrs": [{"repo": "api", "thread": {"tell": tell}}, {"repo": "web"}]}}
        phone = minethread.mac_only(body, True)
        self.assertEqual(phone["status"]["myPrs"][0]["thread"]["tell"],
                         {"state": "telling", "name": "API-12", "also": [{"name": "API-7"}],
                          "menu": [{"name": "WEB-3"}]})
        self.assertIn("asked", body["status"]["myPrs"][0]["thread"]["tell"], "the Mac's answer is untouched")


if __name__ == "__main__":
    unittest.main()
