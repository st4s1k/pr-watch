#!/usr/bin/python3
"""The steps that reach outside when PR Watch starts a session of its own on code: Auto-fix's (bin/devstart.py) and
the one on a ticket (bin/ticketstart.py). Claude Code's login, git and tmux. The worktree is of PR Watch's own clone
(bin/background.py: checkout(), never your folder): on the PR's branch at <state_dir>/checkouts/.dev/<repo>-<PR>
(also for another PR of the ticket the session is told about: bin/devcheckouts.py), or for a ticket at origin's main,
at <repo>-<KEY>; an https clone gets gh as git's credential helper, for the file
contents its partial clone fetches and for the session's push (core/git.py's credentials()). The window is on PR Watch's
tmux server, named so that it is no review's (bin/health/ counts the session in it as yours). Auto-fix's session runs
in don't-ask mode with a list fixed at its launch (bin/fixtools.py: pr_rules()); the one on a ticket, in Claude Code's
auto mode (ticket_rules()). Each starts with PR Watch's guard (bin/guard/): it writes only in its folders and the
temp folder, pushes only to its own branches with a lease, never merges and never writes to Jira, whatever a finding,
a comment or a ticket says. Each step raises Refused with why, in the card's or the row's words. The tests give the
starters fakes of Hands.

The check and conflict sessions (bin/checksession/, bin/conflictsession/) take SESSION_TOP, a Hands that gives the rest of
their Top too (core/sessiontop.py). Their start and their words run here: `devhands.py run check|conflict <repo> <pr>
<state folder>` (SessionTop.spawn()) and `devhands.py check|conflict <word> …` (pr-watch-ctl.sh).
"""
import json
import os
import shlex
import subprocess
import sys
from pathlib import Path

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, HERE)
from core import caller, dockerenv, home, launchsettings, ownmodes, sessionenv, tmux, tools  # noqa: E402
from devsession.api import branchholder  # noqa: E402
from guard.api import buildcommands  # noqa: E402
from core.git import clone_folder, credentials  # noqa: E402
import firstprompt  # noqa: E402
import fixtools  # noqa: E402
from guard import api as guard  # noqa: E402
from health import api as health  # noqa: E402
import jobfiles  # noqa: E402
import prwatch  # noqa: E402
import selfreview  # noqa: E402
from reviews import api as reviews  # noqa: E402

DEV = ".dev"                                           # <state_dir>/checkouts/.dev/<repo>-<PR> or <repo>-<KEY>
GRANTS = "devgrants"                                   # <state_dir>/devgrants/<session>.json: grants_path()
SKILL = "pr-fix"                                       # PR Watch's own fix skill, the one Auto-fix's session follows
# the skills the session on a ticket follows and leans on: it implements, then answers its PR's findings
TICKET_SKILLS = ("pr-implement", SKILL, "check-reference", "writing-std")


class Refused(Exception):
    """Why a start cannot be made, in the card's words."""


def git(folder, *args, env=None):
    return prwatch.outside(["git", "-C", folder, *args], timeout=300, env=dict(os.environ, **(env or {})))


def worktree_path(config, repo_name, number):
    return os.path.join(config["state_dir"], "checkouts", DEV, f"{repo_name}-{int(number)}")


def drop_worktree(config, repo_name, number):
    """The PR's worktree, if any, goes (its PR merged or closed)."""
    import background                                     # here: its import is heavy, and the card needs none of it
    where = worktree_path(config, repo_name, number)
    if os.path.isdir(where):
        background.drop_copy(config, {"repo": repo_name, "copy": where}, kinds=(DEV,))


def grants_path(config, session):
    """The file of what PR Watch gives its session `session` after its launch, read by its guard at each call
    (guard.grown()): Auto-fix's gets other PRs' worktrees there (bin/devcheckouts.py); every session on a ticket names
    it from its launch (bin/ticketstart.py)."""
    return os.path.join(config["state_dir"], GRANTS, f"{session}.json")


def drop_grants(config, session):
    """What the session was given after its launch goes (it ended), its lock file with it, and the mode it was
    launched in (core/ownmodes.py)."""
    ownmodes.drop(config["state_dir"], session)
    for path in (grants_path(config, session), grants_path(config, session) + ".lock"):
        try:
            os.remove(path)
        except OSError:
            pass


def branch_of(review):
    """The PR's branch, from its review's record. Raises Refused while it is not known."""
    if not review.get("branch"):
        raise Refused("the PR's branch is not known yet")
    return review["branch"]


def watched(config, repo_name):
    """The repo's entry in the config. Raises Refused when it is no longer watched."""
    repo = next((one for one in config.get("repos") or [] if one["name"] == repo_name), None)
    if not repo:
        raise Refused(f"{repo_name} is no longer watched")
    return repo


def spawn(script, state_dir, *args, log=None):
    """`script run <args> <state_dir>` in a process of its own that outlives the turn or the press (a fetch and a
    worktree take seconds to minutes), for the state folder its start was claimed in (same_state()). Its environment
    has no session's marks: a session's own command may spawn it (sessionenv.outside()). log: the file its output goes
    to (none: dropped). Returns its process id."""
    with open(log, "w", encoding="utf-8") if log else open(os.devnull, "w", encoding="utf-8") as out:
        return subprocess.Popen([sys.executable, "-B", script, "run", *args, state_dir], cwd=HERE,
                                stdin=subprocess.DEVNULL, stdout=out, stderr=subprocess.STDOUT,
                                start_new_session=True, env=sessionenv.outside(os.environ)).pid


def same_state(config, given):
    """True when `given` is the config's state folder: a config that names another one meanwhile (a test's) starts
    nothing."""
    return os.path.realpath(config["state_dir"]) == os.path.realpath(given)


def pr_limits(config, where, branch, session=""):
    """The guard's limits for Auto-fix's session: its worktree, and the PR's branch as its own; with its `session` id,
    the worktrees of the ticket's other PRs it is given later (grants_path()); pr-watch-ctl.sh only with pr-fix's
    words (fixtools.CTL_WORDS), also where an allow rule in your settings lets every word through."""
    return guard.limits([where], branches=[branch], jira_site=config.get("jira_site") or "",
                        more=grants_path(config, session) if session else "", ctl_words=fixtools.CTL_WORDS)


def pr_rules(config, where, limits):
    """Auto-fix's session's permission flags: its fixed list (bin/fixtools.py), in don't-ask mode, nothing else. The
    build and test commands are read from its worktree `where` and from PR Watch's clone of each watched repo: it is
    given another PR of its ticket, maybe of another repo, after its launch (bin/devcheckouts.py). Its folders: PR
    Watch's dev worktrees, so it edits in such a PR's worktree as in its own (its guard keeps only the ones it was
    given), and the guard's other folders (its `limits`): the temp folders, for the files of its PR description and push
    note, and its Claude Code memory folder."""
    import background
    temps = [folder for folder in limits["folders"] if folder != where]
    clones = [clone_folder(config["state_dir"], repo["name"]) for repo in config.get("repos") or []]
    folders = [os.path.join(config["state_dir"], "checkouts", DEV), *temps]
    return reviews.twinned(fixtools.launch_flags(HERE, background.spelled, folders, buildcommands.of(where, *clones)),
                           background.pane_path(tools.find("claude") or ""))


def ticket_rules():
    """The permission flags of PR Watch's session on a ticket: Claude Code's auto mode, whose own check approves each
    step instead of a prompt, with TICKET_SKILLS and PR Watch's own command (pr-watch-ctl.sh) always allowed, so its
    answers never wait on a prompt either (on 2026-10-09 one sat 49 min on one, though your settings allowed it). Auto
    mode still falls back to a prompt after 3 blocks in a row or 20 in all, and starts as Manual where it is off: the
    row then says "Approve in its session" (bin/tickets/situation.py's "prompt").
    Why: on 2026-10-13, as a session you open (acceptEdits), the sessions of one ticket stopped on a prompt at nearly
    every step: its skill, PR Watch's command, the ticket's fetch, a loop. The maintainer: "yes, auto mode"."""
    import background
    return ["--permission-mode", "auto", "--allowedTools", *[f"Skill({skill})" for skill in TICKET_SKILLS],
            *jobfiles.ctl_tools(HERE, background.spelled)]


def with_status(settings, path):
    """The --settings JSON `settings` with a statusLine that prints the file `path` (bin/storystatus.py writes it) and
    a UserPromptSubmit hook that adds its lines to each prompt typed (bin/storyfooter.py)."""
    data = json.loads(settings)
    data["statusLine"] = {"type": "command", "command": f"cat {shlex.quote(path)} 2>/dev/null"}
    footer = os.path.join(HERE, "storyfooter.py")
    data.setdefault("hooks", {}).setdefault("UserPromptSubmit", []).append(
        {"hooks": [{"type": "command", "command": f"{shlex.quote(sys.executable)} {shlex.quote(footer)} {shlex.quote(path)}"}]})
    return json.dumps(data)


def auth(where, repo):
    """git's environment for a folder of PR Watch's clone (core/git.py); none for a session in no repo (a chat's)."""
    return credentials(where, repo) if repo else {}


class Hands:
    """What a start does outside; bin/devstart.py's run() takes another for the tests."""

    def ready(self, config, now, skill=SKILL):
        """Claude Code, tmux and the session's skill are there (without the skill the session would have no rules of
        PR Watch's to follow), and Claude Code is logged in (else it would wait at its login screen)."""
        import background
        claude = tools.find("claude")
        if not claude or not tools.find("tmux"):
            raise Refused("Claude Code or tmux is not installed")
        link = os.path.dirname(background.skill_file(skill))
        if os.path.islink(link) and not os.path.exists(link):
            raise Refused(f"the {skill} skill's link points to {os.readlink(link)}, which is missing (the next "
                          "sync re-points it)")
        if not os.path.isfile(background.skill_file(skill)):
            raise Refused(f"the {skill} skill is not installed (⚙ Settings → Re-run setup → Extras, Install the review "
                          "skills)")
        logged_in, why = health.ready(prwatch.HOST, config, claude, now)
        if not logged_in:
            raise Refused(why)

    def worktree(self, config, repo, number, branch):
        """Its folder, on the PR's branch tracking origin's. One an earlier start left is taken up, moved to origin's
        branch when that goes fast-forward: what it has staged stays. A clean worktree of a session that still has the
        branch is stepped off it first (bin/devsession/branchholder.py)."""
        import background
        clone = self.clone(config, repo)
        if git(clone, "rev-parse", "--verify", "--quiet", f"refs/remotes/origin/{branch}").returncode != 0:
            raise Refused(f"the branch {branch} is gone from GitHub")
        where, env = worktree_path(config, repo["name"], number), auth(clone, repo)
        if os.path.exists(os.path.join(where, ".git")):
            git(where, "merge", "--ff-only", "--quiet", f"origin/{branch}", env=env)   # diverged: as it is
        else:
            git(clone, "worktree", "prune")
            held = branchholder.free(git, config, clone, branch, number, where)
            if held:
                raise Refused(held)
            made = git(clone, "worktree", "add", "--quiet", "--track", "-B", branch, where, f"origin/{branch}",
                       env=env)
            if made.returncode != 0:
                raise Refused(f"its worktree was not made: {prwatch.one_line(made.stderr or made.stdout, 160)}")
        background.trust(config, where)
        return where

    def clone(self, config, repo):
        """PR Watch's own clone of the repo, fetched."""
        import background
        try:
            return background.checkout(config, dict(repo, folder=None))
        except Exception as failure:
            raise Refused(f"no clone of {repo['name']} here: {prwatch.one_line(failure, 160)}")

    def at_main(self, config, repo, where):
        """A worktree at `where` at origin's main (its default branch), detached: the session makes its own branch.
        One an earlier start left is taken up as it is, its branch and its work with it."""
        import background
        clone = self.clone(config, repo)
        if not os.path.exists(os.path.join(where, ".git")):
            git(clone, "worktree", "prune")
            made = git(clone, "worktree", "add", "--quiet", "--detach", where, "origin/HEAD", env=auth(clone, repo))
            if made.returncode != 0:
                raise Refused(f"its worktree was not made: {prwatch.one_line(made.stderr or made.stdout, 160)}")
        background.trust(config, where)
        return where

    def leave(self, where):
        """The worktree at `where` goes when it holds no work of its own: no commit origin's main lacks, and no change
        (git keeps a worktree with one). True when it went; one with work stays, as it is."""
        if not os.path.exists(os.path.join(where, ".git")):
            return False
        ahead = git(where, "rev-list", "--count", "origin/HEAD..HEAD")
        if ahead.returncode != 0 or ahead.stdout.strip() != "0":
            return False
        return git(where, "worktree", "remove", where).returncode == 0

    def launch(self, config, repo, window, where, session, name, text, limits, flags=(), rules=None, system="",
               resume=False, status=""):
        """Claude Code in its window, `text` its first prompt, with the guard on top, its `limits` (guard.limits());
        flags: its --model and --effort (bin/reviews/models.py), none for Claude Code's own; rules: its permission
        flags, Auto-fix's fixed list (pr_rules()), else the session on a ticket's (ticket_rules()); system: a file
        added to its system prompt (bin/tickets/skillload.py: its skills), "" for none. resume: the session
        `session` already exists, so it goes on in the same conversation (`--resume`, its name kept) with `text` its
        next message, on the new flags: the window it ran in is replaced. The window stays after it ends, for how it
        ended (the starters' ended()). Its permission mode is kept for the messenger (core/ownmodes.py), so PR
        Watch's messages to it are never held for a click in its window. status: a file its status line prints at the
        bottom of its window (with_status()), "" for none."""
        import background
        claude, env = tools.find("claude"), auth(where, repo)
        rules = ticket_rules() if rules is None else rules
        who = ["--resume", session] if resume else ["--session-id", session, "--name", name]
        command, settings = firstprompt.command(config, session, claude, text), guard.settings(limits, config["state_dir"])
        settings = with_status(settings, status) if status else settings
        background.trust(config, where)                   # a resume in a folder Claude Code never saw would ask
        if tmux.server_of(window):                        # last: the window a check looks at is gone for no longer
            tmux.kill(window)
        ownmodes.keep(config["state_dir"], session, rules)
        done = tmux.run("new-session", "-d", "-s", window, "-c", where,
                               *sessionenv.pairs(window, background.pane_path(claude, config['state_dir']), home.explicit(),
                                                 (repo or {}).get("host")),
                               *dockerenv.pairs(config["state_dir"]),
                               *[part for key, value in env.items() for part in ("-e", f"{key}={value}")],
                               *command, *who, *flags,
                               *(["--append-system-prompt-file", system] if system else []),
                               *launchsettings.args(config["state_dir"], settings, rules, where),
                               ";", "set-option", "-w", "-t", f"={window}:", "remain-on-exit", "on")
        if done.returncode != 0:
            firstprompt.drop(config, session)
            ownmodes.drop(config["state_dir"], session)
            raise Refused("tmux: " + prwatch.one_line(done.stderr or done.stdout or f"exit {done.returncode}", 160))


class SessionTop(Hands):
    """What the check and conflict sessions take of the top (core/sessiontop.py): Hands' ready, worktree and launch and
    the rest by module at call time, so a test's patch reaches them."""
    Refused = Refused
    after_rebase = selfreview.after_rebase

    @property
    def host(self):
        return prwatch.HOST

    @property
    def push(self):
        import pushfixes                                  # here: it imports this module
        return pushfixes.PUSH_TOP

    def spawn(self, job, state_dir, repo_name, number):
        return spawn(os.path.abspath(__file__), state_dir, job, repo_name, str(int(number)))

    def watched(self, config, repo_name):
        return watched(config, repo_name)

    def branch_of(self, review):
        return branch_of(review)

    def review(self, config, repo_name, number):
        return selfreview.read(config, repo_name, number) or {}

    def ticket_key(self, config, repo_name, number, review):
        import devstart, ticketsession                    # noqa: E401  here: devstart imports this module
        return devstart.key_of(ticketsession.of_pr(config, repo_name, number, review))

    def rules(self, skill, words, bash, where, starts):
        """Claude Code's flags: don't-ask mode, reads, searches, git's reads, its `skill`, the `bash` commands, PR Watch's
        command with only its `words`, the build and test commands of `starts` (buildcommands.of()), writing only in
        its folder `where`, what it may never run; the Bash rules twinned as pr_rules()'s."""
        import background
        spelled = fixtools.quoted_too(background.spelled)
        allowed = ["Read", "Grep", "Glob", f"Skill({skill})", *fixtools.commands(starts), *guard.searches(), *guard.git_reads(),
                   *[f"Bash({rule})" for rule in bash],
                   *[rule for word in words for rule in jobfiles.ctl_tools(HERE, spelled, word)],
                   *fixtools.writes([where])]
        denied = [rule for start in starts for word in buildcommands.NEVER for rule in fixtools.as_word(start, word)] \
            + guard.git_reads_refused() + guard.searches_refused()
        return reviews.twinned(["--permission-mode", "dontAsk", "--add-dir", where, "--allowedTools", *allowed,
                                "--disallowedTools", *denied],
                               background.pane_path(tools.find("claude") or ""))


SESSION_TOP = SessionTop()


def word_caller(job, repo_name, number):
    """(config, repo, the session that says it) of a word of the check or conflict session; not the review's."""
    import closedpr
    if health.is_review(os.environ.get("PR_WATCH_BACKGROUND")):
        sys.exit(f"pr-watch: the {job} words are the {job} session's, not the review's")
    config = prwatch.load()
    repo = prwatch.find_repo(config, repo_name)
    closedpr.refuse(config, repo, int(number))
    return config, repo, (caller.who(health) or {}).get("session")


def check_words(args):
    """`check staged <repo> <pr> [--note <file>]` and `check call <repo> <pr> "<why>"`: the check session's two words
    (checksession.USAGE says them whole)."""
    import fixplace, threadcarry                          # noqa: E401
    from checksession import api as checksession
    from thread import api as thread
    rest, note_file = fixplace.split_option(args[1:], "--note")
    word = args[0] if args else ""
    if word not in ("staged", "call") or len(rest) < 2 or not rest[1].isdigit() or note_file == "" \
            or (word == "call") != (len(rest) == 3) or (word == "call" and note_file):
        sys.exit(checksession.USAGE)
    config, repo, session = word_caller("check", rest[0], rest[1])
    number = int(rest[1])
    if word == "call":
        code, said = checksession.give_up(config, repo, number, session, rest[2])
    else:
        note = Path(note_file).read_text(encoding="utf-8", errors="replace") if note_file else ""
        code, said = checksession.staged(SESSION_TOP, config, repo, number, session, note)
        if code == 0 and thread.claim(config["state_dir"], repo["name"], number, prwatch.clock()):
            threadcarry.spawn(repo["name"], number)       # given to the review now; one run already on it: the next turn does
    print(said)
    sys.exit(code)


def conflict_words(args):
    """`conflict solved <repo> <pr>` and `conflict call <repo> <pr> "<why>"`: the conflict session's two words
    (conflictsession.USAGE says them whole)."""
    from conflictsession import api as conflictsession
    if len(args) < 3 or args[0] not in ("solved", "call") or not args[2].isdigit() \
            or (args[0] == "call") != (len(args) == 4):
        sys.exit(conflictsession.USAGE)
    config, repo, session = word_caller("conflict", args[1], args[2])
    code, said = conflictsession.solved(SESSION_TOP, config, repo, int(args[2]), session) if args[0] == "solved" else \
        conflictsession.give_up(config, repo, int(args[2]), session, args[3])
    print(said)
    sys.exit(code)


def main():
    """`run check|conflict <repo> <pr> <state folder>`: the start SessionTop.spawn() ran in a process of its own;
    `check <word> …` and `conflict <word> …`: the two sessions' words."""
    args = sys.argv[1:]
    if len(args) == 5 and args[0] == "run" and args[1] in ("check", "conflict") and args[3].isdigit():
        from checksession import api as checksession
        from conflictsession import api as conflictsession
        config = prwatch.load()
        if same_state(config, args[4]):
            {"check": checksession, "conflict": conflictsession}[args[1]].run(SESSION_TOP, config, args[2], int(args[3]))
    elif args[:1] in (["check"], ["conflict"]):
        (check_words if args[0] == "check" else conflict_words)(args[1:])
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main()
