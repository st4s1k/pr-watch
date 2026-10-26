"""A chat's own session (bin/chatstart.py): the fixed list it launches with, the guard's words, and the launch itself
with a fake Hands. No tmux, no Claude Code: the rules are read as Claude Code reads them (tests/permrules.py)."""
import os
import shutil
import sys
import tempfile
import unittest
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, TESTS)
import background  # noqa: E402
import chatstart  # noqa: E402
import devhands  # noqa: E402
import jobfiles  # noqa: E402
from chat import api as chat  # noqa: E402
from guard import api as guard  # noqa: E402
from core import paneinput  # noqa: E402
from permrules import runs  # noqa: E402
from test_ticketsend import Hands as SendHands, TIMED_OUT  # noqa: E402

USE = chat.Spec(name="mini", skill="writing-std", kind="planning", tools=("note",), ctl_words=("mini-word",))
APP = "/Applications/PR Watch.app/Contents/Resources/pr-watch/bin"   # a space: each path in both quotes


class Rules(unittest.TestCase):

    def allowed(self):
        with mock.patch.object(jobfiles, "ctl", return_value=f"{APP}/pr-watch-ctl.sh"), \
                mock.patch.object(chatstart, "HERE", APP):
            flags = chatstart.rules_of(USE)
        self.assertEqual(flags[:2], ["--permission-mode", "dontAsk"])
        return flags[flags.index("--allowedTools") + 1:]

    def test_the_session_runs_a_fixed_list_in_dont_ask_mode(self):
        allowed = self.allowed()
        for rule in ("Read", "Skill(writing-std)"):
            self.assertIn(rule, allowed)
        for rule in ("Grep", "Glob"):                       # this Claude Code has neither tool: its reads are PR Watch's words
            self.assertNotIn(rule, allowed)
        self.assertEqual([rule for rule in allowed if rule.startswith("Skill(")], ["Skill(writing-std)"])
        self.assertNotIn("Write", allowed)
        self.assertFalse([rule for rule in allowed if rule.startswith("Bash(") and "pr-watch-ctl.sh" not in rule])

    def test_pr_watchs_command_with_only_the_words_of_its_chat_and_its_spec(self):
        allowed = self.allowed()
        ctl = f"{APP}/pr-watch-ctl.sh"
        for quote in ("'", '"'):
            for command in ('chat ab12cd34 say "Hello"', 'chat ab12cd34 changed "Estimate" --old 3 --new 5',
                            'mini-word x'):
                self.assertTrue(runs(f"{quote}{ctl}{quote} {command}", allowed, []), (quote, command))
            for command in ("shutdown", "auto-merge-on", "report \"x\"", "claim-ticket ABC-1", "errors-ack 3"):
                self.assertFalse(runs(f"{quote}{ctl}{quote} {command}", allowed, []), (quote, command))

    def test_new_ticket_reads_with_pr_watchs_words(self):
        ctl, spec = f"{APP}/pr-watch-ctl.sh", chat.spec_of("New ticket")
        with mock.patch.object(jobfiles, "ctl", return_value=ctl), mock.patch.object(chatstart, "HERE", APP):
            flags = chatstart.rules_of(spec)
        allowed = flags[flags.index("--allowedTools") + 1:]
        self.assertIn("Read", allowed)
        self.assertFalse({"Grep", "Glob"} & set(allowed))
        # a rule is `<word> *`: a bare word does not match, so the session says `board open` and `prs all`
        for command in ('code api "refund"', "code api show src/a.py", "board open", 'board "refund"', "prs all", "prs api",
                        "pr-checks api 7", "refs grep refund", "refs show architecture docs/a.md"):
            self.assertTrue(runs(f"'{ctl}' {command}", allowed, []), command)
        for command in ("shutdown", "merge api 7", "report \"x\"", "reply api 7 all x"):
            self.assertFalse(runs(f"'{ctl}' {command}", allowed, []), command)
        limits = guard.limits(["/state/chats/ab12cd34"], jira_site="acme.atlassian.net", ctl_words=chat.ctl_words_of(spec))
        for word in ("code", "board", "prs", "pr-checks", "refs"):
            self.assertIn(word, limits["ctl_words"], word)

    def test_the_guard_holds_the_same_words(self):
        limits = guard.limits(["/state/chats/ab12cd34"], jira_site="acme.atlassian.net",
                              ctl_words=chat.ctl_words_of(USE))
        call = lambda command: guard.check({"tool_name": "Bash", "tool_input": {"command": command},
                                            "cwd": "/state/chats/ab12cd34"}, limits)
        ctl = f"{APP}/pr-watch-ctl.sh"
        self.assertEqual(call(f'"{ctl}" chat ab12cd34 say "Hi"'), "")
        self.assertEqual(call(f'"{ctl}" mini-word 1'), "")
        self.assertTrue(call(f'"{ctl}" shutdown'))
        self.assertTrue(call(f'"{ctl}" auto-merge-on'))
        self.assertTrue(call("gh pr merge 5"), "a merge is refused")


class Hands:
    def __init__(self, refuse=""):
        self.refuse, self.launched = refuse, []

    def ready(self, config, now, skill):
        if self.refuse:
            raise devhands.Refused(self.refuse)
        self.skill = skill

    def launch(self, config, repo, window, where, session, name, text, limits, flags=(), rules=None, resume=False):
        self.launched.append({"repo": repo, "window": window, "where": where, "session": session, "name": name,
                              "text": text, "limits": limits, "flags": list(flags), "rules": rules, "resume": resume})


class Launch(unittest.TestCase):

    def setUp(self):
        self.tmp = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.tmp, True)
        for patcher in (mock.patch.dict(os.environ, {"CLAUDE_CONFIG_DIR": os.path.join(self.tmp, "claude")}),
                        mock.patch.object(background, "trust")):
            patcher.start()
            self.addCleanup(patcher.stop)
        chat.add_spec(USE)
        self.addCleanup(chat.SPECS.pop, "mini", None)
        self.config = {"state_dir": os.path.join(self.tmp, "state"), "jira_site": "https://acme.atlassian.net/"}
        os.makedirs(self.config["state_dir"])
        self.record = {"id": "ab12cd34", "spec": "mini", "args": {}}

    def test_it_starts_in_the_chats_folder_in_a_window_of_its_own(self):
        hands = Hands()
        found = chatstart.Acts(hands).launch(self.config, self.record, "the prompt", chat.tools_of(USE))
        [launched] = hands.launched
        where = os.path.join(self.config["state_dir"], "chats", "ab12cd34")
        self.assertEqual((launched["window"], launched["where"], launched["name"], launched["text"], launched["repo"]),
                         ("pr-watch+chat-ab12cd34", where, "mini chat", "the prompt", {}))
        self.assertEqual((launched["limits"]["folders"][0], launched["limits"]["ctl_words"], launched["limits"]["jira"]),
                         (where, ["chat", "mini-word"], "acme.atlassian.net"))
        self.assertEqual((found["tmux"], found["session"]), ("pr-watch+chat-ab12cd34", launched["session"]))
        self.assertTrue(os.path.isdir(where))
        self.assertEqual(hands.skill, "writing-std")

    def test_a_resume_goes_on_in_the_old_session(self):
        hands = Hands()
        found = chatstart.Acts(hands).launch(self.config, self.record, "more", chat.tools_of(USE), resume="old-id")
        [launched] = hands.launched
        self.assertEqual((launched["session"], launched["resume"], found["session"]), ("old-id", True, "old-id"))

    def test_a_start_that_is_refused_says_why_in_the_chats_words(self):
        with self.assertRaises(chat.Refused) as refused:
            chatstart.Acts(Hands("Claude Code or tmux is not installed")).launch(self.config, self.record, "x", ())
        self.assertEqual(str(refused.exception), "Claude Code or tmux is not installed")


class Uses(unittest.TestCase):

    def test_every_process_that_runs_a_chat_knows_the_same_specs(self):
        import chatuses
        self.addCleanup(chat.SPECS.pop, "listed", None)
        found = chatuses.add_all((chat.Spec(name="listed"),))
        self.assertIn("listed", found)
        for top in ("chatctl.py", "chatstart.py"):                    # the session's command, the watcher and the dashboard
            with open(os.path.join(REPO, "bin", top), encoding="utf-8") as source:
                self.assertIn("import chatuses", source.read(), top)


class Terminal(unittest.TestCase):
    """Open terminal on a chat's no-answer line: the page sends "ticket": "chat:<id>" (dashboard/termsession.py)."""

    def test_open_terminal_attaches_the_chats_window_while_it_runs(self):
        sys.path.insert(0, os.path.join(REPO, "dashboard"))
        import termsession
        from core import files, tmux
        config = {"state_dir": tempfile.mkdtemp()}
        self.addCleanup(shutil.rmtree, config["state_dir"], True)
        request = {"ticket": "chat:ab12cd34", "cols": 80, "rows": 24}
        self.assertEqual(termsession.label(request), "chat ab12cd34")
        with mock.patch.object(tmux, "alive", return_value=True):
            with self.assertRaises(background.Nothing, msg="a chat that is not there"):
                termsession.chosen(config, request, None, None)
            record = {"id": "ab12cd34", "spec": "mini", "args": {}, "session": "s1", "tmux": "pr-watch+chat-ab12cd34", "state": "started"}
            files.write_json(os.path.join(config["state_dir"], "chats", "ab12cd34", "chat.json"), record)
            session, reopened, found, note = termsession.chosen(config, request, None, None)
        self.assertEqual((session["name"], reopened, found["session"], note), ("pr-watch+chat-ab12cd34", False, "s1", ""))


class Delivery(unittest.TestCase):
    """A chat message goes through ticketsend with its mark: tried again, then typed into the window; a send that timed
    out and arrived is not sent again (the maintainer, 2026-10-26: a 529 and a busy session lost messages)."""

    BUSY = ("failed", "API Error: 529 Overloaded. This is a server-side issue, usually temporary.")
    MARK = "(chat ab12cd34 · message 3)"

    def setUp(self):
        self.folder = tempfile.TemporaryDirectory()
        self.addCleanup(self.folder.cleanup)
        self.config, self.log = {"state_dir": self.folder.name}, os.path.join(self.folder.name, "s1.jsonl")
        open(self.log, "w").close()
        self.record = {"id": "ab12cd34", "spec": "mini", "session": "s1", "name": "API-1 · Implementing", "where": "/w",
                       "tmux": "pr-watch+dev-api-API-1"}
        chat.add_spec(USE)

    def tell(self, hands):
        return chatstart.Acts(sender=hands).tell(self.config, self.record, f"hello\n{self.MARK}", self.MARK)

    def test_a_busy_send_is_tried_again_and_goes(self):
        hands = SendHands(self.log, [self.BUSY, ("sent", "")])
        self.assertEqual(self.tell(hands), (True, ""))
        self.assertEqual((len(hands.sent), hands.paused, hands.windows), (2, [20], []))

    def test_timed_out_twice_is_typed_into_the_window(self):
        hands = SendHands(self.log, [TIMED_OUT, TIMED_OUT])
        self.assertEqual(self.tell(hands), (True, ""))
        self.assertEqual(len(hands.windows), 1)

    def test_a_timed_out_send_that_arrived_is_not_sent_again(self):
        hands = SendHands(self.log, [TIMED_OUT], lands={1})
        self.assertEqual(self.tell(hands), (True, ""))
        self.assertEqual((len(hands.sent), hands.windows), (1, []))

    def test_timed_out_and_typing_failed_is_maybe_sent(self):
        hands = SendHands(self.log, [TIMED_OUT, TIMED_OUT], typed=paneinput.NOT_SENT)
        ok, why = self.tell(hands)
        self.assertIsNone(ok)
        self.assertIn("timed out", why)

    def test_a_busy_send_that_never_works_says_why(self):
        hands = SendHands(self.log, [self.BUSY, self.BUSY], typed=paneinput.NOT_SENT)
        ok, why = self.tell(hands)
        self.assertIs(ok, False)
        self.assertIn("529", why)

    def test_a_gone_session_is_not_tried_again(self):
        hands = SendHands(self.log, [("not reached", "the session is gone")])
        ok, _ = self.tell(hands)
        self.assertIs(ok, False)
        self.assertEqual(len(hands.sent), 1)


if __name__ == "__main__":
    unittest.main()
