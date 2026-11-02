"""PR Watch's own fixer runs a list fixed at its start (bin/fixtools.py, bin/guard/buildcommands.py): in don't-ask mode, the
repo's build and test commands, git add, commit --amend and the push with a lease, gh's reads of the PR, its
description and push note, and PR Watch's own command with pr-fix's words only; nothing else, and nothing waits on
a prompt. The spec, the maintainer's yes of 2026-10-09: "Its command list is fixed at start, like a review pass's ...
Nothing else pushes." No sandbox: temporary folders, the rules read as Claude Code reads them (tests/permrules.py)."""
import os
import re
import shlex
import shutil
import sys
import tempfile
import unittest

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, TESTS)
import background  # noqa: E402
from guard import buildcommands  # noqa: E402
import devhands  # noqa: E402
import fixtools  # noqa: E402
import reviewtools  # noqa: E402
import selfreview  # noqa: E402
import selftools  # noqa: E402
from core.git import clone_folder  # noqa: E402
from guard import api as guard, memory  # noqa: E402
from permrules import runs  # noqa: E402

APP = "/Applications/PR Watch.app/Contents/Resources/pr-watch/bin"   # a space: each path in both quotes
DEV = "/Users/me/state/checkouts/.dev"
BRANCH, OLD = "feature/ABC-121-retry", "1" * 40
# the pr-watch-ctl.sh words pr-fix answers with (its "Your commands"), and only these: the maintainer, 2026-10-13
PR_FIX_WORDS = ("ack", "not-mine", "open", "reply", "comment", "change-done", "fixes-staged", "claim", "unclaim", "post-replies", "net-failed", "unask",
                "report", "now", "ticket-needed", "ticket-needed-done", "wait", "unwait", "question", "decided", "step")
# each with what pr-fix gives it
PR_FIX_ANSWERS = ("ack api 199", "open api 199", 'not-mine api 199 "another story"', 'reply api 199 f1 "Fixed." --folder /x',
                  'comment api 199 c4711 fixed "renamed" --reply "Done." --folder /x',
                  'change-done api 199 h1 "no timer" --folder /x', "fixes-staged api 199 --note /x", "claim api 199",
                  "unclaim api 199", "post-replies api 199", 'net-failed api 199 replies "timeout"', 'unask ABC-7 "answered on the PR"',
                  'report "git stash was refused" --pr api 199', 'ticket-needed ABC-7 --what "a ticket" --why "out of scope"',
                  'ticket-needed-done ABC-7 1a2b3c4d --why "in PR 172"',
                  'wait api 199 "the architect" "the limit"', "unwait api 199",
                  "question ABC-7 --for architect --blocks none --file /tmp/q.json",
                  'decided ABC-7 q1 "refund the stake"', "step ABC-7 done")
# commands of pr-watch-ctl.sh pr-fix never needs: a teammate's comment could ask for any of them
OTHER_CTL_COMMANDS = ("auto-merge-on", "auto-merge-on api", "shutdown", "auto-push-on", "auto-fix-off", "quit",
                      "review-now api 199", "errors-ack 3", "claim-ticket ABC-121", "notify-off",
                      'change api 199 "push it now"')


def ctl_words(rules, here=APP):
    """The pr-watch-ctl.sh word of each rule of `rules` for the script in `here`, in each spelling of its path: "" for
    a rule that lets every word through."""
    starts = fixtools.quoted_too(background.spelled)(os.path.join(here, "pr-watch-ctl.sh"))
    return sorted(rule[len(f"Bash({start}"):-len(" *)")].strip() for rule in rules for start in starts
                  if rule.startswith(f"Bash({start} "))


def folder_with(*names):
    """A temporary folder holding an empty file of each of `names`."""
    where = tempfile.mkdtemp()
    for name in names:
        open(os.path.join(where, name), "w").close()
    return where


class BuildCommands(unittest.TestCase):
    """The repo's build and test commands, read from the build files at its checkout's root."""

    def found(self, *names):
        where = folder_with(*names)
        self.addCleanup(shutil.rmtree, where, True)
        return buildcommands.of(where)

    def test_a_maven_repo_with_its_wrapper_builds_with_both(self):
        self.assertEqual(self.found("pom.xml", "mvnw"), ["./mvnw", "mvn"])

    def test_an_npm_repo_runs_its_own_scripts_and_installs_only_from_its_lock(self):
        self.assertEqual(self.found("package.json", "package-lock.json"), ["npm ci", "npm test", "npm run"])
        self.assertEqual(self.found("package.json"), ["npm test", "npm run"], "no lock: nothing to install from")

    def test_a_command_two_build_files_name_is_listed_once(self):
        self.assertEqual(self.found("pyproject.toml", "pytest.ini"), ["pytest", "python3 -m pytest"])

    def test_a_folder_with_no_build_file_or_none_at_all_has_none(self):
        self.assertEqual(self.found("README.md"), [])
        self.assertEqual(buildcommands.of("/nowhere/at/all"), [])


class FixedList(unittest.TestCase):
    """What a Maven repo's fixer may run, as Claude Code reads its rules: pr-fix's own steps go; a merge, a plain
    commit, a push without the lease, a publish and anything off the list are refused."""

    def setUp(self):
        starts = ["./mvnw", "mvn"]
        self.allowed = fixtools.allowed_tools(APP, background.spelled, [DEV, "/tmp"], starts)
        self.denied = fixtools.denied_tools(background.spelled, starts)

    def test_pr_fix_s_own_steps_run(self):
        ctl, refs = shlex.quote(f"{APP}/pr-watch-ctl.sh"), f'"{APP}/refs.py"'
        for command in ("git status", "git diff --staged", "git log --oneline -3", "git add src/Retry.java",
                        "git rm -q src/RetryTest.java src/RetryHelper.java", "git mv src/Old.java src/New.java",
                        "./mvnw -q test", "mvn -pl api verify", "mvn",
                        "gh pr view 199 --json title,body,headRefOid", "gh pr diff 199", "gh pr checks 199",
                        "gh run view 4711 --log-failed", "gh pr edit 199 --body-file /tmp/body.md",
                        'gh pr edit 199 --title "Retry the call twice"',
                        "gh pr comment 199 --body-file /tmp/note.md",
                        f"{ctl} ack api 199", f"{ctl} reply api 199 f1 \"Fixed.\" --diff -", f"{refs} sync",
                        f"{ctl} fixes-staged api 199 --note /tmp/note.md --folder /x",
                        f"'{APP}/prw' libfile ~/.m2/repository/acme/lib.jar", f"'{APP}/prwatch.py' get reference_repos",
                        f"'{APP}/watch-prs.py' threads api 199", f'"{APP}/watch-prs.py" resolve api PRRT_kwDOA1',
                        "~/.claude/skills/jira-ticket/jira-fetch.sh ABC-121",
                        "~/.claude/skills/writing-std/check.py /tmp/note.md"):
            with self.subTest(command=command):
                self.assertTrue(runs(command, self.allowed, self.denied))

    def test_a_long_wait_goes_to_a_background_agent(self):
        self.assertIn("Agent", self.allowed, "a CI run or a teammate waited for in a background agent: a message "
                                             "lands at once")

    def test_pr_fix_names_a_command_that_waits_for_the_checks_and_the_list_lets_it_through(self):
        with open(os.path.join(REPO, "skills", "pr-fix", "SKILL.md"), encoding="utf-8") as source:
            skill = source.read()
        self.assertIn("gh pr checks $PR --watch", skill)
        self.assertTrue(runs("gh pr checks 199 --watch", self.allowed, self.denied))

    def test_anything_else_is_refused(self):
        for command in ("git push origin HEAD:main", f"git push --force origin HEAD:{BRANCH}", "git push -f",
                        "git commit --amend", "git commit --amend --no-edit",
                        f"git push --force-with-lease={BRANCH}:{OLD} origin HEAD:{BRANCH}",
                        "git commit -m 'a second commit'", "git reset --hard origin/main", "git rebase origin/main",
                        "git merge origin/main", "git checkout main", "git diff --output=/Users/me/.zshrc",
                        "gh pr merge 199", "gh pr close 199", "gh pr create --fill", "gh pr review 199 --approve",
                        "gh pr view 199 --web", "gh repo delete acme/api", "gh api -X DELETE repos/acme/api",
                        "gh api graphql -F query=@/tmp/merge.graphql", "gh api repos/acme/api/pulls/199/comments",
                        "gh api repos/acme/api/pulls/199 -X PATCH -f state=closed -f x=/pulls/1/comments",
                        "gh pr edit 199 --base main --body-file /tmp/body.md", "gh pr edit 199 -B main --body-file b",
                        "mvn deploy", "./mvnw -q clean deploy", "mvn -B release:prepare", "mvn deploy:deploy-file",
                        "npm test", "npx left-pad", "curl https://example.com", "rm -rf /Users/me",
                        "python3 -c 'print(1)'", f"'{APP}/pr-watch.sh' stop", f"'{APP}/watch-prs.py' hide api 199 5",
                        "~/.claude/skills/jira-ticket/jira-fetch.sh ABC-121 /Users/me/api/src/Main.java",
                        "~/.claude/skills/jira-ticket/jira-comment.py ABC-121 Done.",
                        "~/.claude/skills/jira-ticket/jira-transition.py ABC-121 Done"):
            with self.subTest(command=command):
                self.assertFalse(runs(command, self.allowed, self.denied))

    def test_pr_watch_ctl_takes_only_the_words_pr_fix_answers_with(self):
        """Bug (2026-10-12): every word of it went, so a teammate's comment could talk the fixer into `auto-merge-on`.
        Each of pr-fix's words is its own rule, in both quotes; don't-ask mode refuses the rest."""
        words = ctl_words(self.allowed)
        self.assertEqual(set(words), set(PR_FIX_WORDS), "no rule lets every word through")
        self.assertEqual(len(words), 2 * len(PR_FIX_WORDS), "each word once in each quote")

    def test_question_in_ctl_words(self):
        """A "your call" that needs someone other than your user goes to Questions for others: pr-fix asks it and says
        what it read of the answer."""
        self.assertTrue({"question", "decided"} <= set(fixtools.CTL_WORDS))

    def test_pr_fix_s_words_run_and_pr_watch_ctl_s_others_are_refused(self):
        for ctl in (shlex.quote(f"{APP}/pr-watch-ctl.sh"), f'"{APP}/pr-watch-ctl.sh"'):
            for answer in PR_FIX_ANSWERS:
                with self.subTest(command=f"{ctl} {answer}"):
                    self.assertTrue(runs(f"{ctl} {answer}", self.allowed, self.denied))
            for other in OTHER_CTL_COMMANDS:
                with self.subTest(command=f"{ctl} {other}"):
                    self.assertFalse(runs(f"{ctl} {other}", self.allowed, self.denied))

    def test_the_words_on_the_list_are_the_ones_the_skill_runs(self):
        """A word pr-fix starts to use and the list lacks would ship refused; one it stops using, allowed."""
        with open(os.path.join(REPO, "skills", "pr-fix", "SKILL.md"), encoding="utf-8") as source:
            used = set(re.findall(r"\$CTL ([a-z][a-z-]*)", source.read()))
        self.assertEqual(used, set(fixtools.CTL_WORDS))

    def test_the_review_sessions_still_run_only_its_report(self):
        """A review pass's list (bin/reviewtools.py) and a private pass's (bin/selfreview.py) keep their one word."""
        config = {"state_dir": "/Users/me/state", "tickets_dir": "/Users/me/tickets"}
        self.assertEqual(ctl_words(reviewtools.allowed_tools(config, "/Users/me/own", APP, background.spelled)),
                         ["report", "report"])
        self.assertEqual(ctl_words(selftools.allowed_tools(config, "api", background.spelled, APP)),
                         ["report", "report"])

    def test_no_rule_lets_every_git_or_gh_command_through(self):
        self.assertFalse({"Bash(git *)", "Bash(gh *)", "Bash(gh api *)", "Bash(*)", "Bash"} & set(self.allowed))

    def test_no_rule_ends_in_the_old_literal_prefix(self):
        """Claude Code reads a rule ending in ":*" as a literal prefix, with no wildcard: `git push
        --force-with-lease=* origin HEAD:*` refused every real push."""
        self.assertEqual([rule for rule in self.allowed + self.denied if rule.endswith(":*)")], [])

    def test_only_pr_fix_and_the_two_skills_it_leans_on_load(self):
        """A loaded skill's allowed-tools go without asking: jira-ticket's curl and python3 would run anything, and
        pr-review's or pr-implement's gh and git any command. The ticket is printed by its fetch instead."""
        skills = [rule for rule in self.allowed if rule.startswith("Skill")]
        self.assertEqual(skills, ["Skill(pr-fix)", "Skill(check-reference)", "Skill(writing-std)"])

    def test_a_step_that_ships_the_build_is_refused_and_a_release_build_is_not(self):
        starts = ["mvn", "cargo test", "go test", "npm run"]
        allowed = fixtools.allowed_tools(APP, background.spelled, [DEV], starts)
        denied = fixtools.denied_tools(background.spelled, starts)
        for command in ("cargo test --release", "go test ./pkg/release/...", "mvn -Ddeploy.skip=true verify",
                        "npm run test:unit"):
            with self.subTest(command=command):
                self.assertTrue(runs(command, allowed, denied))
        for command in ("mvn deploy", "mvn -q clean deploy", "npm run release", "npm run publish:docs",
                        "mvn site:deploy", "mvn org.apache.maven.plugins:maven-deploy-plugin:3.1.1:deploy"):
            with self.subTest(command=command):
                self.assertFalse(runs(command, allowed, denied))

    def test_a_checkout_s_path_with_no_space_runs_in_double_quotes_too(self):
        """pr-fix quotes every path of PR Watch's ("$PRW/bin/refs.py"); a checkout's has no space to need it."""
        here = "/Users/me/pr-watch/bin"
        allowed = fixtools.allowed_tools(here, background.spelled, [DEV], [])
        denied = fixtools.denied_tools(background.spelled, [])
        for command in (f'"{here}/pr-watch-ctl.sh" ack api 199', f"{here}/pr-watch-ctl.sh ack api 199",
                        f'"{here}/refs.py" sync', f'"{here}/watch-prs.py" threads api 199'):
            with self.subTest(command=command):
                self.assertTrue(runs(command, allowed, denied))

    def test_pr_fix_widens_nothing_when_it_loads(self):
        """A skill's allowed-tools go without asking while it runs: pr-fix's Bash(git *) and Bash(gh *) would let a
        plain commit, a push without the lease or a closed PR through."""
        with open(os.path.join(REPO, "skills", "pr-fix", "SKILL.md"), encoding="utf-8") as source:
            line = next(line for line in source if line.startswith("allowed-tools:"))
        self.assertNotIn("Bash", line)

    def test_it_writes_only_in_its_folders(self):
        writes = [rule for rule in self.allowed if rule.startswith(("Edit(", "Write("))]
        allowed = [DEV, "/tmp", os.path.realpath("/tmp")]
        self.assertTrue(writes)
        for rule in writes:
            with self.subTest(rule=rule):
                self.assertIn(rule[rule.index("(") + 2:-len("/**)")], allowed)
        self.assertIn(f"Write(/{os.path.realpath('/tmp')}/**)", writes, "/tmp as the path it really is too")


class Launch(unittest.TestCase):
    """Auto-fix's session's permission flags (devhands.pr_rules()): don't-ask mode and its list, the build commands
    of its worktree and of PR Watch's clone of each watched repo, PR Watch's dev worktrees and the temp folders as
    folders of its own."""

    def setUp(self):
        self.state = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.state, True)
        self.config = {"state_dir": self.state, "jira_site": "", "repos": [{"name": "api"}, {"name": "web"}]}
        self.where = devhands.worktree_path(self.config, "api", 199)
        for folder, names in ((self.where, ("pom.xml", "mvnw")), (clone_folder(self.state, "web"), ("gradlew",))):
            os.makedirs(folder)
            for name in names:
                open(os.path.join(folder, name), "w").close()
        self.limits = devhands.pr_limits(self.config, self.where, BRANCH)
        self.rules = devhands.pr_rules(self.config, self.where, self.limits)

    def listed(self, flag):
        start = self.rules.index(flag) + 1
        end = next((at for at in range(start, len(self.rules)) if self.rules[at].startswith("--")), len(self.rules))
        return self.rules[start:end]

    def test_it_runs_in_dont_ask_mode_with_the_repos_build_commands(self):
        self.assertEqual(self.rules[:2], ["--permission-mode", "dontAsk"])
        self.assertIn("Bash(./mvnw *)", self.listed("--allowedTools"), "read from its worktree's build files")
        self.assertIn("Bash(mvn * deploy*)", self.listed("--disallowedTools"))

    def test_a_story_s_pr_in_another_watched_repo_builds_there_too(self):
        """It is given another PR of its ticket after its launch, maybe of another repo (bin/devcheckouts.py): that
        repo's build commands are on its list from the start, read from PR Watch's clone of it."""
        self.assertIn("Bash(./gradlew *)", self.listed("--allowedTools"))
        self.assertIn("Bash(./gradlew * publish*)", self.listed("--disallowedTools"))

    def test_its_folders_are_the_dev_worktrees_and_the_temp_folders_not_the_worktree_again(self):
        added = [self.rules[at + 1] for at, flag in enumerate(self.rules) if flag == "--add-dir"]
        dev = os.path.dirname(self.where)
        self.assertEqual(added[0], dev, "another PR's worktree of its ticket is there too")
        self.assertNotIn(self.where, added, "its own worktree is where it starts")
        self.assertTrue(set(added[1:]) <= set(self.limits["folders"]), "the temp folders its guard allows")
        self.assertIn("/tmp", added)
        self.assertIn(memory.folder(self.where), added, "and its Claude Code memory folder, which its guard allows")

    def test_it_runs_pr_watch_ctl_in_each_spelling_and_the_guard_still_holds_the_branch(self):
        ctl = os.path.join(devhands.HERE, "pr-watch-ctl.sh")
        allowed = self.listed("--allowedTools")
        self.assertTrue(runs(f"{shlex.quote(ctl)} ack api 199", allowed, self.listed("--disallowedTools")))
        push = f"git push --force-with-lease=main:{OLD} origin HEAD:main"
        self.assertFalse(runs(push, allowed, []), "the list allows no push: PR Watch pushes")
        self.assertTrue(guard.check({"tool_name": "Bash", "tool_input": {"command": push}, "cwd": self.where},
                                    self.limits), "the guard refuses a branch not its own")

    def test_its_launch_refuses_pr_watch_ctl_s_words_pr_fix_never_needs(self):
        """Its list, and its guard too: an allow rule in your settings adds to the list (setup's "Add them for me"
        allows pr-watch-ctl.sh with every word), never to the guard."""
        ctl = shlex.quote(os.path.join(devhands.HERE, "pr-watch-ctl.sh"))
        allowed, denied = self.listed("--allowedTools"), self.listed("--disallowedTools")
        self.assertEqual(set(ctl_words(allowed, devhands.HERE)), set(PR_FIX_WORDS))
        for other in OTHER_CTL_COMMANDS:
            with self.subTest(command=other):
                self.assertFalse(runs(f"{ctl} {other}", allowed, denied))
                self.assertTrue(guard.check({"tool_name": "Bash", "tool_input": {"command": f"{ctl} {other}"},
                                             "cwd": self.where}, self.limits))
        for answer in PR_FIX_ANSWERS:
            with self.subTest(command=answer):
                self.assertEqual(guard.check({"tool_name": "Bash", "tool_input": {"command": f"{ctl} {answer}"},
                                              "cwd": self.where}, self.limits), "")


if __name__ == "__main__":
    unittest.main()
