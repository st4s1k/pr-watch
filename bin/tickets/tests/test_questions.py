"""Questions for others (questions.py): a session's question for someone else, kept in parts, each part plain and
short; only one that blocks stops its ticket; copied as text or for Jira, choices each on its own line; answered with
the link to where it was decided, told to the session, and what the session read shown under it. Seconds."""
import os
import shutil
import sys
import tempfile
import unittest
from datetime import datetime, timezone

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from core import files  # noqa: E402
from tickets import decisions, questions, starts, work  # noqa: E402

AT = datetime(2026, 10, 20, 10, 0, tzinfo=timezone.utc)
LINK = "https://example.atlassian.net/wiki/adr-012"
THREAD = "https://example.slack.com/archives/C01/p1760"


def parts(**more):
    return dict({"title": "A booking cancelled after check-in: refund the price, or keep the fee?",
                 "why": "The two rules say opposite things after check-in.",
                 "case": "Booking 4471, price 10.00, fee 5.00, checked in. The guest cancels an hour later.",
                 "rules": [{"name": "ADR-012 Cancels", "link": LINK, "says": "A cancel refunds the price."},
                           {"name": "ADR-019 Checked-in stays", "link": LINK + "9", "says": "A checked-in stay never changes."}],
                 "today": "The code refunds the price and keeps the fee: the customer gets 10.00.",
                 "choices": ["Refund the price and the fee.", "Keep the booking and refund nothing."],
                 "pick": "a", "pickWhy": "a cancel undoes the booking.",
                 "checked": "The story's notes and Jira comments, the cancels thread of 2 Oct."}, **more)


class FakeHost:
    def __init__(self):
        self.lines = []

    def clock(self):
        return AT

    def config(self):
        return {}

    def log(self, state_dir, line):
        self.lines.append(line)


class FakeActs:
    def __init__(self):
        self.messages = []

    def tell(self, config, record, text, once=""):
        self.messages.append((record.get("session"), text))
        return "sent", ""


class Questions(unittest.TestCase):

    def setUp(self):
        self.state = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.state)
        for key in ("ABC-8", "ABC-9"):
            os.makedirs(work.folder(self.state, key))

    def ask(self, key="ABC-8", blocks="AC 3, the cancel after check-in", **more):
        return questions.ask(self.state, key, "architect", blocks, parts(**more), AT, "session")

    def test_part_over_25_words_refused_with_why(self):
        long = " ".join(["word"] * 30) + "."
        with self.assertRaises(ValueError) as said:
            self.ask(case=long)
        self.assertEqual(str(said.exception), "case: a sentence of 30 words, 25 at most: word word word word word word "
                                              "word word …")
        self.assertEqual(questions.listed(self.state, AT), [], "nothing kept")

    def test_missing_link_in_rule_refused(self):
        with self.assertRaises(ValueError) as said:
            self.ask(rules=[{"name": "ADR-012 Cancels", "link": "", "says": "A cancel refunds the price."}])
        self.assertIn("rule 1", str(said.exception))
        with self.assertRaises(ValueError):
            self.ask(choices=["Only one."])

    def test_blocking_one_stops_only_its_criterion(self):
        blocking = self.ask()
        self.ask(key="ABC-9", blocks="")
        self.assertEqual([one["id"] for one in questions.blocking(self.state, "ABC-8")], [blocking])
        self.assertEqual(questions.blocking(self.state, "ABC-9"), [], "built as the ticket says")
        kinds = {row["key"]: row["kind"] for row in questions.listed(self.state, AT)}
        self.assertEqual(kinds, {"ABC-8": "blocks", "ABC-9": "built"})

    def test_copies_hold_parts_in_order_choices_own_lines(self):
        self.ask()
        row = questions.listed(self.state, AT)[0]
        text = row["copies"]["text"]["plain"]
        lines = text.splitlines()
        self.assertEqual(lines[0], "ABC-8: A booking cancelled after check-in: refund the price, or keep the fee?")
        order = [text.index(part) for part in ("The two rules", "Booking 4471", "ADR-012 Cancels (", "Today: The code",
                                               "Which one?", "a) Refund", "b) Keep", "c) Something else", "My pick is a,")]
        self.assertEqual(order, sorted(order))
        for choice in ("a) Refund the price and the fee.", "b) Keep the booking and refund nothing.",
                       "c) Something else"):
            self.assertIn(choice, lines, "each choice on its own line")
        jira = row["copies"]["jira"]["plain"]
        self.assertTrue(jira.startswith("*Question for the architect: A booking cancelled after check-in"))
        sections = [jira.index(name) for name in ("The case", "What the rules say", "What the code does today",
                                                  "The choices", "Our pick", "Waits on this", "Already checked")]
        self.assertEqual(sections, sorted(sections))
        self.assertIn(f"* [ADR-012 Cancels|{LINK}]: A cancel refunds the price.", jira.splitlines())
        self.assertIn("a) Refund the price and the fee.", jira.splitlines())
        self.assertIn("<b>", row["copies"]["jira"]["html"])
        self.assertIn(f'<a href="{LINK}">ADR-012 Cancels</a>', row["copies"]["text"]["html"])

    def test_a_bad_role_is_refused_before_the_ticket_waits(self):
        with self.assertRaises(ValueError):
            questions.asked(self.state, "ABC-8", "x" * 70, "AC 3", parts(), AT)
        self.assertFalse(os.path.exists(os.path.join(self.state, "state-machine.log")), "no state changed")
        self.assertEqual(questions.listed(self.state, AT), [])

    def test_send_without_link_refused(self):
        asked = self.ask()
        for link in ("", "the thread"):
            status, said = questions.answer(FakeHost(), self.state, FakeActs(), "ABC-8", asked, "(a), agreed.", link)
            self.assertEqual((status, said["message"]), (400, questions.NO_LINK))

    def started(self):
        files.write_json(starts.path(self.state), {"ABC-8": {
            "key": "ABC-8", "repo": "api", "state": "started", "session": "s1", "name": "ABC-8 · Implementing",
            "tmux": "pr-watch+dev-api-ABC-8", "where": "/w"}})

    def test_send_tells_session_and_keeps_answer(self):
        self.started()
        asked, acts = self.ask(), FakeActs()
        self.assertEqual(questions.answer(FakeHost(), self.state, acts, "ABC-8", asked, "(a), agreed.", THREAD),
                         (200, {"ok": True}))
        [(session, text)] = acts.messages
        self.assertEqual(session, "s1")
        self.assertIn(f"pr-watch-ctl.sh decided ABC-8 {asked}", text)
        self.assertIn(THREAD, text)
        self.assertIn("(a), agreed.", text)
        row = questions.listed(self.state, AT)[0]
        self.assertEqual(row["answer"]["text"], "(a), agreed.")
        self.assertEqual(row["answer"]["link"], THREAD)
        self.assertEqual(questions.blocking(self.state, "ABC-8"), [], "answered: it blocks no more")

    def test_an_answer_again_replaces_its_decision(self):
        self.started()
        asked = self.ask()
        questions.answer(FakeHost(), self.state, FakeActs(), "ABC-8", asked, "(a), agreed.", THREAD)
        questions.answer(FakeHost(), self.state, FakeActs(), "ABC-8", asked, "(b) after all.", THREAD + "2")
        self.assertEqual([(one["id"], one["text"]) for one in decisions.listed(self.state, "ABC-8")],
                         [("d1", "(b) after all.")])
        self.assertEqual(questions.listed(self.state, AT)[0]["answer"]["text"], "(b) after all.")

    def test_a_question_leaves_the_list_once_its_session_read_the_answer(self):
        self.started()
        files.write_json(questions.path(self.state, "ABC-8"), {"questions": []})
        open_one, answered, read = self.ask(), self.ask(), self.ask()
        for one in (answered, read):
            questions.answer(FakeHost(), self.state, FakeActs(), "ABC-8", one, "(a), agreed.", THREAD)
        questions.read(self.state, "ABC-8", read, "refund the price and the fee", AT)
        self.assertEqual(sorted(row["id"] for row in questions.listed(self.state, AT)), sorted([open_one, answered]))
        kept = {one["id"]: one for one in questions.kept(self.state, "ABC-8")}
        self.assertEqual(kept[read]["read"]["said"], "refund the price and the fee", "kept whole")
        self.assertEqual(kept[read]["answer"]["link"], THREAD)
        with self.assertRaises(ValueError):
            questions.read(self.state, "ABC-8", "q9", "anything", AT)

if __name__ == "__main__":
    unittest.main()
