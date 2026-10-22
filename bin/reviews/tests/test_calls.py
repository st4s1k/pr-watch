"""A review session's tool calls, judged (bin/reviews/calls.py): the hook (`background.py why`) refuses a Bash call
whose description gives no " — to <why>" (the lock's rows show it), but pr-watch's own scripts, rm, a post on GitHub
and the setup lookups; and it knows a call that changes something (the newer review wins: bin/newerreview.py). Plain
functions. Seconds."""
import json
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from reviews import api, calls  # noqa: E402


def bash(command, said=None, **more):
    return dict({"tool_name": "Bash", "tool_input": dict({"command": command},
                                                         **({"description": said} if said is not None else {}))},
                **more)


class Why(unittest.TestCase):

    def test_a_description_without_a_why_is_refused_with_what_to_add(self):
        self.assertEqual(api.why_refusal(bash("ls src", "List the sources")), api.WHY_REFUSED)
        self.assertEqual(api.why_refusal(bash("ls src")), api.WHY_REFUSED, "no description at all")
        self.assertEqual(api.why_refusal(bash("ls src", "List the sources — to")), api.WHY_REFUSED, "no why after it")
        for said in ("List the sources — to see what the PR adds", "List the sources -- to see what the PR adds",
                     "List the sources - to see what the PR adds"):
            with self.subTest(said=said):
                self.assertEqual(api.why_refusal(bash("ls src", said)), "")

    def test_pr_watchs_own_scripts_rm_a_post_and_the_setup_lookups_need_none(self):
        for command in ("'/x/bin/watch-prs.py' claim api 7 s1", "/x/bin/refs.py sync", "rm /s/status",
                        "gh api repos/acme/api/pulls/7/reviews -f event=COMMENT", "gh repo view acme/api",
                        "gh auth status", "~/.claude/skills/jira-ticket/fetch.sh ABC-1",
                        "'/Applications/PR Watch.app/Contents/Resources/pr-watch/bin/pr-watch-ctl.sh' report x"):
            with self.subTest(command=command):
                self.assertEqual(api.why_refusal(bash(command)), "")
        self.assertIn("pr-watch-ctl.sh", api.OWN_STEPS)

    def test_only_a_bash_call_of_the_session_itself_is_judged(self):
        self.assertEqual(api.why_refusal({"tool_name": "Read", "tool_input": {"file_path": "/a"}}), "")
        self.assertEqual(api.why_refusal(bash("ls", agent_id="a1")), "", "a helper agent's: its own description shows")
        self.assertEqual(api.why_refusal(None), "")
        self.assertEqual(api.why_refusal(bash("echo 'unclosed")), api.WHY_REFUSED, "a quote left open: judged all "
                                                                                   "the same")

    def test_the_hook_runs_background_py_why_on_bash_and_every_edit(self):
        [entry] = json.loads(api.hook_settings("/Applications/PR Watch.app/bin"))["hooks"]["PreToolUse"]
        self.assertEqual(entry["matcher"], "Bash|Edit|Write|MultiEdit|NotebookEdit")
        self.assertEqual(entry["hooks"], [{"type": "command",
                                           "command": "'/Applications/PR Watch.app/bin/background.py' why"}])

    def test_the_session_adds_no_claude_line_to_a_commit_or_a_pr(self):
        settings = json.loads(api.hook_settings("/Applications/PR Watch.app/bin"))
        self.assertEqual(settings["attribution"], {"commit": "", "pr": "", "sessionUrl": False})

    def test_the_session_shows_no_suggested_prompt(self):
        settings = json.loads(api.hook_settings("/Applications/PR Watch.app/bin"))
        self.assertIs(settings["promptSuggestionEnabled"], False)


class Changes(unittest.TestCase):

    def test_what_changes_something_and_what_only_reads(self):
        changes = [{"tool_name": "Edit", "tool_input": {"file_path": "/a"}}, bash("rm x"),
                   bash("'/x/bin/watch-prs.py' mark api 7"), bash("gh api repos/a/b/issues/1/comments -f body=x"),
                   bash("gh api graphql -f query='mutation { x }'"), bash("gh api repos/a/b --method=PATCH"),
                   bash("gh pr review 7 --approve"), bash("git -C /x commit -m y"), bash("git push"),
                   bash("'/x/bin/review-plan.py' answer /x/status 1 yes Yes.")]
        reads = [{"tool_name": "Read", "tool_input": {"file_path": "/a"}}, bash("gh api repos/a/b/pulls/1"),
                 bash("gh api graphql -f query='{ viewer { login } }'"), bash("gh api -X GET repos/a/b -f q=1"),
                 bash("gh pr view 7"), bash("gh auth status"), bash("git -C /x --no-pager log -3"), bash("git fetch"),
                 bash("ls"), bash(""), None]
        self.assertEqual([api.call_changes(call) for call in changes], [True] * len(changes))
        self.assertEqual([api.call_changes(call) for call in reads], [False] * len(reads))
        self.assertEqual([calls.gh_writes(call["tool_input"]["command"]) for call in changes[3:5]], [True, True])


if __name__ == "__main__":
    unittest.main()
