"""PR Watch's Opus sessions that run alone keep going when a turn ends with work still owed (bin/reviews/keepgoing.py):
each one's first prompt ends with Anthropic's standing paragraph, a Sonnet pass's and a short pass's do not; one idle
with its steps open gets one message naming them, at most twice; one waiting on a prompt, on your answer or on a
background task gets none. The maintainer, 2026-10-15: "queue the rest". Plain functions, a temporary Claude Code
folder, the clock and the window given. Seconds."""
import json
import os
import shutil
import sys
import tempfile
import unittest
from datetime import datetime, timedelta, timezone
from unittest import mock

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from core import files  # noqa: E402
from kit import door_types  # noqa: E402
from reviews import api, keepgoing, launch, models, steps, turn  # noqa: E402

T0 = datetime(2026, 10, 16, 9, 0, tzinfo=timezone.utc)
FIRST = "A standing instruction from the user, the person you are working for. It is about how your turns end. "
LAST = "This does not override the need for confirmation on risky or destructive actions."
ALONE_KINDS = ("full", "recheck", "mine_first", "mine_recheck", "planning", "building")


def stamp(at):
    return at.strftime("%Y-%m-%dT%H:%M:%SZ")


class Folder(unittest.TestCase):
    """A Claude Code folder of its own (CLAUDE_CONFIG_DIR): its settings and the sessions' transcripts."""

    def setUp(self):
        self.tmp = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.tmp, True)
        patched = mock.patch.dict(os.environ, {"CLAUDE_CONFIG_DIR": self.tmp})
        patched.start()
        self.addCleanup(patched.stop)
        for name in ("ANTHROPIC_MODEL",):
            os.environ.pop(name, None)

    def settings(self, **kept):
        files.write_json(os.path.join(self.tmp, "settings.json"), kept)

    def transcript(self, session, *entries):
        folder = os.path.join(self.tmp, "projects", "-w")
        os.makedirs(folder, exist_ok=True)
        with open(os.path.join(folder, f"{session}.jsonl"), "w") as out:
            out.write("".join(json.dumps(entry) + "\n" for entry in entries))


class Paragraph(Folder):

    def test_it_is_anthropics_paragraph_word_for_word(self):
        self.assertTrue(keepgoing.STANDING.startswith(FIRST))
        self.assertTrue(keepgoing.STANDING.endswith(LAST))
        self.assertIn("Four: deciding that this is a good place to report, because the turn has been long or a "
                      "milestone is done.", keepgoing.STANDING)

    def test_each_opus_session_that_runs_alone_ends_its_first_prompt_with_it(self):
        for kind in ALONE_KINDS:
            with self.subTest(kind=kind):
                self.assertEqual(api.standing_paragraph({"kind": kind, "model": "opus", "effort": "high"}),
                                 "\n\n" + keepgoing.STANDING)

    def test_a_sonnet_pass_and_a_short_pass_get_nothing(self):
        for kind in ALONE_KINDS:
            self.assertEqual(keepgoing.standing({"kind": kind, "model": "sonnet"}), "", kind)
        for kind in ("description", "conflict", "checks", "channel"):
            self.assertEqual(keepgoing.standing({"kind": kind, "model": "opus"}), "", kind)

    def test_claude_codes_own_model_counts_as_opus_unless_its_settings_name_another(self):
        own = {"kind": "full", "model": models.OWN}
        self.assertTrue(keepgoing.standing(own), "none named: Claude Code's default, Opus")
        self.settings(model="claude-opus-5-5")
        self.assertTrue(keepgoing.standing(own))
        self.settings(model="sonnet")
        self.assertEqual(keepgoing.standing(own), "")
        self.settings(env={"ANTHROPIC_MODEL": "opus"}, model="sonnet")
        self.assertTrue(keepgoing.standing(own), "the env first, as Claude Code reads it")


class ReviewLaunch(Folder):
    """A review's start puts the paragraph last in its first prompt (launch.start()), through its file."""

    def start(self, kind, model):
        config = {"state_dir": os.path.join(self.tmp, "state"), "tickets_dir": os.path.join(self.tmp, "tickets"),
                  "auto_review": {"models": {kind: {"model": model, "effort": "high"}}}}
        top = mock.Mock()
        top.login_ready.return_value = (True, None)
        top.private_review.return_value, top.private_kind.return_value = None, None
        top.pass_kind.return_value, top.full_flag.return_value = kind, ""
        top.spec_sites.return_value = ["a.example"]
        top.review_tools.return_value, top.review_flags.return_value = [], []
        top.kept_place.return_value, top.full_review.return_value = {}, False
        top.gh_path.return_value = "/bin/gh"
        repo = {"name": "api", "repo": "acme/api", "host": "github.com"}
        said = {}

        def run(*args, **_):
            said["args"] = args
            return mock.Mock(returncode=0, stdout="", stderr="")
        with mock.patch.object(launch.tmux, "run", side_effect=run), \
                mock.patch.object(launch.tmux, "server_of", return_value=None), \
                mock.patch.object(launch.tools, "find", return_value="/bin/claude"), \
                mock.patch.object(launch, "session_env", return_value=[]):
            launch.start(top, config, repo, {"pr": 5}, self.tmp, T0, "s1")
        path = said["args"][said["args"].index("first-prompt") + 1]
        with open(path) as prompt:
            return prompt.read()

    def test_an_opus_review_ends_its_first_prompt_with_the_paragraph(self):
        text = self.start("full", "opus")
        self.assertTrue(text.startswith("Review PR 5 of acme/api"))
        self.assertTrue(text.endswith("\n\n" + keepgoing.STANDING))

    def test_a_sonnet_review_s_first_prompt_is_unchanged(self):
        text = self.start("full", "sonnet")
        self.assertNotIn(FIRST, text)
        self.assertTrue(text.endswith(" minutes after the release."), "the review's prompt as before, to its end")


class ReviewItems(unittest.TestCase):

    def setUp(self):
        self.tmp = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.tmp, True)
        self.status = os.path.join(self.tmp, "status")

    def test_the_steps_from_the_current_one_on_then_end_pass(self):
        self.assertEqual(keepgoing.review_items(self.status), keepgoing.BEFORE, "no status yet: start-pass first")
        files.write_text(self.status, "4 looking for problems\n")
        self.assertEqual(keepgoing.review_items(self.status),
                         "looking for problems, posting comments, posting the verdict, end-pass")

    def test_a_private_review_names_no_step_it_skips(self):
        steps.begin(self.status, steps.PRIVATE)
        files.write_text(self.status, "3 reading the code\n")
        self.assertEqual(keepgoing.review_items(self.status), "reading the code, looking for problems, end-pass")

    def test_a_pass_whose_status_says_it_waits_is_owed_nothing(self):
        files.write_text(self.status, "4 looking for problems\nthe author's answer\n")
        self.assertEqual(keepgoing.review_items(self.status), "")


class Nudge(Folder):

    def record(self, **fields):
        return dict({"session": "s1", "kind": "full", "model": "opus", "effort": "high"}, **fields)

    def row(self, idle_since=T0 - timedelta(minutes=5), **fields):
        return dict({"session": "s1", "pid": 1, "busy": False, "waiting": "", "since": stamp(idle_since),
                     "updated": 1, "started": 1}, **fields)

    def send(self, record, row, now=T0):
        typed = []
        with door_types(typed):
            sent = keepgoing.nudge({"state_dir": self.tmp}, record, "review-api-5",
                                   "posting the verdict, end-pass", now, [row] if row else [])
        return sent, [(window, text.split("\n")[0]) for window, text in typed]

    def test_an_idle_session_with_its_steps_open_is_told_what_is_open(self):
        record = self.record()
        sent, typed = self.send(record, self.row())
        self.assertEqual(sent, "sent")
        self.assertEqual(typed, [("review-api-5", "Your task still has open items: posting the verdict, end-pass. "
                                  "Continue with them. If one is blocked, say what is blocking it.")])
        self.assertEqual((record["nudged"], record["nudgedAt"]), (1, stamp(T0)))

    def test_at_most_twice_a_task_and_again_only_after_it_worked_since(self):
        record = self.record()
        self.assertEqual(self.send(record, self.row())[0], "sent")
        self.assertIsNone(self.send(record, self.row(), T0 + timedelta(minutes=5))[0],
                          "still idle since before the message: it never took it up")
        later = T0 + timedelta(minutes=10)
        self.assertEqual(self.send(record, self.row(T0 + timedelta(minutes=3)), later)[0], "sent")
        self.assertIsNone(self.send(record, self.row(later + timedelta(minutes=3)), later + timedelta(minutes=10))[0],
                          "after the second it is left as today")
        self.assertEqual(record["nudged"], 2)

    def test_the_second_nudge_with_the_same_items_still_goes(self):
        record, texts = self.record(), []
        with door_types(texts):
            for now, since in ((T0, T0 - timedelta(minutes=5)), (T0 + timedelta(minutes=10), T0 + timedelta(minutes=3))):
                keepgoing.nudge({"state_dir": self.tmp}, record, "review-api-5", "end-pass", now,
                                [self.row(since)])
        self.assertEqual(len(texts), 2, "the same items: only the mark tells the second from the first")
        self.assertNotEqual(texts[0][1], texts[1][1])

    def test_none_while_it_works_waits_on_a_prompt_or_just_went_idle(self):
        for row in (self.row(busy=True), self.row(waiting="permission prompt"), self.row(T0 - timedelta(seconds=30)),
                    None):
            with self.subTest(row=row):
                record = self.record()
                self.assertEqual(self.send(record, row), (None, []))
                self.assertNotIn("nudged", record)

    def test_none_while_a_background_task_of_its_latest_turn_runs(self):
        self.transcript("s1", {"type": "user", "message": {"content": "Review PR 5"}},
                        {"type": "assistant", "message": {"content": [{"type": "tool_use", "name": "Bash", "input": {
                            "command": "mvn test", "run_in_background": True}}]}},
                        {"type": "user", "message": {"content": [{"type": "tool_result", "content": "started"}]}},
                        {"type": "assistant", "message": {"content": [{"type": "text", "text": "Waiting."}]}})
        self.assertEqual(self.send(self.record(), self.row()), (None, []))
        self.transcript("s1", {"type": "assistant", "message": {"content": [{"type": "tool_use", "name": "Bash",
                                                                               "input": {"run_in_background": True}}]}},
                        {"type": "user", "message": {"content": "<task-notification>done</task-notification>"}},
                        {"type": "assistant", "message": {"content": [{"type": "text", "text": "Next: Find."}]}})
        self.assertEqual(self.send(self.record(), self.row())[0], "sent", "its result came back: a turn ended on it")

    def test_a_sonnet_session_or_one_that_does_not_run_alone_gets_none(self):
        for record in (self.record(model="sonnet"), self.record(kind="conflict")):
            self.assertEqual(self.send(record, self.row()), (None, []))

    def test_claude_codes_own_model_as_its_transcript_says_it_ran(self):
        self.transcript("s1", {"type": "assistant", "message": {"model": "claude-sonnet-5-5", "content": []}})
        self.assertEqual(self.send(self.record(model=models.OWN), self.row()), (None, []))
        self.transcript("s1", {"type": "assistant", "message": {"model": "claude-opus-5-5", "content": []}})
        self.assertEqual(self.send(self.record(model=models.OWN), self.row())[0], "sent")


class Turn(unittest.TestCase):
    """The sessions' turn (turn.go_on()): a pass that may be waiting for your answer is not told to go on."""

    def setUp(self):
        self.tmp = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.tmp, True)
        self.config = {"state_dir": self.tmp}

    def test_a_pass_that_may_wait_for_your_answer_gets_none(self):
        with mock.patch.object(keepgoing, "nudge") as nudge:
            self.assertEqual(turn.go_on(self.config, "review-api-5", {"asking": stamp(T0)}, T0, "api PR 5",
                                        "background review"), [])
        nudge.assert_not_called()

    def test_an_idle_pass_is_told_its_open_steps_and_it_is_logged(self):
        status = os.path.join(self.tmp, "background", "review-api-5", "status")
        os.makedirs(os.path.dirname(status))
        files.write_text(status, "6 posting the verdict\n")

        def nudge(config, record, window, items, now):
            record["nudged"] = 1
            return "sent"
        with mock.patch.object(keepgoing, "nudge", side_effect=nudge) as told:
            said = turn.go_on(self.config, "review-api-5", {}, T0, "api PR 5", "background review")
        self.assertEqual(told.call_args.args[2:4], ("review-api-5", "posting the verdict, end-pass"))
        self.assertEqual(said, [("api PR 5: background review went idle with its steps open; told to go on with "
                                 "posting the verdict, end-pass (1 of 2, sent) (tmux review-api-5)", None)])


if __name__ == "__main__":
    unittest.main()
