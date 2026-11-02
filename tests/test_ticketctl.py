"""pr-watch-ctl.sh step and ask (bin/ticketctl.py): PR Watch's own session on a ticket says the step it starts and asks
you one question, kept in the ticket's folder for its row and card (bin/tickets/work.py); on a ticket you claimed,
both say stop (exit 3), and so does `step pr` on a ticket no longer yours. `repo` moves that session to the watched
repo your user named, and refuses one not watched. claim-ticket and unclaim-ticket (bin/tickets/ticketclaim.py): you are on the ticket, with who ran
it. And the skill that session follows, skills/pr-implement: shipped neutral, it names each command it reports with,
as the ctl takes them, and stops on a claim. A sandbox HOME; nothing reaches launchctl, gh or Jira."""
import atexit
import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from datetime import datetime, timezone
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
BIN = os.path.join(REPO, "bin")
sys.path.insert(0, BIN)
HOME = tempfile.mkdtemp(prefix="pr-watch-ticketctl-")
atexit.register(shutil.rmtree, HOME, True)
os.environ["HOME"] = HOME                              # nothing here may read or write the real home folder
os.environ["PYTHONDONTWRITEBYTECODE"] = "1"
os.environ["PR_WATCH_CONFIG"] = os.path.join(HOME, "config.json")
from skills import skillfiles  # noqa: E402
from tickets import ticketclaim  # noqa: E402
import ticketctl  # noqa: E402
from tickets import api as tickets, starts, work  # noqa: E402
from tickets import plan as tickets_plan  # noqa: E402

CTL = os.path.join(BIN, "pr-watch-ctl.sh")
SKILL = os.path.join(REPO, "skills", "pr-implement", "SKILL.md")
T0 = datetime(2026, 10, 9, 14, 41, tzinfo=timezone.utc)


class Commands(unittest.TestCase):

    def setUp(self):
        self.state = tempfile.mkdtemp(dir=HOME)
        self.addCleanup(shutil.rmtree, self.state, True)
        config = os.path.join(self.state, "config.json")   # the config's folder is the state (core/home.py)
        patch = mock.patch.dict(os.environ, {"PR_WATCH_CONFIG": config})
        patch.start()
        self.addCleanup(patch.stop)
        with open(config, "w") as out:
            json.dump({"me": "octo", "repos": [{"repo": "acme/api"}]}, out)

    def ctl(self, *words):
        return subprocess.run([CTL, *words], capture_output=True, text=True,
                              env=dict(os.environ, PR_WATCH_LAUNCHCTL="/usr/bin/false",
                                       PR_WATCH_NOW="2026-10-09T14:41:00Z"))

    def test_step_and_ask_through_pr_watch_ctl_keep_what_the_session_said(self):
        done = self.ctl("step", "ABC-7", "plan")
        self.assertEqual((done.returncode, done.stdout), (0, "ABC-7: step plan\n"), done.stderr)
        done = self.ctl("ask", "ABC-7", "Which repo: api or web?")
        self.assertEqual(done.returncode, 0, done.stderr)
        self.assertIn("wait for the answer", done.stdout)
        kept = tickets.work(self.state, "ABC-7")
        self.assertEqual((kept["step"], kept["question"], kept["askedAt"]),
                         ("plan", "Which repo: api or web?", "2026-10-09T14:41:00Z"))

    def test_ask_with_several_questions_keeps_one_round_each_with_its_recommended_answer(self):
        self.ctl("step", "ABC-7", "plan")
        done = self.ctl("ask", "ABC-7", "Which repo?", "--recommended", "Use api.", "--why", "Named.", "Voided only?")
        self.assertEqual(done.returncode, 0, done.stderr)
        kept = tickets.work(self.state, "ABC-7")
        self.assertEqual(kept["question"], "1. Which repo? 2. Voided only?")
        self.assertEqual(kept["questions"][0], {"question": "Which repo?", "recommended": "Use api.", "why": "Named."})
        self.assertEqual(self.ctl("ask", "ABC-7", "Which?", "--why").returncode, 2, "a flag with no word")

    def test_unask_through_pr_watch_ctl_takes_the_question_back_and_says_when_none_is_open(self):
        self.ctl("step", "ABC-7", "plan")
        self.ctl("ask", "ABC-7", "Post the comment on ABC-9?")
        done = self.ctl("unask", "ABC-7", "your user had it posted")
        self.assertEqual((done.returncode, done.stdout), (0, "ABC-7: question taken back\n"), done.stderr)
        self.assertNotIn("question", tickets.work(self.state, "ABC-7"))
        with open(os.path.join(self.state, "actions.log")) as log:
            self.assertIn("ABC-7 took back its question: your user had it posted", log.read())
        done = self.ctl("unask", "ABC-7", "again")
        self.assertEqual((done.returncode, done.stdout), (2, "ABC-7 has no open question to take back\n"))

    def test_a_wrong_word_exits_2_with_why_and_keeps_nothing(self):
        for words, why in ((("step", "abc-7", "plan"), "no Jira key"), (("step", "ABC-7", "review"), "no step"),
                           (("ask", "ABC-7", ""), "one line"), (("step", "ABC-7"), "usage"),
                           (("ask", "ABC-7"), "usage"), (("repo", "ABC-7"), "usage"),
                           (("repo", "abc-7", "web"), "no Jira key")):
            code, said = ticketctl.run(self.state, list(words), T0)
            self.assertEqual(code, 2, words)
            self.assertIn("pr-watch-ctl.sh repo <KEY> <repo>" if why == "usage" else why, said, words)
        self.assertFalse(os.path.exists(os.path.join(self.state, "tickets")), "nothing kept")

    def test_step_pr_on_a_ticket_no_longer_yours_says_stop_and_keeps_no_step(self):
        work.step(self.state, "ABC-7", "test", T0)      # the file, as a session of before step 2 left it
        work.step(self.state, "ABC-8", "test", T0)
        with open(os.path.join(self.state, "tickets", "read.json"), "w") as out:   # no Jira login: the kept read
            json.dump({"at": "2026-10-09T14:00:00Z", "rows": [{"key": "ABC-8", "sprint": None}]}, out)
        code, said = ticketctl.run(self.state, ["step", "ABC-7", "pr"], T0)
        self.assertEqual(code, ticketctl.CLAIMED)
        self.assertIn("Stop: ABC-7 is no longer your user's to push: no longer among your open tickets.", said)
        kept = tickets.work(self.state, "ABC-7")
        self.assertEqual((kept["step"], kept["stopped"]), ("test", "no longer among your open tickets"))
        self.assertEqual(ticketctl.run(self.state, ["step", "ABC-8", "pr"], T0), (0, "ABC-8: step pr"), "still yours")

    def test_step_pr_on_a_subtask_its_owner_keeps_goes_on_and_clears_the_old_stop(self):
        """A story's session built as itself opens the PR of a subtask its infra owner keeps (its start's "theirs"):
        not reassigned. A stop the old check kept goes with that step."""
        starts.claim(self.state, "ABC-1", {"key": "ABC-1", "state": "started", "subtasks": ["ABC-7"],
                                           "theirs": ["ABC-7"]})
        with open(os.path.join(self.state, "tickets", "read.json"), "w") as out:   # no Jira login: the kept read
            json.dump({"at": "2026-10-09T14:00:00Z", "rows": [{"key": "ABC-1"}], "family": [
                {"key": "ABC-7", "subtask": True, "parent": {"key": "ABC-1"}}]}, out)
        work.step(self.state, "ABC-7", "test", T0)
        work.stop(self.state, "ABC-7", "reassigned to Ops Owner", T0)
        self.assertEqual(ticketctl.run(self.state, ["step", "ABC-7", "pr"], T0), (0, "ABC-7: step pr"))
        self.assertNotIn("stopped", tickets.work(self.state, "ABC-7"))

    def test_repo_moves_its_session_to_a_watched_repo_and_refuses_one_not_watched(self):
        with open(os.environ["PR_WATCH_CONFIG"], "w") as out:
            json.dump({"me": "octo", "repos": [{"repo": "acme/api"}, {"repo": "acme/web"}]}, out)
        tickets.step(self.state, "ABC-7", "plan", T0)
        with open(starts.path(self.state), "w") as out:
            json.dump({"ABC-7": {"key": "ABC-7", "repo": "api", "state": "started", "tmux": "pr-watch+dev-api-ABC-7",
                                 "where": "/w", "session": "s1"}}, out)
        done = self.ctl("repo", "ABC-7", "trading")
        self.assertEqual((done.returncode, done.stdout), (2, "trading is not watched by PR Watch: api, web\n"),
                         "pr-watch-ctl.sh hands repo to the ticket commands")
        launched = []
        acts = mock.Mock(launch=lambda config, story: launched.append(story))
        self.assertEqual(ticketctl.run(self.state, ["repo", "ABC-7", "trading"], T0, acts),
                         (2, "trading is not watched by PR Watch: api, web"))
        self.assertEqual(ticketctl.run(self.state, ["repo", "ABC-7", "web"], T0, acts),
                         (0, "ABC-7: PR Watch moves its session to web. This session ends now and a new one starts "
                             "there: run nothing more."))
        self.assertEqual((launched, starts.kept(self.state)["ABC-7"]["repo"]), (["ABC-7"], "web"))

    def test_question_command_keeps_and_refuses_bad_file(self):
        parts = {"title": "Refund the price, or keep the fee?", "why": "Two rules say opposite things.",
                 "case": "Booking 4471, price 10.00, cancelled an hour after check-in.",
                 "rules": [{"name": "ADR-012 Cancels", "link": "https://example.org/adr-012", "says": "A cancel refunds."}],
                 "today": "It refunds and keeps the fee.", "choices": ["Refund all.", "Keep the fee."],
                 "pick": "a", "pickWhy": "a cancel undoes the booking.", "checked": "The story's notes."}
        good, bad = os.path.join(self.state, "q.json"), os.path.join(self.state, "bad.json")
        with open(good, "w") as out:
            json.dump(parts, out)
        with open(bad, "w") as out:
            json.dump(dict(parts, choices=["Only one."]), out)
        tickets.step(self.state, "ABC-7", "plan", T0)  # a blocking question waits as an ask does: after a step
        done = self.ctl("question", "ABC-7", "--for", "architect", "--blocks", "AC 3", "--file", good)
        self.assertEqual((done.returncode, done.stdout), (0, "ABC-7: asked the architect (q1); go on with what it does "
                                                            "not block\n"), done.stderr)
        self.assertEqual([one["id"] for one in tickets.blocking_questions(self.state, "ABC-7")], ["q1"])
        code, said = ticketctl.run(self.state, ["question", "ABC-7", "--for", "architect", "--blocks", "none",
                                                "--file", bad], T0)
        self.assertEqual((code, said), (2, "choices: at least two, each on its own"))
        code, said = ticketctl.run(self.state, ["question", "ABC-7", "--for", "architect", "--blocks", "none",
                                                "--file", good, "--pr", "api#199"], T0)
        self.assertEqual(code, 0, "a PR's fix session asks")
        self.assertEqual({(one["key"], one["kind"]) for one in tickets.questions_listed(self.state, T0)},
                         {("ABC-7", "blocks"), ("ABC-7", "built")})
        code, said = ticketctl.run(self.state, ["question", "ABC-7", "--for", "architect", "--file", good], T0)
        self.assertEqual(code, 2, "--blocks is needed: none for a question that blocks nothing")
        self.assertIn("question <KEY> --for", said)

    def test_decided_command(self):
        asked = tickets.question(self.state, "ABC-7", "architect", "", {
            "title": "Which timeout?", "why": "The ticket and the rule differ.", "case": "A call that takes 20 s.",
            "rules": [{"name": "ADR-008", "link": "https://example.org/adr-008", "says": "Ten seconds."}],
            "today": "Thirty seconds.", "choices": ["Ten.", "Thirty."], "pick": "a", "pickWhy": "the rule is newer.",
            "checked": "The notes."}, T0)
        self.assertEqual(ticketctl.run(self.state, ["decided", "ABC-7", asked, "ten seconds"], T0)[0], 2, "no answer yet")
        code, said = ticketctl.run(self.state, ["decided", "ABC-7", asked], T0)
        self.assertEqual(code, 2, "what it read is missing")
        self.assertIn("decided <KEY> <id>", said)
        where = os.path.join(self.state, "tickets", "ABC-7", "questions.json")
        with open(where) as source:
            kept = json.load(source)
        kept["questions"][0]["answer"] = {"text": "Ten.", "link": "https://example.org/t", "at": "2026-10-09T14:00:00Z"}
        with open(where, "w") as out:
            json.dump(kept, out)
        self.assertEqual(ticketctl.run(self.state, ["decided", "ABC-7", asked, "ten seconds"], T0),
                         (0, "ABC-7: kept what you read of q1"))
        with open(where) as source:     # a read question leaves the list but stays kept, whole
            self.assertEqual(json.load(source)["questions"][0]["read"]["said"], "ten seconds")
        self.assertEqual(tickets.questions_listed(self.state, T0), [])

    def test_its_usage_names_both(self):
        done = self.ctl("nothing-such")
        self.assertEqual(done.returncode, 2)
        self.assertIn("step <KEY> read|plan|planned|build|test|pr | ask <KEY>", done.stdout)
        self.assertIn('unask <KEY> "<why>"', done.stdout)
        self.assertIn("repo <KEY> <repo>", done.stdout)
        self.assertIn("claim-ticket <KEY> | unclaim-ticket <KEY>", done.stdout)

    def test_claim_ticket_through_pr_watch_ctl_then_its_session_is_told_to_stop(self):
        self.ctl("step", "ABC-7", "plan")
        done = self.ctl("claim-ticket", "ABC-7")
        self.assertEqual(done.returncode, 0, done.stderr)
        self.assertIn("ABC-7: claimed.", done.stdout)
        with open(os.path.join(self.state, "tickets", "claims.json")) as kept:
            self.assertEqual(json.load(kept)["ABC-7"]["at"], "2026-10-09T14:41:00Z", "kept")
        again = self.ctl("claim-ticket", "ABC-7")
        self.assertEqual(again.returncode, 0)
        self.assertIn("claimed already", again.stdout)
        for words in (("step", "ABC-7", "build"), ("ask", "ABC-7", "Which repo?")):
            stopped = self.ctl(*words)
            self.assertEqual(stopped.returncode, ticketctl.CLAIMED, words)
            self.assertTrue(stopped.stdout.startswith("Stop: your user claimed ABC-7"), stopped.stdout)
        self.assertEqual(tickets.work(self.state, "ABC-7")["step"], "plan", "nothing more kept")
        done = self.ctl("unclaim-ticket", "ABC-7")
        self.assertEqual((done.returncode, done.stdout), (0, "ABC-7: let go. PR Watch may start on it again.\n"))
        self.assertEqual(self.ctl("unclaim-ticket", "ABC-7").stdout, "ABC-7: nobody claimed it.\n")
        self.assertEqual(self.ctl("step", "ABC-7", "planned").returncode, 0, "let go: it goes on")

    def test_claim_ticket_refuses_what_is_no_key_and_says_its_usage(self):
        for words in (("claim-ticket", "abc-7"), ("unclaim-ticket", "../ABC-7")):
            self.assertEqual(ticketclaim.run(self.state, list(words), T0, "a terminal")[0], 2, words)
        code, said = ticketclaim.run(self.state, ["claim-ticket"], T0, "a terminal")
        self.assertEqual(code, 2)
        self.assertIn("pr-watch-ctl.sh claim-ticket <KEY>", said)
        self.assertFalse(os.path.exists(os.path.join(self.state, "tickets")), "nothing kept")

    def test_who_claims_the_session_that_runs_it_else_the_tool_else_a_terminal(self):
        self.assertEqual(ticketclaim.claimer({"PR_WATCH_BY": "ticket-board"}, {"name": "API-205-export"}), "API-205-export")
        self.assertEqual(ticketclaim.claimer({"PR_WATCH_BY": "ticket-board"}), "ticket-board")
        self.assertEqual(ticketclaim.claimer({"PR_WATCH_BY": "pr-watch-ctl"}), "a terminal",
                         "the ctl's own default names nobody")
        self.assertEqual(ticketclaim.claimer({}), "a terminal")


class Skill(unittest.TestCase):

    def setUp(self):
        with open(SKILL) as source:
            self.text = source.read()
        self.flat = " ".join(self.text.split())       # its prose, whatever the line breaks

    def test_it_ships_with_its_frontmatter_and_its_line_in_the_setup(self):
        self.assertTrue(self.text.startswith("---\nname: pr-implement\n"), "its frontmatter on line 1, as its folder")
        self.assertIn("pr-implement", skillfiles.names(REPO))
        self.assertIn("pr-implement", skillfiles.WHY)

    def test_it_names_each_step_and_the_ask_as_the_ctl_takes_them(self):
        for step in tickets.STEPS:
            self.assertIn(f"$CTL step $KEY {step}`", self.text, step)
        self.assertIn('$CTL ask $KEY', self.text)
        self.assertIn('`$CTL unask $KEY "<why>"`', self.text, "a question answered elsewhere is taken back")
        with open(os.path.join(REPO, "skills", "pr-fix", "SKILL.md")) as fix:
            self.assertIn('`$CTL unask <KEY> "<why>"`', fix.read(), "so too from a fix of its draft PR")
        self.assertIn("`$CTL repo $KEY <repo>`, then stop", self.text, "the repo your user names")
        self.assertIn("says yes to the repo you asked about, or names a repo PR Watch watches, run `$CTL repo $KEY <repo>`", self.flat,
                      "a yes or a watched repo's name moves")
        self.assertIn("Never move on a question or a doubt", self.flat)
        self.assertIn('answer it, then ask the same "Move to <repo>?" again with `$CTL ask`', self.flat, "a question is answered, asked again")
        for part in ('"$PRW/bin/refs.py" sync', '"$PRW/bin/prwatch.py" repos', "$WORK/plan.md", "$WORK/notes.md",
                     "gh pr create", "git push -u origin HEAD:<your branch>", "the jira-ticket skill",
                     "the writing-std skill", "the pr-fix skill", "$CTL report", "jira-fetch.sh", "jira-render.py"):
            self.assertIn(part, self.text)
        self.assertNotIn("jira-sync", self.text, "its sync writes a WORK.md in your own ticket folders")

    def test_it_bases_its_branch_on_an_open_pr_it_needs_else_main_and_never_asks(self):
        """The maintainer, 2026-10-15: "why wait?": a story's next subtask stacks on the PR before it when it needs it."""
        self.assertIn("Your base is origin/main, or the\n   branch of an open PR your change needs", self.text)
        self.assertIn("when it says\n   Jira links them, that branch is your base", self.text)
        self.assertIn("never ask your user", self.text)
        self.assertIn("gh pr create --base <your base>", self.text)
        self.assertIn("Never `--draft`", self.text, "it opens its PR ready for review")
        self.assertEqual(self.text.count("--draft"), 1, "only to say never")
        self.assertNotIn("--base main", self.text)
        self.assertIn("\nBase: main,", self.text, "plan.md says its base and why")

    def test_its_plan_says_its_base_and_it_asks_only_what_nothing_answers(self):
        """The maintainer, 2026-10-13: "does it depend on 197? if yes then branch, I shouldn't be telling it that"."""
        self.assertIn("`Base:`\n   line says your base and why", self.text, "the plan, before the build")
        self.assertIn("the ticket, the code and the reference repos can answer", self.flat)
        self.assertIn("Your base is never a\n   question", self.text)

    def test_a_decision_handed_down_is_checked_against_the_code(self):
        """API-4900, 2026-10-13: notes.md said stack on #197, "do not ask again"; main had the test, so #199 moved."""
        self.assertIn("**A decision handed to you is checked first.**", self.text)
        self.assertIn('"Do not ask" never skips the check', self.text)
        self.assertIn("say so in `$WORK/notes.md` and the PR's description", self.text, "a wrong reason, said")
        self.assertIn("this skill's\n   rule wins, applied to the facts you checked", self.text)

    def test_a_draft_moves_its_base_first_then_pushes(self):
        """API-4900, #199: pushed, then moved to main, and the repo's CI never ran on the new base."""
        self.assertIn("`gh pr edit <number> --base <new base>` first, then push", self.text)
        self.assertIn("a base\n   change alone starts nothing", self.text)

    def test_it_stops_on_a_claim(self):
        self.assertIn('"Stop:" (exit 3)', self.text)
        self.assertTrue(ticketctl.STOP.startswith("Stop:"), "the words the skill names")
        self.assertEqual(ticketctl.CLAIMED, 3)

    def test_it_never_merges_and_writes_to_jira_only_on_its_tickets(self):
        """The maintainer, 2026-10-16: "yes change guard": a comment or a move on its tickets; since the Jira moves
        settings, PR Watch makes every move itself and the session moves a ticket to no status."""
        self.assertNotIn("gh pr merge", self.text)
        self.assertIn("In Jira, write only a comment or a move, and\n   only on your tickets", self.text)
        self.assertIn("Never move a ticket to any status", self.text, "PR Watch makes every move, never the session")

    def test_your_answer_is_steering_a_comment_it_asks_for_included(self):
        self.assertIn("**Your user's answer is steering.**", self.text)
        self.assertIn("unless your user's answer asks for it", self.text, "rule 2 points at it")
        self.assertIn("`## Posted` in `plan.md`", self.text, "what it posted, noted")
        self.assertIn("~/.claude/skills/jira-ticket/jira-comment.py <jira_site> <target>", self.text,
                      "a Jira comment it asks for is posted on its tickets")

    def test_a_jira_comment_about_a_subtask_goes_on_its_story_the_subtask_named_first(self):
        """The maintainer, 2026-10-15: "comments should be posted in main ticket, not subtasks, nobody reads subtasks
        except devs"."""
        rule = self.flat.split("**Your user's answer is steering.**", 1)[1].split("7. **", 1)[0]
        self.assertIn("A Jira comment goes on `<target>`: the story's key for a subtask, else `$KEY`", rule)
        self.assertIn("Write it to `$WORK/jira-comment-<target>.md`", rule)
        self.assertIn("jira-comment.py <jira_site> <target> $WORK/jira-comment-<target>.md", rule)
        self.assertIn('its first words name the subtask ("<subtask key>: …")', rule)
        self.assertIn("`## Posted` names `<target>`", rule)
        self.assertNotIn("jira-comment-<key>.md", self.text, "never the subtask's own key for a comment")
        row = next(line for line in self.text.splitlines() if line.startswith("| A comment or a move your user"))
        self.assertIn("a Jira comment on the story, for a subtask", row)

    def test_a_ticket_with_no_story_keeps_its_own_key_for_a_comment_and_a_move(self):
        rule = self.flat.split("**Your user's answer is steering.**", 1)[1].split("7. **", 1)[0]
        self.assertIn("else `$KEY`", rule, "a lone ticket's comment stays on it")
        self.assertIn("`jira-transition.py <jira_site> <key>` beside it lists the transitions", rule,
                      "a move stays on the ticket it moves")

    def build(self):
        """The skill's Build section, up to the plan's shape, its prose on one line."""
        return " ".join(self.text.split("## The build, on PR Watch's word", 1)[1].split("\n## plan.md", 1)[0].split())

    def test_its_build_writes_each_test_first_sees_it_fail_then_changes_then_sees_it_pass(self):
        """The maintainer, 2026-10-13: "should we use TDD", then "yes, queue both"."""
        build = self.build()
        steps = ("**Test first.**", "run it alone on your base", "**Change.**", "**Pass.**", "**Test.**")
        where = [build.find(step) for step in steps]
        self.assertNotIn(-1, where, dict(zip(steps, where)))
        self.assertEqual(where, sorted(where), "test, its failing run, change, passing run, the repo's tests")
        self.assertIn("fails for the criterion's reason", build)
        self.assertNotIn("break the change", self.text.lower(), "a test written first fails without breaking anything")

    def test_test_written_means_run_alone_and_seen_failing(self):
        self.assertIn("`test written` means written, run alone on your base and seen failing", self.flat)
        self.assertEqual(tickets_plan.STATUSES, ("planned", "test written", "done"), "no new status")

    def test_a_test_that_cannot_fail_first_says_why_in_the_plan_and_the_pr(self):
        self.assertIn("  Cannot fail first: <why>", self.text)
        self.assertIn("say it in the PR's description", self.build())

    def test_its_plan_template_reads_as_the_card_reads_it(self):
        template = self.text.split("```markdown\n", 1)[1].split("```", 1)[0]
        read = tickets_plan.read(template)
        self.assertEqual([(one["status"], one["test"]) for one in read["criteria"]],
                         [("planned", "OrderCancelTest.cancelsAPendingOrder"),
                          ("test written", "OrderControllerIT.refusesAShippedOrder"),
                          ("done", "OrderLockTest.cancelsOnceUnderTwoClicks")],
                         "each criterion names its test, the Cannot fail first line under it")

    def test_it_says_which_lines_the_card_reads_and_keeps_the_status_items_for_criteria(self):
        """API-4900's session, 2026-10-13: a stray "- [done]" line cost it a round trip."""
        for line in ('"Repo:"', '"Why this repo:"', '"Also needs:"', '"Tests not run here:"', '"Not run by CI:"'):
            self.assertIn(line, self.flat)
        self.assertIn('"  Test:"', self.text)
        self.assertIn("any other line or section is free", self.flat)
        self.assertIn('no line outside the criteria starts with "- [planned]", "- [test written]" or "- [done]"',
                      self.flat)

    def test_a_long_run_is_one_plain_background_command_and_repeated_runs_one_batch(self):
        """API-4900's session, 2026-10-13: each wait and each redirect cost it a round trip."""
        build = self.build()
        self.assertIn("one plain command in the background, no `>` or `2>&1`", build)
        for word in ("`BUILD`", "`Tests run:`", "`ERROR`", "`FAIL`"):
            self.assertIn(word, build)
        self.assertIn("a run meant to fail shows as a failed task", build)
        self.assertIn("one command that prints one line per run", build, "12 runs of a race, waited for once")
        self.assertIn("you have not been heard from", build)

    def test_neutral(self):
        for personal in ("/Users/", "~/Workspace", "tickets_dir"):
            self.assertNotIn(personal, self.text, "paths come from the config and the first prompt")


if __name__ == "__main__":
    unittest.main()
