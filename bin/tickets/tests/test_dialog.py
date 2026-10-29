"""Claude Code's own question dialog in the window of PR Watch's session on a ticket (dialog.py, dialogpick.py,
through api.py's POST /api/tickets/choose): an open dialog in its transcript shows on the card with its choices and
the row says "Waits for you", amber; a click sends the keys for that choice to the session's window; a dialog of
several questions takes a click each, the last one submitting them; an answered dialog leaves the card; a stale
click, a choice of several or a window that takes no keys is refused. On the test kit, with the fake acts of
startfixtures; seconds."""
import json
import os
import shutil
import sys
import tempfile
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from core import files  # noqa: E402
from tickets import api, dialog, dialogpick, starts, work  # noqa: E402
from tickets.tests.startfixtures import Setup, row  # noqa: E402

BASE = {"question": "Which branch should the PR target?", "header": "Base", "multiSelect": False,
        "options": [{"label": "main", "description": "the default"}, {"label": "release/2.4", "description": ""},
                    {"label": "the parent's branch", "description": ""}]}
RETRY = {"question": "Does the retry count the first try?", "header": "Retry", "multiSelect": False,
         "options": [{"label": "Yes"}, {"label": "No"}]}
STARTED = {"key": "ABC-8", "repo": "api", "state": "started", "session": "s1", "name": "ABC-8 · Implementing",
           "tmux": "pr-watch+dev-api-ABC-8", "where": "/w",
           "at": "2020-01-01T00:00:00Z"}


def asked(tool_id, *questions):
    return json.dumps({"type": "assistant", "message": {"role": "assistant", "content": [
        {"type": "text", "text": "One question first."},
        {"type": "tool_use", "id": tool_id, "name": dialog.TOOL, "input": {"questions": list(questions)}}]}})


def result(tool_id):
    return json.dumps({"type": "user", "message": {"role": "user", "content": [
        {"type": "tool_result", "tool_use_id": tool_id, "content": "User answered: main"}]}})


class Transcript(unittest.TestCase):

    def test_an_ask_with_no_result_yet_is_open_and_an_answered_one_is_not(self):
        lines = [asked("toolu_1", BASE)]
        self.assertEqual(dialog.open_in(lines), {"id": "toolu_1", "questions": [
            {"text": BASE["question"], "header": "Base", "choices": ["main", "release/2.4", "the parent's branch"],
             "multi": False}]})
        self.assertIsNone(dialog.open_in([*lines, result("toolu_1")]), "answered: it leaves the card")
        self.assertEqual(dialog.open_in([*lines, result("toolu_1"), "not json", asked("toolu_2", RETRY)])["id"],
                         "toolu_2", "the next one")
        self.assertIsNone(dialog.open_in([json.dumps({"type": "assistant", "message": {"content": [
            {"type": "tool_use", "id": "toolu_3", "name": "Bash", "input": {}}]}})]), "another tool is no dialog")

    def test_the_end_of_a_transcript_file_is_read(self):
        folder = tempfile.mkdtemp(prefix="pr-watch-dialog-")
        self.addCleanup(shutil.rmtree, folder, True)
        path = os.path.join(folder, "s1.jsonl")
        files.write_text(path, "\n".join([result("toolu_0"), asked("toolu_1", BASE)]) + "\n")
        self.assertEqual(dialog.read_transcript(path)["id"], "toolu_1")
        self.assertIsNone(dialog.read_transcript(os.path.join(folder, "gone.jsonl")))
        self.assertIsNone(dialog.read_transcript(None))


class OnTheCard(Setup):

    def held(self, *questions):
        self.kit_ = self.kit([row("ABC-8", status="In Progress", category="indeterminate")])
        files.write_json(starts.path(self.state), {"ABC-8": STARTED})
        work.step(self.state, "ABC-8", "build", self.kit_.clock())
        if questions:
            self.acts.dialogs["s1"] = dialog.open_in([asked("toolu_1", *questions)])

    def shown(self):
        return api.answer(self.kit_, self.state, lambda config: {}, self.acts)["groups"][0]["rows"][0]

    def choose(self, question, choice, tool_id="toolu_1"):
        return api.routes(self.kit_, lambda config: {}, self.acts)["POST", api.CHOOSE](
            {"key": "ABC-8", "id": tool_id, "question": question, "choice": choice}, self.state)

    def test_an_open_dialog_shows_on_the_card_with_its_choices_and_the_row_waits_for_you(self):
        self.held(BASE)
        shown = self.shown()
        self.assertEqual((shown["now"]["text"], shown["now"]["tone"], shown["now"]["title"]),
                         ("pick an answer in its window.", "you", BASE["question"]))
        self.assertEqual((shown["card"]["say"], shown["card"]["owner"], shown["card"]["dialog"]),
                         ("pick an answer in its window.", "You:",
                          {"id": "toolu_1", "n": 0, "of": 1, "text": BASE["question"], "header": "Base",
                           "choices": ["main", "release/2.4", "the parent's branch"], "multi": False}))

    def test_a_click_sends_the_keys_for_that_choice_to_its_window(self):
        self.held(BASE)
        status, got = self.choose(0, 2)
        self.assertEqual((status, got["ok"]), (200, True))
        self.assertEqual(self.acts.pressed, [("pr-watch+dev-api-ABC-8", ["Down", "Down", "Enter"])],
                         "as a person would")
        self.assertIsNone(got["answer"]["groups"][0]["rows"][0]["card"]["dialog"], "its answer is on its way")
        self.assertEqual(self.kit_.lines[-1], "ABC-8: your choice on My tickets went to PR Watch's session's window: "
                                              "the parent's branch")
        self.assertEqual(self.choose(0, 0)[0], 409, "a second click on the same question: refused")

    def test_a_dialog_of_two_questions_takes_a_click_each_the_last_submits_them(self):
        self.held(BASE, RETRY)
        self.assertEqual(self.choose(0, 0)[0], 200)
        card = self.shown()["card"]["dialog"]
        self.assertEqual((card["n"], card["of"], card["text"], card["choices"]),
                         (1, 2, RETRY["question"], ["Yes", "No"]))
        self.assertEqual(self.choose(1, 1)[0], 200)
        self.assertEqual(self.acts.pressed, [("pr-watch+dev-api-ABC-8", ["Enter"]),
                                             ("pr-watch+dev-api-ABC-8", ["Down", "Enter", "Enter"])])

    def test_an_answered_dialog_leaves_the_card(self):
        self.held(BASE)
        self.acts.dialogs["s1"] = dialog.open_in([asked("toolu_1", BASE), result("toolu_1")])
        shown = self.shown()
        self.assertEqual((shown["now"]["text"], shown["card"]["dialog"]), ("it builds the change.", None))
        self.assertEqual(self.choose(0, 0)[1]["message"], "Its question in the window changed: look at it again")
        self.assertEqual(self.acts.pressed, [])

    def test_a_stale_click_a_choice_of_several_or_a_window_that_takes_nothing_is_refused(self):
        self.held(BASE)
        self.assertEqual(self.choose(0, 0, tool_id="toolu_0")[0], 409, "another dialog's")
        self.assertEqual(self.choose(0, 3)[0], 400, "no such choice")
        self.acts.takes = False
        self.assertEqual(self.choose(0, 0)[1]["message"], "Its window did not take the keys: pr-watch+dev-api-ABC-8")
        self.assertEqual(self.shown()["card"]["dialog"]["n"], 0, "still its first question")
        self.acts.dialogs["s1"] = dialog.open_in([asked("toolu_1", dict(BASE, multiSelect=True))])
        self.assertEqual(self.choose(0, 0)[1]["message"], "It takes several choices: answer it in its window")
        files.write_json(starts.path(self.state), {"ABC-8": dict(STARTED, state="ended")})
        self.assertEqual(dialogpick.choose(self.kit_, self.state, self.acts, "ABC-8",
                                           {"id": "toolu_1", "question": 0, "choice": 0}),
                         (409, {"ok": False, "message": "PR Watch's session is not on ABC-8"}))


if __name__ == "__main__":
    unittest.main()
