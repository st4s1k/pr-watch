"""What the review did (bin/reviews/actions.py): the reviewing card's rows, step by step, add up to each step's
count; a finished pass keeps every row. Plain functions. Seconds."""
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from reviews import actions  # noqa: E402

BOOK, BOOK_WHY = actions.BOOK, actions.BOOK_WHY


def book(what):
    return BOOK, what, BOOK_WHY


class Rows(unittest.TestCase):

    def test_the_rows_are_the_cards_and_add_up_to_each_steps_count(self):
        code = [("read", "read `a.py`", "to see it"), ("read", "read `a.py`", "to see it"), book("lock"),
                ("check", "read the CI checks", "")]
        steps = {1: [book("start of pass")], 3: code}
        self.assertEqual(actions.card_did(steps), [
            ["Lock", "pr-watch bookkeeping (start of pass)", BOOK_WHY, 1],
            ["Code", "read `a.py`", "to see it", 2], ["Code", "read the CI checks", "", 1],
            ["Code", "pr-watch bookkeeping (lock)", BOOK_WHY, 1]])
        self.assertEqual(actions.counts(steps), {1: 1, 3: 4})
        many = [("read", f"read {number}", "") for number in range(5)]
        self.assertEqual(actions.action_rows(many, 3), [("read 0", "", 1), ("read 1", "", 1), ("and 3 more", "…", 3)])
        self.assertEqual(actions.action_rows(code, 15)[0], ("read `a.py`", "to see it", 2))

    def test_a_question_written_for_the_lock_is_a_bookkeeping_row_that_moves_the_count(self):
        call = ("Bash", {"command": "'/x/bin/review-plan.py' ask /x/status 'AC 1' 'Does it lock?'"})
        self.assertEqual(actions.act(*call, roots=()), (BOOK, "status"))

    def test_a_finished_pass_keeps_every_row_in_the_order_they_ran(self):
        """Item: "A finished review is one line on its card; "What it did" opens its steps in a panel": the panel shows
        the picked step's every row in the order they ran, the app's bookkeeping rows never hidden, no "N more"."""
        code = [book("status"), *[("read", f"read {n}", "to see it") for n in range(40)], ("read", "read 3", "to see it"),
                book("status")]
        rows = actions.finished_did({1: [book("start of pass")], 3: code})
        self.assertEqual(rows[:2], [
            ["Lock", "pr-watch bookkeeping: start of pass", BOOK_WHY, 1, BOOK],
            ["Code", "pr-watch bookkeeping: status", BOOK_WHY, 2, BOOK]],
            "each bookkeeping row where it first ran, its repeats merged, marked as bookkeeping")
        self.assertEqual([row[1] for row in rows[2:]], [f"read {n}" for n in range(40)], "nothing cut, in the order they ran")
        self.assertEqual((rows[5][3], rows[5][4]), (2, "read"), "a repeat merged where it first ran")
        self.assertEqual(sum(row[3] for row in rows), 1 + len(code), "the × add up to the steps' counts")
        self.assertEqual(len(actions.card_did({3: code})), actions.MAX_ROWS + 1,
                         "the running card keeps the lock's rows: its live view stays as it is")

    def test_a_command_nothing_describes_is_no_row_on_the_card_and_not_counted(self):
        """The card's rows are the lock's: a command with no description and no known pattern (it said only "ran a
        command") is left out, as a refused call; a step left with none counts 0."""
        calls = [("Bash", {"command": "'/x/bin/watch-prs.py' start-pass api 7 s1"}, "", "t0"),
                 ("Bash", {"command": "ls src"}, "", "t1"),
                 ("Bash", {"command": "gh pr diff 7", "description": "Read the diff — to see what changed"}, "",
                  "t2"),
                 ("Bash", {"command": "wc -l a b"}, "", "t3")]
        steps = actions.per_step(calls, {2: 1, 3: 3})
        self.assertEqual(actions.card_did(steps), [
            ["Lock", "pr-watch bookkeeping (start of pass)", BOOK_WHY, 1],
            ["Ticket", "read the diff", "to see what changed", 1]])
        self.assertEqual(actions.counts(steps), {1: 1, 2: 1, 3: 0})
        self.assertIsNone(actions.action("Bash", {"command": "ls src"}, set()))

    def test_pr_watchs_own_scripts_keep_a_row_in_fixed_words(self):
        """pr-watch's own scripts run with no description (calls.py OWN_STEPS): each has fixed words, so leaving out
        what has nothing to say never drops a reference read, a jar read or a reply."""
        app = "'/Applications/PR Watch.app/Contents/Resources/pr-watch/bin/"
        read, reply = ("read", "read the reference repos", ""), ("post", "reply on a finding's thread", "")
        jar = ("read", "read a file of a pinned library", "")
        for command, row in ((f"{app}refs.py' grep -n -e retry-policy architecture", read),
                             (f"{app}refs.py' sync", read),
                             (f"{app}prw' libfile /Users/me/.m2/repository/com/acme/events-1.6.0.jar META-INF/", jar),
                             (f"{app}threadreply.py' api 7 f1 'fixed in 3a4b'", reply),
                             (f"{app}pr-watch-ctl.sh' reply api 7 f1 'fixed'", reply),
                             (f"{app}selfmark.py' api 7 f1 done 'fixed'", book("findings")),
                             (f"{app}settlefinding.py' api 7 f1 agreed 'a null check'", book("findings")),
                             (f"{app}threadread.py' api 7", book("findings")),
                             (f"{app}localreview.py' read api 7", book("findings")),
                             (f"{app}pr-watch-ctl.sh' report 'the push failed'", book("session"))):
            with self.subTest(command=command):
                self.assertEqual(actions.action("Bash", {"command": command}, set()), row)
        said = {"command": f"{app}refs.py' grep -n -e retry-policy architecture",
                "description": "Search the platform repo for the retry policy — to check the retry limit"}
        self.assertEqual(actions.action("Bash", said, set()),
                         ("check", "search the platform repo for the retry policy", "to check the retry limit"),
                         "a reference read the session described keeps its words")
        for command in ("cat refs.py", "cat src/prefs.py", "pr-watch-ctl.sh  reply"):
            with self.subTest(command=command):
                self.assertNotIn(actions.action("Bash", {"command": command}, set()), (read, book("session")))

    def test_a_post_on_github_says_what_it_posted_never_its_text(self):
        """A gh api call that writes (calls.py gh_writes()) is a post in fixed words; a read with -X GET is none."""
        self.assertEqual(actions.action("Bash", {"command": "gh api repos/acme/api/pulls/7/reviews -f event=APPROVE"},
                                        set()), ("post", "approve the PR", ""))
        self.assertEqual(actions.action("Bash", {"command": "gh api -X GET repos/acme/api/pulls/7/comments -f a=b"},
                                        set()), None, "a read with fields: nothing to say without a description")


class SessionLog(unittest.TestCase):

    def test_a_call_the_why_hook_refused_never_ran_and_is_no_row(self):
        """The hook's refusal (background.py why: calls.py WHY_REFUSED) is known by its words in the tool's result."""
        from reviews import calls
        lines = ['{"message": {"content": [{"type": "tool_use", "id": "t1", "name": "Bash", "input": {"command": '
                 '"ls"}}]}}',
                 '{"message": {"content": [{"type": "tool_result", "tool_use_id": "t1", "is_error": true, "content": '
                 f'"PreToolUse:Bash hook error: {calls.WHY_REFUSED}"}}]}}}}']
        refused = set()
        found = actions.tool_calls(lines, refused=refused)
        self.assertEqual([(name, key) for name, _, _, key in found], [("Bash", "t1")])
        self.assertEqual(refused, {"t1"})
        self.assertEqual(actions.per_step(found, {3: 0}, refused), {3: []}, "it never ran: no row, no count")


if __name__ == "__main__":
    unittest.main()
