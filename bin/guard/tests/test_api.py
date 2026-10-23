"""The guard's contract (api.py): what it gives, each name typed, pyright finds no fault in its modules (on this Mac
only); the --settings a launch gets; and the hook itself as Claude Code runs it (bin/sessionguard.py): exit 2 and
why on stderr refuses, exit 0 lets the call run, a call it cannot read is refused. Seconds."""
import json
import os
import re
import shlex
import subprocess
import sys
import tempfile
import unittest
from unittest import mock

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, os.path.join(REPO, "tests"))
from guard import api, memory  # noqa: E402
import typecheck  # noqa: E402

GIVES = ["allowed", "check", "git_reads", "git_reads_refused", "grown", "limits", "searches", "searches_refused", "settings"]
WORK = "/state/checkouts/.dev/api-199"


class Contract(unittest.TestCase):

    def test_it_gives_few_functions_each_typed(self):
        self.assertEqual(sorted(name for name, value in vars(api).items()
                                if callable(value) and not name.startswith("_") and not isinstance(value, type(api))
                                and getattr(value, "__module__", "") == api.__name__),
                         GIVES, "a new name is part of the contract: README.md says it")
        self.assertEqual(typecheck.untyped(api), [], "each argument and each answer has a type")
        self.assertEqual(api.HOOK, os.path.join(REPO, "bin", "sessionguard.py"))
        self.assertTrue(os.access(api.HOOK, os.X_OK), "Claude Code runs it as a command")

    @unittest.skipUnless(typecheck.pyright(), "pyright is not on this Mac: it is never shipped")
    def test_pyright_finds_no_fault_in_its_modules(self):
        code, said = typecheck.check("guard")
        self.assertEqual(code, 0, said)


class HookFiles(unittest.TestCase):

    def test_every_path_a_hook_command_names_is_executable_and_starts_with_a_shebang(self):
        for path in (api.HOOK, api.NOW_HOOK):
            with self.subTest(path=path):
                self.assertTrue(os.access(path, os.X_OK), path + " is not executable")
                with open(path) as handle:
                    self.assertTrue(handle.readline().startswith("#!"), path + " has no #! first line")


class Settings(unittest.TestCase):

    def test_the_limits_add_the_temp_folders_and_read_the_jira_sites_host(self):
        limits = api.limits([WORK], branches=["feature/ABC-1"], keys=["ABC-2"], jira_site="https://acme.atlassian.net/")
        self.assertEqual(limits["folders"], [WORK, memory.folder(WORK), tempfile.gettempdir(), "/tmp"])
        self.assertEqual((limits["branches"], limits["keys"], limits["jira"]),
                         (["feature/ABC-1"], ["ABC-2"], "acme.atlassian.net"))
        self.assertEqual(api.limits(["/tmp"])["folders"], ["/tmp", memory.folder("/tmp"), tempfile.gettempdir()],
                         "each folder once")
        self.assertEqual(api.limits([WORK], jira_site="")["jira"], "", "no site: curl to Jira is still read by its "
                                                                         "atlassian.net and /rest/api/")

    def test_the_limits_grow_by_the_worktrees_pr_watch_gives_the_session_after_its_launch(self):
        """Bug (2026-10-09): a story's dev session, told about the story's other PRs, had a checkout of its first one
        only. PR Watch makes it one per PR and gives it that folder and branch in its `more` file."""
        with tempfile.TemporaryDirectory() as folder:
            more = os.path.join(folder, "s1.json")
            limits = api.limits([WORK], branches=["feature/ABC-1"], more=more)
            self.assertEqual(api.grown(limits), limits, "no file yet: as launched")
            other = "/state/checkouts/.dev/api-200"
            with open(more, "w") as out:
                json.dump({"api#200": {"folder": other, "branch": "feature/ABC-2"}, "api#199": {"folder": WORK}}, out)
            grown = api.grown(limits)
            self.assertEqual(grown["folders"], [WORK, memory.folder(WORK), tempfile.gettempdir(), "/tmp", other],
                             "each folder once")
            self.assertEqual(grown["branches"], ["feature/ABC-1", "feature/ABC-2"])
            write = {"tool_name": "Write", "tool_input": {"file_path": f"{other}/a.txt"}, "cwd": other}
            self.assertTrue(api.check(write, limits), "as launched: the new worktree is not its")
            self.assertEqual(api.check(write, grown), "", "given: it writes there")
            lease = f"--force-with-lease=feature/ABC-2:{'1' * 40}"
            push = {"tool_name": "Bash", "cwd": other,
                    "tool_input": {"command": f"git push {lease} origin HEAD:feature/ABC-2"}}
            self.assertEqual(api.check(push, grown), "", "and pushes to its branch")
            with open(more, "w") as out:
                out.write("not json")
            self.assertEqual(api.grown(limits), limits, "a file it cannot read gives nothing")
        self.assertNotIn("more", api.limits([WORK]), "a session with nothing to grow names no file")

    def test_a_base_given_after_launch_is_read_from_the_more_file(self):
        """PR Watch writes the new base of a branch it rebased (BASES) beside the worktrees: its entry is no folder."""
        with tempfile.TemporaryDirectory() as folder:
            more = os.path.join(folder, "s1.json")
            limits = api.limits([WORK], branches=["feature/ABC-1"], more=more)
            with open(more, "w") as out:
                json.dump({api.BASES: {"feature/ABC-1": "a" * 40}, "api#199": {"folder": "/x", "branch": "b"}}, out)
            grown = api.grown(limits)
            self.assertEqual(grown["bases"], {"feature/ABC-1": "a" * 40})
            self.assertEqual(grown["branches"], ["feature/ABC-1", "b"], "its entry gives no branch")
            self.assertEqual(grown["folders"], [*limits["folders"], "/x"])
            self.assertNotIn("bases", limits)

    def test_a_session_started_before_an_update_runs_the_words_pr_watch_gives_it_now(self):
        """Bug (2026-10-16, v1.174.12): a fix session started before v1.174.10 was refused `change-done`, its words
        fixed in its --settings at its launch. PR Watch writes the words it holds now into its `more` file (NOW)."""
        with tempfile.TemporaryDirectory() as folder:
            more = os.path.join(folder, "s1.json")
            limits = api.limits([WORK], ctl_words=("ack", "report"), more=more)
            ctl = "/Applications/PR Watch.app/Contents/Resources/pr-watch/bin/pr-watch-ctl.sh"
            done = {"tool_name": "Bash", "cwd": WORK, "tool_input": {"command": f"'{ctl}' change-done api 12"}}
            self.assertIn("only with ack, report", api.check(done, api.grown(limits)), "no file: as launched")
            with open(more, "w") as out:
                json.dump({api.NOW: {"ctl_words": ["ack", "change-done", "report"]}}, out)
            grown = api.grown(limits)
            self.assertEqual(grown["ctl_words"], ["ack", "report", "change-done"])
            self.assertEqual(api.check(done, grown), "", "the word PR Watch gives it now")
            merge = {"tool_name": "Bash", "cwd": WORK, "tool_input": {"command": f"'{ctl}' auto-merge-on api 12"}}
            self.assertIn("not with auto-merge-on", api.check(merge, grown), "a word not given stays refused")
            self.assertEqual(grown["folders"], limits["folders"], "its entry gives no folder")
            every = api.limits([WORK], more=more)
            self.assertNotIn("ctl_words", api.grown(every), "a session that runs every word is never narrowed")

    def test_a_ticket_s_session_started_before_an_update_comments_on_the_family_pr_watch_gives_it_now(self):
        """Bug (2026-10-16, v1.174.6): a story's session started under v1.174.5 was refused a comment on its own
        subtask, its launch holding no Jira keys. PR Watch writes the family's keys into its `more` file (NOW)."""
        with tempfile.TemporaryDirectory() as folder:
            more = os.path.join(folder, "t1.json")
            limits = api.limits([WORK], jira_site="acme.atlassian.net", more=more)
            skill = "~/.claude/skills/jira-ticket"

            def comment(key):
                return {"tool_name": "Bash", "cwd": WORK,
                        "tool_input": {"command": f"{skill}/jira-comment.py acme.atlassian.net {key} c.md"}}
            self.assertIn("never writes to Jira", api.check(comment("ABC-11"), api.grown(limits)),
                          "no file: as launched")
            with open(more, "w") as out:
                json.dump({api.NOW: {"jira_keys": ["ABC-1", "ABC-11"]}}, out)
            grown = api.grown(limits)
            self.assertEqual(api.check(comment("ABC-11"), grown), "", "its subtask")
            self.assertIn("not on ABC-99", api.check(comment("ABC-99"), grown), "another key stays refused")
            launched = api.limits([WORK], jira_site="acme.atlassian.net", more=more, jira_keys=["ABC-1", "ABC-12"])
            self.assertEqual(api.grown(launched)["jira_keys"], ["ABC-1", "ABC-12", "ABC-11"], "added to its launch's")

    def test_the_session_writes_in_the_memory_folder_claude_code_gives_the_folder_it_started_in(self):
        """Bug (2026-10-16): a ticket's session was refused writes to ~/.claude/projects/<its project>/memory, where
        Claude Code's own prompt tells it to keep its memory, so it kept its lessons in notes.md."""
        home = "/Users/someone"                            # not in a temp folder, which the session writes in anyway
        with mock.patch.dict(os.environ, {"HOME": home}) as env:
            env.pop("CLAUDE_CONFIG_DIR", None)
            start = os.path.join(home, "state", "checkouts", ".dev", "api-ABC.12")
            limits = api.limits([start, "/state/tickets/ABC-12"])
            projects = os.path.join(home, ".claude", "projects")
            own = os.path.join(projects, start.replace("/", "-").replace(".", "-").replace("_", "-"), "memory")
            self.assertEqual(memory.folder(start), own, "Claude Code's name: each sign but a letter or digit a -")

            def write(path):
                return api.check({"tool_name": "Write", "tool_input": {"file_path": path}, "cwd": start}, limits)
            self.assertEqual(write(os.path.join(own, "MEMORY.md")), "", "its own memory folder")
            self.assertEqual(api.check({"tool_name": "Bash", "tool_input": {"command": f"echo a > {own}/a.md"},
                                        "cwd": start}, limits, env={"HOME": home}), "", "by a command too")
            other = os.path.join(projects, "-state-tickets-ABC-12", "memory", "a.md")
            self.assertTrue(write(other), "not the memory folder of its other folder")
            self.assertTrue(write(os.path.join(projects, "-other-repo", "memory", "a.md")), "nor another project's")
            self.assertTrue(write(os.path.join(home, ".claude", "settings.json")), "nor Claude Code's settings")
            self.assertTrue(write(os.path.join(projects, os.path.basename(os.path.dirname(own)), "s1.jsonl")),
                            "nor its project's log, beside the memory folder")
            env["CLAUDE_CONFIG_DIR"] = os.path.join(home, "config")
            self.assertEqual(memory.folder(start), os.path.join(home, "config", "projects",
                                                                os.path.basename(os.path.dirname(own)), "memory"),
                             "Claude Code's config folder, where one is set")
        self.assertEqual(memory.folder("/" + "a" * 250), "", "a name Claude Code shortens with a hash: none")

    def test_the_settings_are_one_pre_tool_use_hook_on_every_tool_that_changes_something(self):
        limits = api.limits([WORK], branches=["feature/ABC-1"])
        hooks = json.loads(api.settings(limits))["hooks"]
        self.assertEqual(list(hooks), ["PreToolUse"])
        self.assertEqual(hooks["PreToolUse"][0]["matcher"], "Bash|Monitor|Edit|Write|MultiEdit|NotebookEdit|mcp__.*")
        command = shlex.split(hooks["PreToolUse"][0]["hooks"][0]["command"])
        self.assertEqual((command[0], json.loads(command[1])), (api.HOOK, limits), "its limits travel with it")

    def test_given_the_state_folder_the_settings_add_the_stop_hook_that_asks_for_the_now_line(self):
        hooks = json.loads(api.settings(api.limits([WORK]), "/state"))["hooks"]
        self.assertEqual(sorted(hooks), ["PreToolUse", "Stop"])
        command = shlex.split(hooks["Stop"][0]["hooks"][0]["command"])
        self.assertEqual((os.path.basename(command[0]), command[1:]), ("nowhook.py", ["/state"]))

    def test_the_settings_turn_claude_codes_attribution_off(self):
        settings = json.loads(api.settings(api.limits([WORK])))
        self.assertEqual(settings["attribution"], {"commit": "", "pr": "", "sessionUrl": False},
                         "no Claude trailer in a commit, no 'Generated with Claude Code' line in a PR")

    def test_the_settings_turn_claude_codes_suggested_prompts_off(self):
        self.assertIs(json.loads(api.settings(api.limits([WORK])))["promptSuggestionEnabled"], False)

    def test_the_matcher_takes_each_tool_that_runs_or_writes_something(self):
        for tool in ("Bash", "Monitor", "Edit", "Write", "MultiEdit", "NotebookEdit", "mcp__github__merge_pull_request",
                     "mcp__atlassian__createJiraIssue"):
            self.assertTrue(re.search(api.MATCHER, tool), tool)
        for tool in ("Read", "Grep", "Glob", "WebFetch"):
            self.assertIsNone(re.search(api.MATCHER, tool), tool)

    def test_a_tool_that_changes_nothing_is_never_refused(self):
        limits = api.limits([WORK])
        for tool in ("Read", "Grep", "Glob", "WebFetch", "TodoWrite", "Task"):
            self.assertEqual(api.check({"tool_name": tool, "tool_input": {"file_path": "/etc/hosts"}}, limits), "")


class Hook(unittest.TestCase):
    """bin/sessionguard.py as a process, as Claude Code runs it."""

    def run_hook(self, given, limits=None):
        limits = limits or api.limits([WORK], branches=["feature/ABC-1"])
        return subprocess.run([sys.executable, api.HOOK, json.dumps(limits)], input=given, capture_output=True,
                              text=True, timeout=60, env=dict(os.environ, PYTHONDONTWRITEBYTECODE="1"))

    def test_a_refused_call_exits_2_and_says_why_on_stderr(self):
        done = self.run_hook(json.dumps({"tool_name": "Bash", "tool_input": {"command": "gh pr merge 199"},
                                         "cwd": WORK}))
        self.assertEqual(done.returncode, 2)
        self.assertEqual(done.stderr.strip(), "PR Watch's guard: this session never merges a PR. Leave the merge to "
                                              "your user.")

    def test_an_allowed_call_exits_0_and_says_nothing(self):
        done = self.run_hook(json.dumps({"tool_name": "Bash", "tool_input": {"command": "gh pr view 199"},
                                         "cwd": WORK}))
        self.assertEqual((done.returncode, done.stderr), (0, ""))

    def test_a_call_it_cannot_read_is_refused(self):
        for given in ("not json", "[1, 2]"):
            with self.subTest(given=given):
                done = self.run_hook(given)
                self.assertEqual(done.returncode, 2)
                self.assertIn("PR Watch's guard: it could not read this call", done.stderr)

    def test_a_call_it_fails_on_is_refused_too(self):
        done = self.run_hook(json.dumps({"tool_name": "Write", "tool_input": {"file_path": "/elsewhere/a.txt"},
                                         "cwd": WORK}), limits={"folders": 5})   # limits it cannot use: a crash
        self.assertEqual(done.returncode, 2, "exit 1 would let the call run")
        self.assertIn("PR Watch's guard: it could not read this call (", done.stderr)

    def test_the_hook_reads_what_was_given_since_the_launch(self):
        with tempfile.TemporaryDirectory() as folder:
            more, other = os.path.join(folder, "s1.json"), "/state/checkouts/.dev/api-200"
            limits = api.limits([WORK], branches=["feature/ABC-1"], more=more)
            write = json.dumps({"tool_name": "Write", "tool_input": {"file_path": f"{other}/a.txt"}, "cwd": other})
            self.assertEqual(self.run_hook(write, limits).returncode, 2)
            with open(more, "w") as out:
                json.dump({"api#200": {"folder": other, "branch": "feature/ABC-2"}}, out)
            self.assertEqual(self.run_hook(write, limits).returncode, 0, "given after the launch: no new launch")

    def test_a_word_a_release_gave_after_the_launch_is_said_allowed_so_the_launch_s_list_does_not_refuse_it(self):
        """Bug (2026-10-19, v1.190.0): Fixing #108 and #109, started before it, were refused `pr-watch-ctl.sh now`: the
        permission list of a launch never grows, the guard's words did."""
        ctl = os.path.join(REPO, "bin", "pr-watch-ctl.sh")
        with tempfile.TemporaryDirectory() as folder:
            more = os.path.join(folder, "s1.json")
            limits = api.limits([WORK], ctl_words=("ack",), more=more)
            now = json.dumps({"tool_name": "Bash", "cwd": WORK, "tool_input": {"command": f"'{ctl}' now"}})
            done = self.run_hook(now, limits)
            self.assertEqual((done.returncode, done.stdout), (2, ""), "not given yet")
            with open(more, "w") as out:
                json.dump({api.NOW: {"ctl_words": ["ack", "now"]}}, out)
            done = self.run_hook(now, limits)
            self.assertEqual(done.returncode, 0, done.stderr)
            self.assertEqual(json.loads(done.stdout)["hookSpecificOutput"]["permissionDecision"], "allow")
            chained = json.dumps({"tool_name": "Bash", "cwd": WORK, "tool_input": {"command": f"'{ctl}' now; ls"}})
            self.assertEqual(self.run_hook(chained, limits).stdout, "", "a second command is left to the launch's list")
            plain = json.dumps({"tool_name": "Bash", "tool_input": {"command": "gh pr view 199"}, "cwd": WORK})
            self.assertEqual(self.run_hook(plain, limits).stdout, "", "allowed by the guard, not lent")

    def test_without_its_limits_it_says_how_it_runs(self):
        done = subprocess.run([sys.executable, api.HOOK], input="{}", capture_output=True, text=True, timeout=60)
        self.assertNotEqual(done.returncode, 0)
        self.assertIn("sessionguard.py '<limits JSON>'", done.stderr)


if __name__ == "__main__":
    unittest.main()
