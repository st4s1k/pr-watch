"""Each limit of PR Watch's own session, refused and allowed, through check() as the hook asks it: a merge, a push to
another branch or remote, an overwrite without --force-with-lease, a write outside its folders (Bash and the edit
tools), a Jira write, PR Watch's own command with a word it was not given. The session's worktree is a temporary git
folder on its own branch; HOME and the temp folder are made-up ones beside it. The item: "A guard hook refuses merge,
pushes to other branches and writes outside its folders, whatever the prompt says." Seconds."""
import os
import shlex
import shutil
import subprocess
import sys
import tempfile
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from guard import api  # noqa: E402

OWN = "feature/ABC-12-retry"
MERGES = "PR Watch's guard: this session never merges a PR. Leave the merge to your user."
LEASE = "PR Watch's guard: overwrite a branch only with --force-with-lease: drop --force, -f and the + before a branch."
BRANCHES = "PR Watch's guard: this session changes a branch only with its own git push."
JIRA = "PR Watch's guard: this session never writes to Jira. PR Watch moves the ticket itself when the build starts."


class Rules(unittest.TestCase):

    def setUp(self):
        self.tmp = os.path.realpath(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.tmp, True)
        self.work, self.ticket = os.path.join(self.tmp, "wt"), os.path.join(self.tmp, "tickets", "ABC-12")
        self.home, self.temp = os.path.join(self.tmp, "home"), os.path.join(self.tmp, "temp")
        for folder in (self.work, self.ticket, self.home, self.temp):
            os.makedirs(folder)
        subprocess.run(["git", "init", "--quiet", self.work], check=True)
        subprocess.run(["git", "-C", self.work, "checkout", "--quiet", "-b", OWN], check=True)
        self.limits = dict(api.limits([self.work, self.ticket], branches=[OWN], jira_site="acme.atlassian.net"),
                           folders=[self.work, self.ticket, self.temp])   # the temp folder: the made-up one
        self.env = {"HOME": self.home, "TMPDIR": self.temp + "/"}

    def bash(self, command, cwd=None):
        return api.check({"tool_name": "Bash", "tool_input": {"command": command}, "cwd": cwd or self.work},
                         self.limits, self.env)

    def refused(self, commands, said=None):
        for command in commands:
            with self.subTest(command=command):
                why = self.bash(command)
                self.assertTrue(why.startswith("PR Watch's guard: "), f"not refused: {command}")
                if said:
                    self.assertEqual(why, said)

    def allowed(self, commands):
        for command in commands:
            with self.subTest(command=command):
                self.assertEqual(self.bash(command), "")

    def outside(self, where):
        return f"PR Watch's guard: this session writes only in {', '.join(self.limits['folders'])}, not in {where}."

    # ---------- merge ----------

    def test_a_merge_is_refused_however_it_is_asked(self):
        self.refused(["gh pr merge 12 --squash", "gh pr merge --auto --rebase", "/opt/homebrew/bin/gh pr merge 12",
                      "gh api -X PUT repos/acme/api/pulls/12/merge",
                      "gh api graphql -f query='mutation { mergePullRequest(input: {pullRequestId: \"x\"}) { x } }'",
                      "gh api graphql -f query='mutation { enablePullRequestAutoMerge(input: {}) { x } }'",
                      "bash -lc 'gh pr merge 12'", "eval gh pr merge 12", "echo $(gh pr merge 12)",
                      "env GH_TOKEN=x nohup gh pr merge 12", "git status && gh pr merge 12",
                      "echo 12 | xargs gh pr merge", "echo 12 | xargs -I{} gh pr merge {}",
                      "cat <<EOF\n$(gh pr merge 12)\nEOF", "cat <<EOF\n`gh pr merge 12`\nEOF",
                      "gh api -X POST repos/acme/api/merges -f base=main -f head=feature/x"], MERGES)

    def test_the_command_launchctl_runs_is_read_as_if_run_plainly(self):
        """Bug (2026-10-13): setup's "Add them for me" allows launchctl with every word, and the guard stopped at it,
        so `launchctl submit -l x -- gh pr merge 12` passed. It reads what submit, bsexec and asuser run."""
        self.refused(["launchctl submit -l x -- gh pr merge 12", "launchctl submit -l x -o x.log -- gh pr merge 12",
                      "launchctl submit -lx -- gh pr merge 12", "launchctl submit -l -- gh pr merge 12",
                      "launchctl submit -l x -p /opt/homebrew/bin/gh -- echo pr merge 12",
                      "launchctl bsexec 1 gh pr merge 12", "launchctl asuser 502 gh pr merge 12",
                      "/bin/launchctl asuser 502 nohup gh pr merge 12",
                      "launchctl asuser 502 launchctl submit -l x -- bash -c 'gh pr merge 12'"], MERGES)
        self.allowed(["launchctl list", "launchctl list local.pr-watch", "launchctl print gui/502/local.pr-watch",
                      "launchctl submit -l x -- gh pr view 12"])

    def test_launchctl_debug_is_refused_as_a_command_it_cannot_read(self):
        """launchctl debug sets what a service runs at its next start, in words the guard cannot read for sure."""
        self.refused(["launchctl debug gui/502/x --program /opt/homebrew/bin/gh -- pr merge 12",
                      "launchctl debug gui/502/x /opt/homebrew/bin/gh pr merge 12", "launchctl debug gui/502/x",
                      "nohup launchctl debug gui/502/x -- touch notes.txt"],
                     "PR Watch's guard: this session never runs launchctl debug, because the guard cannot read what "
                     "it runs.")

    def test_launchctl_load_and_bootstrap_are_refused_as_commands_it_cannot_read(self):
        """Bug (2026-10-13): `launchctl load` and `bootstrap` start what a plist names, which the guard never reads,
        so a session could write a plist whose program is `gh pr merge 12` and load it."""
        for word, commands in (("load", ["launchctl load x.plist", "launchctl load -w ~/Library/LaunchAgents/x.plist",
                                         "/bin/launchctl load x.plist", "nohup launchctl load x.plist"]),
                               ("bootstrap", ["launchctl bootstrap gui/502 x.plist",
                                              "launchctl asuser 502 launchctl bootstrap gui/502 x.plist"])):
            self.refused(commands, f"PR Watch's guard: this session never runs launchctl {word}, because the guard "
                                   "cannot read what it runs.")
        self.allowed(["launchctl list", "launchctl print gui/502/local.pr-watch"])

    def test_a_branch_changed_through_the_api_is_refused(self):
        self.refused(["gh api -X PATCH repos/acme/api/git/refs/heads/main -f sha=abc",
                      "gh api repos/acme/api/git/refs -f ref=refs/heads/x -f sha=abc",
                      "gh api -X PUT repos/acme/api/contents/README.md -f message=x -f content=eA==",
                      "gh api --method DELETE repos/acme/api/git/refs/heads/old"], BRANCHES)
        self.allowed(["gh api repos/acme/api/git/refs/heads/main", "gh api repos/acme/api/contents/README.md"])

    def test_a_quoted_heredoc_is_only_text(self):
        self.allowed(["cat > $TMPDIR/b.md <<'EOF'\nRun $(gh pr merge 12) and `git push origin main` later.\nEOF",
                      "gh pr comment 12 --body \"$(cat <<'END-BODY'\nIt's $(not run) here\nEND-BODY\n)\""])

    def test_reading_and_drafting_a_pr_goes(self):
        self.allowed(["gh pr view 12 --json state", "gh pr create --draft --title '[ABC-12] Retry' --body-file b.md",
                      "gh pr comment 12 --body-file b.md", "gh api repos/acme/api/pulls/12", "gh pr checks 12",
                      "git merge --ff-only origin/main"])

    def test_a_draft_based_on_an_open_prs_branch_goes_and_that_branch_takes_no_push(self):
        """The maintainer, 2026-10-13: "does it depend on 197? if yes then branch": the draft stacks on that PR."""
        self.allowed([f"gh pr create --draft --base feature/ABC-11-order --head {OWN} --title '[ABC-12] Retry' "
                      "--body-file b.md", "gh pr edit 13 --base main", f"git push -u origin HEAD:{OWN}"])
        self.refused(["git push origin HEAD:feature/ABC-11-order", "git push origin feature/ABC-11-order"])

    # ---------- push ----------

    def test_a_push_to_its_own_branch_goes_with_or_without_naming_it(self):
        self.allowed([f"git push origin HEAD:{OWN}", f"git push -u origin HEAD:{OWN}", f"git push origin {OWN}",
                      f"git push origin HEAD:refs/heads/{OWN}", "git push", "git push origin",
                      f"git push --force-with-lease={OWN}:{'1' * 40} origin HEAD:{OWN}",
                      f"git push --force-with-lease --force-if-includes origin HEAD:{OWN}",
                      f"git -C {self.work} push origin HEAD:{OWN}"])

    def test_a_push_to_another_branch_or_remote_is_refused(self):
        self.refused(["git push origin HEAD:main"],
                     f"PR Watch's guard: this session pushes only to {OWN}, not to main.")
        self.refused(["git push origin HEAD:feature/ABC-99-other", "git push origin main",
                      "git push origin HEAD:refs/tags/v1", f"git push origin HEAD:{OWN} HEAD:main"])
        self.refused([f"git push upstream HEAD:{OWN}", f"git push https://github.com/other/api HEAD:{OWN}"])
        self.refused(["git push origin --all", "git push --mirror", "git push --tags"])
        self.refused(["git push origin HEAD:$(git branch --show-current)", "git push origin HEAD:$BRANCH"],
                     "PR Watch's guard: name the branch you push to: git push origin HEAD:<your branch>.")

    def test_a_branch_is_never_deleted_not_even_its_own(self):
        self.refused([f"git push origin :{OWN}", f"git push -d origin {OWN}", f"git push origin --delete {OWN}",
                      "git push origin --delete feature/ABC-99-other", "git push origin :release"],
                     "PR Watch's guard: this session never deletes a branch on GitHub.")

    def test_a_bare_push_from_another_branch_is_refused(self):
        subprocess.run(["git", "-C", self.work, "checkout", "--quiet", "-b", "main"], check=True)
        self.refused(["git push", "git push origin HEAD"], f"PR Watch's guard: this session pushes only to {OWN}, "
                                                           "not to main.")

    def test_an_overwrite_without_the_lease_is_refused(self):
        self.refused([f"git push --force origin HEAD:{OWN}", f"git push -f origin HEAD:{OWN}",
                      f"git push -uf origin HEAD:{OWN}", f"git push origin +HEAD:{OWN}",
                      f"git push --force --force-with-lease origin HEAD:{OWN}"], LEASE)

    def test_a_branch_with_its_tickets_key_is_its_own_when_the_limits_name_keys(self):
        self.limits = api.limits([self.work], keys=["ABC-12", "ABC-13"])
        self.allowed(["git push -u origin HEAD:feature/ABC-12-retry", "git push origin HEAD:abc-13-upload",
                      "git push origin HEAD:ABC-13"])
        self.refused(["git push origin HEAD:feature/ABC-120-other", "git push origin HEAD:feature/XABC-12",
                      "git push origin HEAD:main"])

    # ---------- writes ----------

    def test_a_write_in_its_own_folders_and_the_temp_folder_goes(self):
        self.allowed(["echo x > notes.txt", f"echo x >> {self.ticket}/plan.md", "echo x > $TMPDIR/body.md",
                      "cat > $TMPDIR/body.md <<'EOF'\nIt's \"odd\" ) text > /etc/hosts\nEOF",
                      "f=$(mktemp) && echo x > \"$f\"", "mkdir -p build/out && touch build/out/a",
                      "git add -A && git commit -m 'Retry the upload'", "rm -rf build", "cp a.txt b.txt",
                      "sed -i '' 's/a/b/' src/a.py", "echo x 2>/dev/null >&2", "ls ~ > /dev/null",
                      f"cd {self.ticket} && echo x > notes.md", "OUT=$TMPDIR/x.json; echo {} > $OUT",
                      "export OUT=${TMPDIR}y.json && echo {} > $OUT", "find . -name '*.pyc' -delete",
                      "curl -o $TMPDIR/page.html https://example.com", "wget https://example.com"])

    def test_a_write_outside_its_folders_is_refused_and_says_where_it_may_write(self):
        self.refused(["echo x > ~/notes.txt"], self.outside(os.path.join(self.home, "notes.txt")))
        self.refused(["rm -rf ~/Workspace/api/*"], self.outside(os.path.join(self.home, "Workspace", "api")))
        self.refused(["echo x | tee -a ~/.zshrc", "cp a.txt ~/a.txt", "mv a.txt ../a.txt", "touch ../x",
                      "sed -i '' 's/a/b/' ~/.zshrc", "perl -pi -e 's/a/b/' ~/.zshrc", "mkdir ~/x",
                      "curl -sSo ~/x https://example.com", "wget -P ~/dl https://example.com", "dd if=/dev/zero of=~/x",
                      "cd ~ && echo x > notes.txt", "cd .. && rm -rf tickets", "chmod +x ~/x", "ln -s a ~/b",
                      "bash -c 'echo x > ~/y'", "echo $(echo x > ~/y)", "find ~ -name x -delete"])

    def test_a_command_launchctl_hands_to_launchd_writes_from_its_folder_not_the_sessions(self):
        """Bug (2026-10-13): launchd starts a submitted command in /, so its paths are read from there."""
        self.refused(["launchctl submit -l x -- rm -rf notes.txt"], self.outside("/notes.txt"))
        self.refused([f"launchctl submit -l x -- rm -rf {self.home[1:]}",
                      "launchctl submit -l x -- bash -c 'echo x > notes.txt'"])
        self.allowed([f"launchctl submit -l x -- touch {self.work[1:]}/notes.txt",
                      "launchctl asuser 502 touch notes.txt",
                      "launchctl submit -l x -- echo hi > notes.txt"])   # the shell opens it, in its own folder

    def test_the_files_launchd_writes_for_launchctl_are_writes(self):
        """Bug (2026-10-13): launchd writes the files of `launchctl submit -o` and `-e`, and of `launchctl debug
        --stdout` and `--stderr`, and the guard never saw them. submit's are read from /, debug's from a folder the
        guard cannot know."""
        zshrc, log = os.path.join(self.home, ".zshrc"), os.path.join(self.work, "notes.log")
        self.refused(["launchctl submit -l x -o ~/.zshrc -- echo hi", f"launchctl submit -l x -e {zshrc} -- echo hi",
                      f"launchctl submit -l x -o{zshrc} -- echo hi",
                      f"nohup launchctl submit -l x -o {zshrc} -- echo hi",
                      f"launchctl submit -l x -o {log} -e {zshrc} -- echo hi",
                      f"launchctl asuser 502 launchctl submit -l x -e {zshrc} -- echo hi",
                      f"launchctl debug gui/502/x --stdout {zshrc}",
                      f"launchctl debug gui/502/x --stderr {zshrc} -- echo hi"], self.outside(zshrc))
        self.refused(["launchctl submit -l x -o notes.log -- echo hi"], self.outside("/notes.log"))
        self.refused(["launchctl debug gui/502/x --stdout notes.log"],
                     "PR Watch's guard: it cannot tell where notes.log is. Write the path out in full.")
        self.refused([f"launchctl debug gui/502/x --stdout {log}"],     # inside: debug itself stays refused
                     "PR Watch's guard: this session never runs launchctl debug, because the guard cannot read what "
                     "it runs.")
        self.allowed([f"launchctl submit -l x -o {log} -e {log} -- echo hi",
                      f"launchctl submit -l x -o {self.work[1:]}/notes.log -- echo hi",
                      "launchctl submit -l x -o /dev/null -- echo hi"])

    def test_cd_moves_only_where_this_shell_runs_it_itself(self):
        """Bug (2026-10-13): `nohup cd x` runs cd in a child, so the shell stays where it was; `command cd x` and
        `builtin cd x` move it."""
        src = os.path.join(self.home, "src")
        self.refused([f"cd {self.home} && nohup cd {self.work} && rm -rf src",
                      f"cd {self.home} && launchctl asuser 502 cd {self.work} && rm -rf src",
                      f"cd {self.home} && command -v cd {self.work} && rm -rf src",
                      "builtin cd ~ && rm -rf src", "command cd ~ && rm -rf src"], self.outside(src))
        self.allowed([f"cd {self.home} && command cd {self.work} && rm -rf src",
                      f"cd {self.home} && time cd {self.work} && rm -rf src"])

    def test_git_that_changes_another_folder_is_refused_and_git_that_reads_it_goes(self):
        api_checkout = os.path.join(self.home, "Workspace", "api")
        self.refused([f"cd {api_checkout} && git commit -am x", f"git -C {api_checkout} checkout main",
                      f"git -C {api_checkout} stash", f"git -C {api_checkout} branch -D old",
                      f"git -C {api_checkout} push origin HEAD:{OWN}",
                      f"git clone https://github.com/acme/api {api_checkout}",
                      "git worktree add ../other", f"git -C {api_checkout} fetch"])
        self.allowed([f"git -C {api_checkout} log --oneline -3", f"git -C {api_checkout} status",
                      f"git -C {api_checkout} branch --show-current", f"git -C {api_checkout} diff main",
                      f"git -C {api_checkout} remote -v", f"git -C {api_checkout} config --get remote.origin.url",
                      "git clone https://github.com/acme/api $TMPDIR/api", "git fetch origin main"])

    def test_the_real_temp_folders_are_its_own_as_limits_gives_them(self):
        self.limits = api.limits([self.work], branches=[OWN])
        self.allowed([f"echo x > {tempfile.gettempdir()}/pr-watch-guard-test.txt", "echo x > /tmp/body.md",
                      "cat > /private/tmp/body.md < /dev/null"])
        self.refused(["echo x > /var/empty/notes.txt"])

    def test_a_path_it_cannot_tell_is_refused_for_a_write(self):
        self.refused(["echo x > $OUT"], "PR Watch's guard: it cannot tell where $OUT is. Write the path out in full.")
        self.refused(["echo x > ${OUT:-/tmp/x}", "cp a.txt $(cat dest)", "cd $SOMEWHERE && echo x > notes.md",
                      "cd - && echo x > notes.md"])

    def test_a_path_set_earlier_in_the_command_is_judged_where_it_points(self):
        self.limits["folders"].append("/tmp")              # as limits() gives it
        self.allowed(['LOG=/tmp/b.log; echo x > "$LOG"', 'LOG=/tmp/b.log; mvn -q verify > "$LOG" 2>&1',
                      'LOG="${TMPDIR:-/tmp}/b.log"; echo x > "$LOG"', 'echo x > "${TMPDIR-/var/x}/b.log"'])
        self.refused(['LOG=/etc/b.log; echo x > "$LOG"'], self.outside("/etc/b.log"))
        self.refused(['echo x > "${NOWHERE:-/tmp}/b.log"'],
                     "PR Watch's guard: it cannot tell where ${NOWHERE:-/tmp}/b.log is. Write the path out in full.")
        self.refused(['LOG=/tmp/b.log echo y; echo x > "$LOG"'],
                     "PR Watch's guard: it cannot tell where $LOG is. Write the path out in full.")

    def test_the_edit_tools_write_only_in_its_folders(self):
        def edit(tool, path, key="file_path"):
            return api.check({"tool_name": tool, "tool_input": {key: path}, "cwd": self.work}, self.limits, self.env)
        self.assertEqual(edit("Write", os.path.join(self.ticket, "plan.md")), "")
        self.assertEqual(edit("Edit", os.path.join(self.work, "src", "a.py")), "")
        self.assertEqual(edit("MultiEdit", "src/a.py"), "", "a relative path is from its folder")
        self.assertEqual(edit("Write", os.path.join(self.temp, "body.md")), "")
        settings = os.path.join(self.home, ".claude", "settings.json")
        self.assertEqual(edit("Edit", settings), self.outside(settings))
        self.assertTrue(edit("NotebookEdit", os.path.join(self.home, "a.ipynb"), "notebook_path"))
        self.assertTrue(edit("Write", ""), "no path: refused")

    def test_a_link_in_its_folder_to_elsewhere_is_elsewhere(self):
        os.symlink(self.home, os.path.join(self.work, "out"))
        self.refused(["echo x > out/notes.txt"])

    # ---------- Jira ----------

    def test_a_jira_write_is_refused(self):
        skill = "~/.claude/skills/jira-ticket"
        self.refused([f"{skill}/jira-comment.py acme.atlassian.net ABC-12 c.md",
                      f"python3 {skill}/jira-create.py acme.atlassian.net b.md --project ABC --type Task --like ABC-1",
                      f"{skill}/jira-transition.py acme.atlassian.net ABC-12 31",
                      f"{skill}/jira-description.py acme.atlassian.net ABC-12 put d.json",
                      "curl -s -X POST https://acme.atlassian.net/rest/api/3/issue/ABC-12/comment -d @c.json",
                      "curl -XPUT https://acme.atlassian.net/rest/api/3/issue/ABC-12 --data-binary @f.json",
                      "curl --json @t.json https://jira.example.com/rest/api/2/issue/ABC-12/transitions",
                      "wget --post-data='{}' https://acme.atlassian.net/rest/api/3/issue",
                      "acli jira workitem transition --key ABC-12 --status Done",
                      "acli jira workitem comment create --key ABC-12 --body x"], JIRA)
        self.refused(["curl -s -X POST https://acme.atlassian.net/rest/api/3/issue -d @t.json",
                      "curl -X POST https://acme.atlassian.net/rest/api/3/issue/ABC-12/comment "
                      "https://acme.atlassian.net/rest/api/3/search -d @c.json"], JIRA)
        self.refused([f"{skill}/jira-sync.sh ABC-12", f"{skill}/jira-changes.py --mark ABC-12"],
                     "PR Watch's guard: this session never syncs tickets: that writes your user's ticket folders. "
                     "Use jira-fetch.sh.")

    def test_a_ticket_s_session_comments_and_moves_in_its_ticket_s_family_only(self):
        """The maintainer, 2026-10-16: "yes change guard": the session on ABC-12 (story ABC-1, subtasks ABC-11 and
        ABC-12) posts its comments and moves its tickets; another key and every other Jira write stay refused."""
        self.limits["jira_keys"] = ["ABC-12", "ABC-1", "ABC-11"]
        skill = "~/.claude/skills/jira-ticket"
        self.allowed([f"{skill}/jira-comment.py acme.atlassian.net ABC-1 {self.ticket}/q.md",
                      f"python3 {skill}/jira-comment.py acme.atlassian.net ABC-11 c.md --reply-to 10042",
                      f"{skill}/jira-comment.py acme.atlassian.net abc-12 c.md --update 10043",
                      f"{skill}/jira-transition.py acme.atlassian.net ABC-11 31"])
        self.refused([f"{skill}/jira-comment.py acme.atlassian.net ABC-13 c.md"],
                     "PR Watch's guard: this session writes to Jira only on its ticket, its story and the story's "
                     "subtasks (ABC-12, ABC-1, ABC-11), not on ABC-13.")
        self.assertIn("not on XYZ-1", self.bash(f"{skill}/jira-transition.py acme.atlassian.net XYZ-1 31"))
        self.refused([f"python3 {skill}/jira-create.py acme.atlassian.net b.md --project ABC --type Task --like ABC-1",
                      f"{skill}/jira-description.py acme.atlassian.net ABC-12 put d.json",
                      "curl -s -X POST https://acme.atlassian.net/rest/api/3/issue/ABC-12/comment -d @c.json",
                      "wget --post-data='{}' https://acme.atlassian.net/rest/api/3/issue/ABC-12/comment",
                      "acli jira workitem comment create --key ABC-12 --body x"], JIRA)
        self.refused([f"{skill}/jira-sync.sh ABC-12"])

    def test_a_session_with_no_ticket_never_comments_on_jira(self):
        """Auto-fix and the reviews hold no ticket's family: "never writes to Jira" as before."""
        skill = "~/.claude/skills/jira-ticket"
        self.assertNotIn("jira_keys", api.limits([self.work], branches=[OWN], jira_site="acme.atlassian.net"))
        self.refused([f"{skill}/jira-comment.py acme.atlassian.net ABC-12 c.md",
                      f"{skill}/jira-transition.py acme.atlassian.net ABC-12 31"], JIRA)

    def test_a_jira_read_goes(self):
        skill = "~/.claude/skills/jira-ticket"
        self.allowed([f"{skill}/jira-fetch.sh ABC-12 {self.ticket}/ABC-12.xml",
                      f"{skill}/jira-render.py {self.ticket}/ABC-12.xml --comments",
                      f"{skill}/jira-transition.py acme.atlassian.net ABC-12",
                      f"{skill}/jira-description.py acme.atlassian.net ABC-12 get {self.ticket}/d.json",
                      f"{skill}/jira-changes.py ABC-12",
                      "curl -s https://acme.atlassian.net/rest/api/3/issue/ABC-12",
                      "curl -s -G --data-urlencode 'jql=assignee=currentUser()' "
                      "https://acme.atlassian.net/rest/api/3/search",
                      "curl -s -X POST https://acme.atlassian.net/rest/api/3/search/jql -d @query.json",
                      "acli jira workitem view ABC-12"])

    # ---------- other tools ----------

    def test_an_mcp_tool_that_merges_or_writes_to_jira_is_refused_and_one_that_reads_goes(self):
        def tool(name):
            return api.check({"tool_name": name, "tool_input": {}}, self.limits, self.env)
        for name in ("mcp__github__merge_pull_request", "mcp__github__push_files",
                     "mcp__github__create_or_update_file", "mcp__atlassian__addCommentToJiraIssue",
                     "mcp__atlassian__createJiraIssue", "mcp__atlassian__transitionJiraIssue",
                     "mcp__atlassian__editJiraIssue", "mcp__jira__jira_update_issue"):
            with self.subTest(tool=name):
                self.assertTrue(tool(name).startswith("PR Watch's guard: "))
        for name in ("mcp__github__get_pull_request", "mcp__atlassian__getJiraIssue",
                     "mcp__atlassian__searchJiraIssuesUsingJql", "mcp__atlassian__getTransitionsForJiraIssue",
                     "mcp__jira__jira_get_link_types", "mcp__atlassian__createConfluencePage"):
            with self.subTest(tool=name):
                self.assertEqual(tool(name), "")

    def test_a_monitor_runs_a_command_and_is_read_as_one(self):
        def monitor(command):
            return api.check({"tool_name": "Monitor", "tool_input": {"command": command}, "cwd": self.work},
                             self.limits, self.env)
        self.assertEqual(monitor("gh pr merge 12"), MERGES)
        self.assertEqual(monitor("gh pr checks 12 --watch"), "")

    def test_a_command_it_cannot_read_is_refused(self):
        self.refused(["echo 'unclosed", 'echo "unclosed', "echo $(unclosed",
                      "echo " + "$(echo " * 60 + "x" + ")" * 60 + " && gh pr merge 12"])
        deep = "gh pr view 1"
        for _ in range(6):                                # one more than it reads
            deep = f"bash -c {shlex.quote(deep)}"
        self.refused([deep])

    # ---------- PR Watch's own command ----------

    def test_pr_watch_ctl_runs_only_with_the_words_the_session_was_given(self):
        """Bug (2026-10-12): an allow rule in your settings (setup's "Add them for me" writes one) lets pr-watch-ctl.sh
        run with every word, so a teammate's comment could talk the own fixer into `auto-merge-on`. Its limits name
        the words it may run, whatever the settings allow."""
        app = shlex.quote("/Applications/PR Watch.app/Contents/Resources/pr-watch/bin/pr-watch-ctl.sh")
        checkout = "/Users/me/pr-watch/bin/pr-watch-ctl.sh"
        self.allowed([f"{app} auto-merge-on", f"{checkout} shutdown"])     # no words given: every word
        self.limits["ctl_words"] = ["ack", "not-mine", "report"]
        self.allowed([f"{app} ack api 12", f'{checkout} not-mine api 12 "another story"',
                      '"$PRW/bin/pr-watch-ctl.sh" report "git stash was refused" --pr api 12',
                      f"git diff --staged | {checkout} ack api 12"])
        said = ("PR Watch's guard: this session runs pr-watch-ctl.sh only with ack, not-mine, report, not with "
                "auto-merge-on.")
        self.refused([f"{app} auto-merge-on", f"{checkout} auto-merge-on api", f"bash {checkout} auto-merge-on",
                      f"sh -c '{checkout} auto-merge-on'", f"git status && {checkout} auto-merge-on",
                      f'CTL={checkout}; "$CTL" auto-merge-on', f"W=auto-merge-on; {checkout} $W"], said)
        self.refused([f"{checkout} shutdown", f"{checkout} errors-ack 3", f"{checkout} claim-ticket ABC-12",
                      f"{checkout} ackx api 12"])
        self.refused([checkout], "PR Watch's guard: this session runs pr-watch-ctl.sh only with ack, not-mine, "
                                 "report, not alone.")
        self.refused([f"launchctl submit -l x -- {checkout} auto-merge-on api 12",
                      f"launchctl bsexec 1 {checkout} auto-merge-on", f"launchctl asuser 502 {checkout} auto-merge-on"],
                     said)                             # bug (2026-10-13): launchctl ran it unread
        self.allowed([f"launchctl asuser 502 {checkout} ack api 12"])
        self.refused([f'C={checkout}; C=/bin/true nohup; "$C" auto-merge-on',
                      f'C={checkout}; C=/bin/true launchctl asuser 502; "$C" auto-merge-on'],
                     said)                             # C=… before a command sets C for it only
        self.refused([f'C={checkout}; nohup export C=/bin/true; "$C" auto-merge-on',
                      f'C={checkout}; launchctl asuser 502 export C=/bin/true; "$C" auto-merge-on'],
                     said)                             # export in a child sets nothing here

    def test_the_limits_carry_the_words_only_when_given(self):
        self.assertEqual(api.limits([self.work], ctl_words=("ack", "report"))["ctl_words"], ["ack", "report"])
        self.assertNotIn("ctl_words", api.limits([self.work]), "the session on a ticket runs every word")


if __name__ == "__main__":
    unittest.main()
