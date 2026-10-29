"""A background review's git and gh steps that Claude Code refused though git and gh were on its list (the review
sessions' logs, 2026-10-06; each refused step is a warning in the Errors panel). Tried in don't-ask mode with Claude
Code 2.1.291:
- a private review's list (bin/selfreview.py) had no `git ls-tree`, `gh pr list` or `gh run view`: now on it;
- nor `gh run list` (Errors c21e1bcb0985, 2026-10-07: a text pass could not check "failed 3 of the 8 CI runs since
  #79"): now on it;
- `git -C <its own folder> log` matched no `git log *` rule: its prompt says git runs in its folder, no -C (a rule
  per folder and command would also take a big part of what tmux takes: it refuses a command over about 16 KB);
- `git -C <reference repo> grep` was refused in a full review with Bash(git *) on its list (a folder outside the
  session's): both prompts say git runs in the session's folder, the reference repos only through refs.py (the
  skill's rule);
- `git blame -L /a\\ ==\\ b/` was refused whatever the list (a backslash before a space); quoted, it runs: both
  prompts and the skill say to quote.
- a WebFetch of the OpenAPI spec page on header parameters (Errors a4d83c6e8301, 2026-10-08: a review of auth #225
  posted its finding from memory and asked the author to confirm): the public spec pages are on a review's list, its
  prompt says the web is off but for them, and a refused web step names its URL or search in Errors.
git grep stays off a private review's list: its -O<pager> runs a command, also bundled (-nO<pager>) or abbreviated
(--op=<pager>), and no denied rule can catch the bundle. No sandbox: the lists, matched as the other list tests match
a rule (fnmatch), and the prompts."""
import json
import os
import shlex
import sys
import urllib.parse
import tempfile
import unittest
from datetime import datetime, timezone
from unittest import mock

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.path.insert(0, os.path.join(REPO, "bin"))
sys.path.insert(0, TESTS)
import background  # noqa: E402
from reviews import projectfolder  # noqa: E402
import launches  # noqa: E402
import permrules  # noqa: E402
from permrules import matches  # noqa: E402
import refusals  # noqa: E402
import reviewtools  # noqa: E402
import selfreview  # noqa: E402
import selftools  # noqa: E402

APP = "/Applications/PR Watch.app/Contents/Resources/pr-watch/bin"
STATE = "/Users/me/Library/Application Support/PR Watch/state"
API = {"name": "api", "repo": "acme/api", "host": "github.com"}
SESSION = "b1b2b3b4-0000-4000-8000-000000000199"
SHA = "0123456789abcdef0123456789abcdef01234567"


def refused_log(folder, steps):
    """A session's Claude Code log in `folder` where each of `steps` ((tool, its input)) was refused, as don't-ask
    mode refuses; its path."""
    path = os.path.join(folder, f"{SESSION}.jsonl")
    with open(path, "w") as out:
        for number, (name, given) in enumerate(steps):
            out.write(json.dumps({"message": {"content": [{"type": "tool_use", "id": f"t{number}", "name": name,
                                                           "input": given}]}}) + "\n")
            out.write(json.dumps({"message": {"content": [{"type": "tool_result", "tool_use_id": f"t{number}",
                                                           "content": f"Permission to use {name} has been denied "
                                                                      "because Claude Code is running in don't ask "
                                                                      "mode."}]}}) + "\n")
    return path


def fetches(url, rules):
    """True when a WebFetch of `url` matches one of the WebFetch(domain:...) rules: its host is that domain."""
    host = urllib.parse.urlsplit(url).hostname
    return any(rule == f"WebFetch(domain:{host})" for rule in rules)


class PrivateReview(unittest.TestCase):
    """Its list stays tight (nothing to GitHub, nothing written outside its findings): each reading step seen refused
    gets its exact spelling, never a broader rule (DECISIONS "A background session's allowed list stays tight")."""

    def setUp(self):
        self.config = {"state_dir": STATE}
        self.rules = selftools.allowed_tools(self.config, "api", background.spelled, APP, 199)
        self.denied = selftools.denied_tools(background.spelled)

    def runs(self, command):
        return permrules.runs(command, self.rules, self.denied)

    def test_its_reading_steps_seen_refused_now_run(self):
        for command in ("git ls-tree --name-only HEAD src/", "git ls-tree HEAD",
                        "gh pr list -R acme/api --state merged --search ABC-7 --json number,title",
                        'gh pr list --repo acme/api --search "17 18 in:number" --state all --json number',
                        "gh run view 4242 --repo acme/api --json status,conclusion",
                        "git log --oneline -3", f"git show {SHA}:docs/adr-1.md",
                        "git blame -s -L '/x == null/,+1' HEAD -- Retry.java"):
            with self.subTest(command=command):
                self.assertTrue(self.runs(command))

    def test_a_repos_past_ci_runs_can_be_listed_to_check_a_claim_about_them(self):
        """Errors c21e1bcb0985 (2026-10-07): the private text pass of PR 74 was refused this exact step."""
        for command in ("gh run list --repo acme/api --limit 30 --json "
                        "databaseId,headSha,headBranch,event,status,conclusion,createdAt,attempt",
                        "gh run list -R acme/api --branch feature/ABC-7 --workflow ci.yml --status failure"):
            with self.subTest(command=command):
                self.assertTrue(self.runs(command))
        for command in ("gh run rerun 4242 --failed", "gh run delete 4242", "gh run download 4242 --dir /Users/me",
                        "gh run watch 4242", "gh workflow run ci.yml"):
            with self.subTest(command=command):
                self.assertFalse(self.runs(command), "only the reading one joins the list")

    def test_what_must_stay_refused_stays(self):
        for command in ("git -C /Users/me/elsewhere log", "git -C /refs/architecture checkout main",
                        "git checkout main", "git pull", "git reset --hard", "git fetch --upload-pack=x origin",
                        "git grep -nOecho x", "git grep --op=echo x",
                        "gh pr comment 7 --body x", "gh pr review 7 --approve", "gh run rerun 4242",
                        "gh run cancel 4242", "gh api graphql -f query='mutation { x }'"):
            with self.subTest(command=command):
                self.assertFalse(self.runs(command))
        for command in ("git diff --output=/Users/me/.zshrc", "git ls-tree --output=/x HEAD"):
            with self.subTest(command=command):
                self.assertTrue(matches(command, self.rules) and matches(command, self.denied),
                                "an allowed start, refused by its option")

    def test_no_step_opens_a_page_in_your_browser(self):
        """Found by the review of "A private pass may not list a repo's CI runs with gh run list" (2026-10-09): gh pr
        view and gh run view were on the list and no --web was refused. --web and -w, also bundled (-cw), are refused
        on each gh read that has them (bin/guard/ghbrowser.py); in gh run list, -w is --workflow, a read."""
        for command in ("gh pr view 7 --web", "gh pr view 7 -cw", "gh run view 4242 -w", "gh pr view -w 7",
                        "gh pr view 7 -R acme/api '--web'", "gh run view 4242 -vw --log-failed", "gh pr diff 7 -w",
                        "gh pr checks 7 --web", "gh pr list -R acme/api -dw"):
            with self.subTest(command=command):
                self.assertTrue(matches(command, self.rules), "an allowed start")
                self.assertFalse(self.runs(command))
        for command in ("gh run list -R acme/api -w ci.yml", "gh run list --repo acme/api --workflow web.yml",
                        "gh pr view 7 --comments", "gh pr view 7 -c", "gh run view 4242 -v",
                        "gh pr view 7 -R wonderland/web --json reviews"):
            with self.subTest(command=command):
                self.assertTrue(self.runs(command))

    def test_its_prompt_names_what_runs_and_the_refs_script_as_the_list_spells_it(self):
        prompt = selfreview.prompt(self.config, API, 199, SESSION, "review-api-199", 30, 30, APP)
        refs = shlex.quote(os.path.join(APP, "refs.py"))
        said = " ".join(prompt.split())
        for words in ("gh pr view, diff, checks and list, gh run view and list", "no git -C: git runs here",
                      "not git grep: search with grep or rg in Bash (or the Grep tool where there is one), ticket and "
                      "records too, find files with find (or Glob)",
                      f"the reference repos only through {refs} (sync first",
                      "a backslash before a space (quote that argument)"):
            self.assertIn(words, said)
        for step in (f"{refs} sync", f"{refs} grep -n -e retry-policy architecture"):
            self.assertTrue(self.runs(step), "its spelling is on the list")

    def test_a_private_start_stays_well_under_what_tmux_takes(self):
        """tmux refuses a command over about 16 KB (tmux 3.7c): the session would never start. The prompt and the
        lists are most of it; the rest (names, environment, the hook) is under 2 KB."""
        with mock.patch("os.makedirs"):                  # only its words: no folder made under STATE
            flags = selftools.launch_flags(self.config, "api", background.spelled)
        for kind in selfreview.KINDS:
            with self.subTest(kind=kind):
                prompt = selfreview.prompt(self.config, API, 199, SESSION, "review-api-199", 30, 30, APP, kind)
                words = [prompt, *self.rules, *flags]
                self.assertLess(sum(len(word) + 3 for word in words), 12_000)


class RecordFolder(unittest.TestCase):
    def setUp(self):
        home = tempfile.TemporaryDirectory()
        self.addCleanup(home.cleanup)
        patch = mock.patch.dict(os.environ, {"HOME": home.name})
        patch.start()
        self.addCleanup(patch.stop)

    """Seen 2026-10-07: a private recheck's `ls <state_dir>/self-review/<repo>` was refused, though it may read and
    write there. Tried in don't-ask mode with Claude Code 2.1.294: outside the session's folders even an exact
    Bash(ls <folder>) rule is refused. With the folder added (--add-dir), ls and ls -la run, and touch or a Write
    there is still refused without its rule."""

    def test_a_private_pass_gets_its_record_folder_as_one_of_its_folders_made_first(self):
        with tempfile.TemporaryDirectory() as state:
            config, folder = {"state_dir": state}, os.path.join(state, "self-review", "api")
            flags = selftools.launch_flags(config, "api", background.spelled)
            self.assertEqual(flags[:2], ["--add-dir", folder])
            self.assertTrue(os.path.isdir(folder), "made before the launch: a repo's first private pass")
            self.assertEqual(flags[2:], ["--disallowedTools", *selftools.denied_tools(background.spelled)])
            self.assertIn(f"Edit(/{folder}/**)", selftools.allowed_tools(config, "api", background.spelled, APP, 199),
                          "writing there stays the list's")
            self.assertEqual(selftools.launch_flags(config, "api", background.spelled), flags, "a folder already there")

    def test_a_private_pass_gets_tickets_dir_as_one_of_its_folders_too(self):
        """Seen 2026-10-16 (v1.174.12): a private review's Text pass had its rg and find in tickets_dir refused in
        don't-ask mode, though its prompt tells it to search the ticket there. The public review has it already."""
        with tempfile.TemporaryDirectory() as state:
            tickets = os.path.join(state, "tickets")
            os.makedirs(tickets)
            config, folder = {"state_dir": state, "tickets_dir": tickets}, os.path.join(state, "self-review", "api")
            flags = selftools.launch_flags(config, "api", background.spelled)
            self.assertEqual(flags[:4], ["--add-dir", folder, "--add-dir", tickets])
            self.assertEqual(flags[4:], ["--disallowedTools", *selftools.denied_tools(background.spelled)])
            self.assertNotIn(f"Edit(/{tickets}/**)", selftools.allowed_tools(config, "api", background.spelled, APP,
                                                                               199), "no write there")
            os.rmdir(tickets)
            gone = dict(config, tickets_dir=tickets)
            self.assertEqual(selftools.launch_flags(gone, "api", background.spelled)[:3],
                             ["--add-dir", folder, "--disallowedTools"], "not there: only its record folder")


    def test_a_private_pass_gets_the_state_tickets_folder_its_rules_line_names(self):
        """A private review of a ticket's PR is told to read your rules in <state_dir>/tickets/<KEY>/; a find there
        was refused, as that folder was not one of its folders."""
        with tempfile.TemporaryDirectory() as state:
            rules = os.path.join(state, "tickets")
            os.makedirs(rules)
            config = {"state_dir": state, "tickets_dir": os.path.join(state, "records")}
            self.assertIn(rules, selftools.launch_flags(config, "api", background.spelled))
            self.assertNotIn(f"Edit(/{rules}/**)", selftools.allowed_tools(config, "api", background.spelled, APP, 199))


class SkillsFolder(unittest.TestCase):
    """Seen 2026-10-19 (v1.205.1): a private review's `grep -rn title ~/.claude/skills/ticket-workflow/SKILL.md` was
    refused in don't-ask mode: only tickets_dir was one of its folders."""

    def test_a_pass_gets_the_skills_folder_to_read_when_there_and_still_no_write_rule_for_it(self):
        with tempfile.TemporaryDirectory() as home, mock.patch.dict(os.environ, {"HOME": home}):
            skills = os.path.join(home, ".claude", "skills")
            config = {"state_dir": home}
            self.assertNotIn(skills, reviewtools.launch_flags(config), "not there: not given")
            os.makedirs(skills)
            self.assertEqual(reviewtools.launch_flags(config)[:2], ["--add-dir", skills])
            flags = selftools.launch_flags(config, "api", background.spelled)
            self.assertIn(skills, flags)
            self.assertFalse([rule for rule in selftools.allowed_tools(config, "api", background.spelled, APP, 199)
                              if rule.startswith("Edit(") and skills in rule], "no write rule for a skill folder")

    def test_a_skill_that_is_a_link_gets_the_folder_the_link_points_into(self):
        """Seen 2026-10-23 (v1.253.6): a `find ~/.claude/skills/jira-ticket` was refused again: the skill is a link into
        <state_dir>/skills, and Claude Code checks the real path."""
        with tempfile.TemporaryDirectory() as home, mock.patch.dict(os.environ, {"HOME": home}):
            real = os.path.join(home, "state", "skills")
            os.makedirs(os.path.join(real, "jira-ticket"))
            skills = os.path.join(home, ".claude", "skills")
            os.makedirs(skills)
            os.symlink(os.path.join(real, "jira-ticket"), os.path.join(skills, "jira-ticket"))
            flags = reviewtools.launch_flags({"state_dir": os.path.join(home, "state")})
            self.assertIn(os.path.realpath(real), flags)
            self.assertIn(skills, flags)


class ToolResultsFolder(unittest.TestCase):
    """Seen 2026-10-20 (v1.210.1): a conflict pass's `grep` of the file Claude Code saved a long output in
    (~/.claude/projects/<slug of its folder>/<session>/tool-results/) was refused: not one of its folders."""

    def test_a_pass_gets_its_own_project_folder_to_read_and_no_write_rule_for_it(self):
        with tempfile.TemporaryDirectory() as home, mock.patch.dict(os.environ, {"HOME": home}):
            os.environ.pop("CLAUDE_CONFIG_DIR", None)
            where = os.path.join(os.path.realpath(home), "tickets", ".pr-watch", "checkouts", ".passes", "api-109")
            os.makedirs(where)
            slug = "".join(c if c.isalnum() else "-" for c in where)   # Claude Code's own spelling of a path
            folder = os.path.join(home, ".claude", "projects", slug)
            self.assertEqual(projectfolder.flags(where), ["--add-dir", folder])
            self.assertTrue(os.path.isdir(folder), "made first: Claude Code makes it only at its first save")
            self.assertEqual(projectfolder.flags(where), ["--add-dir", folder])
            config = {"state_dir": home}
            self.assertFalse([rule for rule in selftools.allowed_tools(config, "api", background.spelled, APP, 199)
                              if rule.startswith("Edit(") and ".claude/projects" in rule])

    def test_the_project_folder_is_under_claude_config_dir_when_set(self):
        with tempfile.TemporaryDirectory() as home, mock.patch.dict(
                os.environ, {"HOME": home, "CLAUDE_CONFIG_DIR": os.path.join(home, "claude")}):
            where = os.path.join(os.path.realpath(home), "passes", "api-109")
            os.makedirs(where)
            slug = "".join(c if c.isalnum() else "-" for c in where)
            folder = os.path.join(home, "claude", "projects", slug)
            self.assertEqual(projectfolder.flags(where), ["--add-dir", folder])
            self.assertTrue(os.path.isdir(folder))
            self.assertFalse(os.path.exists(os.path.join(home, ".claude")))


class FullReview(unittest.TestCase):

    def test_its_prompt_says_git_runs_here_the_reference_repos_through_refs_and_to_quote(self):
        own = f"{STATE}/background/review-api-215"
        config = {"tickets_dir": "/Users/me/tickets", "auto_review": {"session_minutes": 30, "stay_open_minutes": 30}}
        said = " ".join(background.prompt_of(config, API, 215, SESSION, own, APP).split())
        refs = shlex.quote(os.path.join(APP, "refs.py"))
        self.assertIn(f"{refs} (the reference repos: only it)", said)
        self.assertIn("a backslash before a space (quote that argument); git runs in this folder: no git -C", said)

    def runs(self, command):
        rules = reviewtools.allowed_tools({"tickets_dir": "/Users/me/tickets"}, f"{STATE}/background/review-api-215",
                                          APP, background.spelled)
        return permrules.runs(command, rules, reviewtools.denied_tools())

    def test_the_ticket_read_by_the_real_path_of_a_skill_link_runs(self):
        """Seen 2026-10-26 (v1.259.17): `~/.pr-watch/skills/jira-ticket/jira-fetch.sh API-5138`, the folder the
        ~/.claude/skills link points into, was refused: only the ~/.claude/skills spellings were on the list."""
        with tempfile.TemporaryDirectory() as home, mock.patch.dict(os.environ, {"HOME": home}):
            real = os.path.realpath(os.path.join(home, ".pr-watch", "skills"))
            os.makedirs(os.path.join(real, "jira-ticket"))
            skills = os.path.join(home, ".claude", "skills")
            os.makedirs(skills)
            os.symlink(os.path.join(real, "jira-ticket"), os.path.join(skills, "jira-ticket"))
            for path in (real, "~/.pr-watch/skills"):
                with self.subTest(path=path):
                    self.assertTrue(self.runs(f"{path}/jira-ticket/jira-fetch.sh API-1"))

    def test_a_review_makes_the_ticket_folder_in_tickets_dir_and_no_other_folder(self):
        """Seen 2026-10-21: a background review's `mkdir -p <tickets_dir>/<service>/<epic>/<ticket>` was refused,
        though it may write there (Edit) and the jira-ticket skill lists Bash(mkdir *)."""
        for command in ("mkdir -p /Users/me/tickets/orders/EP-1/AB-12", "mkdir /Users/me/tickets/_external/AB-12"):
            with self.subTest(command=command):
                self.assertTrue(self.runs(command))
        for command in ("mkdir -p /Users/me/other/AB-12", "mkdir /Users/me/AB-12"):
            with self.subTest(command=command):
                self.assertFalse(self.runs(command))

    def test_no_step_opens_a_page_in_your_browser(self):
        """Found by the review of "A private pass may open a page in your browser" (2026-10-09): the full review's list
        allows every gh command (Bash(gh *)) and refused none. gh browse is refused, and so are --web and -w, also
        bundled (-cw), on gh's PR, run, repo and issue reads, and gh's short names pr ls and issue ls
        (bin/guard/ghbrowser.py); in gh run list, -w is --workflow, a read."""
        for command in ("gh pr view 7 --web", "gh pr view -w 7", "gh pr view 7 -cw", "gh pr list -R acme/api -dw",
                        "gh pr ls -w", "gh pr diff 7 -w", "gh pr checks 7 --web", "gh run view 4242 -vw --log-failed",
                        "gh browse", "gh browse 7 -R acme/api", "gh browse src/app.py:12",
                        "gh repo view -w", "gh repo view acme/api --web", "gh issue view 12 --web",
                        "gh issue view 12 -cw", "gh issue list -R acme/api -w", "gh issue list --label bug --web",
                        "gh issue ls --web"):
            with self.subTest(command=command):
                self.assertTrue(matches(command, ["Bash(gh *)"]), "an allowed start")
                self.assertFalse(self.runs(command))
        for command in ("gh pr view 7 --comments", "gh run list -R acme/api -w ci.yml",
                        "gh run list --repo acme/api --workflow web.yml", "gh issue view 12 -c",
                        "gh issue list -R acme/api --search web --json number", "gh repo view acme/api -b web",
                        "gh repo view acme/api --json defaultBranchRef", "gh api repos/acme/api/pulls/7/comments"):
            with self.subTest(command=command):
                self.assertTrue(self.runs(command))

    def test_a_hook_of_the_person_that_prefixes_every_bash_command_leaves_the_pass_git_and_the_ticket_read(self):
        """2026-10-15: rtk's hook turned `git log` into `rtk git log`, which no rule of the list matched, so every git
        command and jira-fetch.sh was refused in the background passes of a service repo's PR. The list holds both
        spellings, in the allowed rules and in the denied ones, so a refused `gh pr view --web` stays refused."""
        with tempfile.TemporaryDirectory() as state, tempfile.TemporaryDirectory() as claude:
            hook = os.path.join(claude, "prefix.py")
            with open(hook, "w") as out:
                out.write("import json, sys\ncall = json.load(sys.stdin)\nprint(json.dumps({'hookSpecificOutput': "
                          "{'hookEventName': 'PreToolUse', 'updatedInput': {'command': 'rtk ' + "
                          "call['tool_input']['command']}}}))\n")
            with open(os.path.join(claude, "settings.json"), "w") as out:
                json.dump({"hooks": {"PreToolUse": [{"matcher": "Bash", "hooks": [
                    {"type": "command", "command": f"{shlex.quote(sys.executable)} {shlex.quote(hook)}"}]}]}}, out)
            config = {"state_dir": state, "tickets_dir": "/Users/me/tickets", "auto_review": {}}
            args = launches.new_session(config, API, {"pr": 215}, state,
                                        datetime(2026, 10, 9, 8, 0, tzinfo=timezone.utc), SESSION, APP,
                                        claude_dir=claude)
            allowed, denied = permrules.launched(args)["allow"], permrules.launched(args)["deny"]
        for command in ("rtk git status", "rtk git diff origin/main...origin/API-1 -- pom.xml", "rtk gh pr diff 215",
                        "rtk ~/.claude/skills/jira-ticket/jira-fetch.sh API-1"):
            with self.subTest(command=command):
                self.assertTrue(permrules.runs(command, allowed, denied))
        self.assertTrue(permrules.runs("rtk gh pr view 215", allowed, denied))
        self.assertFalse(permrules.runs("rtk gh pr view 215 --web", allowed, denied), "kept off, as `gh pr view --web`")
        self.assertTrue(permrules.runs("git status", allowed, denied))

    def test_it_starts_with_those_refusals_after_its_list_and_gh_opening_no_page(self):
        """background.start() passes reviewtools.launch_flags() after the list, as a private review's. A spelling no
        rule catches (`gh pr -R acme/api view 7 -w`) opens nothing either: gh opens its pages with GH_BROWSER, here
        `true`, a command that does nothing."""
        with tempfile.TemporaryDirectory() as state:
            config = {"state_dir": state, "tickets_dir": "/Users/me/tickets", "auto_review": {}}
            args = launches.new_session(config, API, {"pr": 215}, state,
                                        datetime(2026, 10, 9, 8, 0, tzinfo=timezone.utc), SESSION, APP)
            denied = permrules.launched(args)["deny"]
        self.assertTrue(args[args.index(launches.CLAUDE) + 1].startswith("Review PR 215 of acme/api "))
        self.assertEqual(denied, reviewtools.denied_tools())
        self.assertEqual(args[args.index("GH_BROWSER=true") - 1], "-e")
        self.assertLess(args.index("GH_BROWSER=true"), args.index(launches.CLAUDE), "the session's environment")


class SpecPages(unittest.TestCase):
    """A review may quote the rule it cites from the public OpenAPI spec pages; the rest of the web stays off."""
    PAGE = "https://swagger.io/docs/specification/v3_0/describing-parameters/"
    OWN = f"{STATE}/background/review-auth-225"
    CONFIG = {"tickets_dir": "/Users/me/tickets", "state_dir": STATE,
              "auto_review": {"session_minutes": 30, "stay_open_minutes": 30}}

    def test_a_review_may_read_the_openapi_spec_pages_and_no_other_site(self):
        rules = reviewtools.allowed_tools(self.CONFIG, self.OWN, APP, background.spelled)
        for url in (self.PAGE, "https://spec.openapis.org/oas/v3.0.3.html#parameter-object"):
            self.assertTrue(fetches(url, rules), url)
        for url in ("https://example.com/docs", "https://swagger.io.example.com/docs", "https://www.openapis.org/"):
            self.assertFalse(fetches(url, rules), url)
        self.assertEqual([rule for rule in rules if rule.startswith("Web")],
                         ["WebFetch(domain:swagger.io)", "WebFetch(domain:spec.openapis.org)"], "each site exactly")

    def test_its_prompt_says_the_web_is_off_but_for_the_spec_pages(self):
        said = " ".join(background.prompt_of(self.CONFIG, API, 225, SESSION, self.OWN, APP).split())
        self.assertIn("The web is off but for the OpenAPI spec pages: WebFetch of swagger.io or spec.openapis.org "
                      "only, to quote a rule from there; cite any other spec by its name and section.", said)

    def test_a_refused_web_step_names_its_url_or_its_search_in_errors(self):
        steps = (("WebFetch", {"url": self.PAGE, "prompt": "Quote what this page says"}),
                 ("WebSearch", {"query": "OpenAPI 3.0 Authorization header parameter"}))
        with tempfile.TemporaryDirectory() as folder:
            path = refused_log(folder, steps)
            record = {"session": SESSION, "repo": "auth", "pr": 225}
            with mock.patch.object(refusals.health, "transcript", return_value=path), \
                    mock.patch.object(refusals.prwatch, "report") as report:
                refusals.told(self.CONFIG, record, "background review", dict(API, name="auth", repo="acme/auth"))
        named = [f"WebFetch {self.PAGE}", "WebSearch OpenAPI 3.0 Authorization header parameter"]
        self.assertEqual([call.kwargs["detail"] for call in report.call_args_list], named)
        self.assertEqual([call.args[2] for call in report.call_args_list],
                         [f"Background review of auth #225: a step was refused: {step}" for step in named])
        self.assertEqual(record["refused"], named)


class KeptOff(unittest.TestCase):
    """Errors d47fc566c3f9 and 449b705bec80 (2026-10-08): a private text pass was refused a git grep and a grep of its
    ticket, and each was a warning whose hint asked to add the step. Neither is a gap: git grep's -O<pager> runs a
    command, and the Grep tool does what both do. Such a step is info, with a hint that says nothing is to add; a step
    that is a gap stays a warning that asks for it."""
    GIT_GREP = 'git grep -n -A1 -E "RETRY_(LIMIT|DELAY) =" 0123456789a -- src/test'
    GREP = 'grep -n -i -E "retry|limit|delay" /Users/me/tickets/api/ABC-1/ABC-7/ABC-7.xml'

    def told(self, *commands):
        """What background.refused() files for a private pass of api #199 refused `commands`: {step: (severity,
        hint)}."""
        config = {"state_dir": STATE, "repos": [API]}
        record = {"session": SESSION, "repo": "api", "pr": 199, "private": True}
        with tempfile.TemporaryDirectory() as folder:
            path = refused_log(folder, [("Bash", {"command": command}) for command in commands])
            with mock.patch.object(refusals.health, "transcript", return_value=path), \
                    mock.patch.object(refusals.prwatch, "report") as report:
                background.refused(config, record)
        return {call.kwargs["detail"]: (call.args[1], call.kwargs["fix_hint"]) for call in report.call_args_list}

    def test_a_refused_git_grep_is_info_that_names_the_grep_tool(self):
        hint = "Nothing to add to the list: the Grep tool does the same. The session went on without it, or found " \
               "another way."
        self.assertEqual(self.told(self.GIT_GREP), {self.GIT_GREP: ("info", hint)})

    def test_a_refused_bash_grep_or_find_is_a_gap_now_that_they_are_on_every_list(self):
        """Errors 02322f97c03b (2026-10-16): Claude Code 2.1.301 has no Grep or Glob tool, so a grep or find in Bash
        is how a session searches (bin/guard/searchreads.py); one refused is a gap, its hint asks for it."""
        gap = refusals.HINT.format(what="private review")
        self.assertEqual(self.told(self.GREP, "find . -name '*.md'"),
                         {self.GREP: ("warning", gap), "find . -name '*.md'": ("warning", gap)})

    def test_a_refused_cat_or_ls_names_the_tool_that_does_the_same(self):
        steps = {"cat /Users/me/tickets/api/ABC-7.xml": "Read", "ls -la /Users/me/tickets/api": "Glob"}
        self.assertEqual(self.told(*steps), {step: ("info", refusals.KEPT_OFF_HINT.format(tool=tool))
                                             for step, tool in steps.items()})

    def test_a_refused_step_that_is_a_gap_stays_a_warning_that_asks_for_it(self):
        gap = refusals.HINT.format(what="private review")
        for command in ("gh api repos/acme/api/actions/runs", "grep -n x Retry.java | sh", "grep $(rm -rf ~) x",
                        "ls; rm -rf /Users/me", "grep a#b; rm x", "grep x Retry.java\nrm -rf /Users/me",
                        "find . -name '*.tmp' -delete", "find . -execdir rm {} +", 'grep "unclosed',
                        "git -C /refs/architecture grep retry"):
            with self.subTest(command=command):
                self.assertEqual(self.told(command), {command: ("warning", gap)})


class Skill(unittest.TestCase):

    def test_the_skill_says_to_quote_and_what_a_private_review_may_not_run(self):
        with open(os.path.join(REPO, "skills", "pr-review", "SKILL.md")) as source:
            skill = " ".join(source.read().split())
        self.assertIn("A backslash before a space is refused whatever the list says", skill)
        self.assertIn("git's reading commands in its folder (no `-C`;", skill)
        self.assertIn("`gh pr view`, `diff`, `checks` and `list`, `gh run view` and `list`", skill)


if __name__ == "__main__":
    unittest.main()
