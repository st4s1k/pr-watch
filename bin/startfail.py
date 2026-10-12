"""A background review that could not start (bin/background.py's start_next()): it stays in line and is tried again
at each check; why is in failing.json, said once per reason, and in the Errors panel with what to do. Its key there
says what it holds back: one PR ("web#77": its session's own start, as tmux's "command too long" on 2026-10-09; the
next PR goes on), one repo's PRs (its name: its folder, clone or fetch), or every PR (""; Claude Code's login check
that fails, or a second PR's start that fails the same way in the same round: tmux missing). Each is marked
recovered when that works again, and a PR's hold also when it leaves the line. The Health row says the same
(health_row())."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import prwatch  # noqa: E402
from refusals import SOURCE  # noqa: E402
from reviews import api as reviews  # noqa: E402


class EveryPr(RuntimeError):
    """A start that fails whatever the PR: Claude Code's login check (not logged in, no answer in time)."""


class Round:
    """One start step's session starts that failed. The first of a reason is held for its PR alone, said as the
    round ends (end()); a second PR's of the same reason, or an EveryPr, fails for every PR and ends the round."""

    def __init__(self, config, failing, now):
        self.config, self.failing, self.now, self.held = config, failing, now, {}   # held: {why: (repo, entry, failure)}

    def start_failed(self, repo, entry, failure):
        """(what to say, True when no PR starts before the next cycle). Every PR's is said with the first PR held for
        that reason, as the head of the line."""
        why = prwatch.one_line(failure, 200)
        if isinstance(failure, EveryPr) or why in self.held:
            first_repo, first_entry, _ = self.held.pop(why, (repo, entry, failure))
            return not_started(self.config, self.failing, first_repo, first_entry, failure, self.now, key=""), True
        self.held[why] = (repo, entry, failure)
        return [], False

    def end(self):
        """Each PR held this round, said under its own key; the holds of PRs that left the line dropped."""
        said = []
        for repo, entry, failure in self.held.values():
            said += not_started(self.config, self.failing, repo, entry, failure, self.now,
                                key=pr_key(repo["name"], entry["pr"]))
        let_go(self.config, self.failing)
        return said


def not_started(config, failing, repo, entry, failure, now, key=None):
    """A start that failed: the PR stays in line for the next cycle. In errors.log at each try; said once per reason
    (failing[key]; key: the repo's name (None) for its folder, clone or fetch; "web#77" (pr_key()) for its session's
    start alone; "" for a start that fails for every PR: not logged in, tmux; its "pr" names the PR it failed on, for
    the Health row's Fix)."""
    tag, short = f"{repo['name']} PR {entry['pr']}", f"{repo['name']} #{entry['pr']}"
    why, key = prwatch.one_line(failure, 200), repo["name"] if key is None else key
    prwatch.report(SOURCE, "warning" if key else "error", start_failure(key, why), detail=f"{tag}: {failure}",
                   fix_hint=start_hint(config, repo, why, key, pr=short), link=prwatch.pr_url(repo, int(entry["pr"])),
                   state_dir=config["state_dir"], repo=repo_named(key), recovers=True)
    named = {} if key else {"pr": short}
    if (failing.get(key) or {}).get("why") == why:
        failing[key] = dict(failing[key], **named)       # a new dict: the caller compares failing with its copy
        return []
    failing[key] = {"why": why, "since": now.strftime(prwatch.STAMP), **named}
    return [(f"{tag}: background review not started: {why}; it waits, tried again at each check",
             f"{short}: review not started: {why}" if key else None)]   # an error: report() announced it


def pr_key(name, pr):
    """failing.json's key of one PR held back by its own start, as `runs` and the listing name a PR: "web#77"."""
    return f"{name}#{pr}"


def one_pr(key):
    """True for failing.json's key of one PR (pr_key()), not of a repo nor of every PR (""): a repo's name has no #."""
    return "#" in key


def repo_named(key):
    """The repo a failing.json key is about, for errors.log: "web" for "web" and "web#77"; None for every PR ("")."""
    return key.partition("#")[0] or None


def pr_label(key):
    """How the page names the PR of a one-PR key (pr_key()): "web #77" for "web#77"."""
    return key.replace("#", " #")


def start_failure(key, why):
    """The Errors panel's message for a start that failed: of one PR (key "web#77"), of one repo (key: its name), or
    of every PR (key "")."""
    if one_pr(key):
        return f"{pr_label(key)}: background review not started: {why}"
    return f"{key}: background reviews not started: {why}" if key else f"Background reviews not started: {why}"


def start_hint(config, repo, why, key, pr=""):
    """What to do about a start that failed, for the Errors panel and the Health row: of one PR (key "web#77"), of
    every PR (key ""), or of one repo's PRs (key: its name; repo: its config entry). pr: the PR it failed on ("web
    #77"), when known; a one-PR key names its own. Its cause's hint (CAUSES), then what happens to the PRs."""
    if key and not one_pr(key):
        waits = "The PRs wait and are tried again at each check."
        if repo.get("folder") and not os.path.isdir(repo["folder"]):
            return (f"Set the local folder of {repo['name']} in ⚙ Settings → Repos to your clone of it, or empty it: a "
                    f"clone pr-watch keeps is used then. {waits}")
        where = repo.get("folder") or os.path.join(config["state_dir"], "checkouts", repo["name"])
        return f"Check that gh can read {repo['repo']} and that git fetch origin works in {where}. {waits}"
    waits = ("This PR waits and is tried again at each check; the others start." if key
             else "The PRs wait and are tried again at each check.")
    pr = pr or (pr_label(key) if key else "")
    to_do = next((hint(pr) for names, hint in CAUSES if names(why or "")), "")
    return f"{to_do} {waits}" if to_do else waits


def setup_fixes(why):
    """True for a cause Re-run setup's Check fixes: Claude Code not logged in. Setup has nothing for any other (tmux:
    command too long on 2026-10-10), so the header's link opens the Errors panel then."""
    return "not logged in" in (why or "")


def too_long_for_tmux(why):
    """True for tmux's refusal of a start command over about 16 KB (bin/firstprompt.py keeps the first prompt off it):
    the PR's own start, not tmux, is at fault."""
    return why.startswith("tmux") and "command too long" in why


def too_long_hint(pr):
    """The Fix for a start command too long for tmux: PR Watch's fault, nothing for you to fix (the maintainer saw
    "Check that tmux starts a session" for it on 2026-10-10, while tmux worked)."""
    review = f"The review of {pr}" if pr else "A review"
    return (f"{review} cannot start because its start command is too long for tmux. This is a fault in PR Watch, so "
            f"you have nothing to fix.")


# What to do about a start that failed, by its cause: (names(why), hint(pr)), the first that names it.
CAUSES = (
    (setup_fixes,
     lambda pr: "Log Claude Code in: claude auth login in a terminal (⚙ Settings → Re-run setup → Check)."),
    (too_long_for_tmux, too_long_hint),
    (lambda why: why.startswith("tmux"),
     lambda pr: "Check that tmux starts a session: tmux new-session in a terminal says why."),
)


def none_starts(failing):
    """failing.json's start that fails for every PR (key ""), for the page: {why, since, pr (the PR it failed on),
    setupFixes (setup_fixes())}; None while there is none."""
    found = failing.get("")
    return dict(found, setupFixes=setup_fixes(found.get("why"))) if found else None


def started_again(config, failing, key):
    """A start that got past what failed before (failing[key]): said no more, marked recovered in errors.log (only
    while its record is open: recovered() writes nothing else)."""
    old = failing.pop(key, None)
    if old:
        prwatch.recovered(SOURCE, start_failure(key, old.get("why")), state_dir=config["state_dir"],
                          repo=repo_named(key))


def let_go(config, failing):
    """A PR held back by its own start (failing["web#77"]) that left the line (merged, closed, no pass needed): its
    hold dropped and its error marked recovered, so the header and the Health row no longer name it."""
    queued = {pr_key(entry.get("repo"), entry.get("pr"))
              for entry in reviews.load(reviews.home(config, "queue.json"), [])}
    for key in [key for key in failing if one_pr(key) and key not in queued]:
        started_again(config, failing, key)


def health_row(config, found):
    """The Health row's (level, text, fix) while a start fails (found: background.listing()): none starts (red,
    "none started since 22:47: why"), or PRs' own starts hold them back (amber, "web #77 not started since 22:47:
    why", each PR with its own; the others start). None while none fails."""
    if found["failing"]:
        why = found["failing"].get("why") or ""
        return ("red", f"none started{since_of(found['failing'])}: {why}",
                start_hint(config, None, why, "", pr=found["failing"].get("pr") or ""))
    if found["held"]:
        held = sorted(found["held"].items())
        text = "; ".join(f"{pr_label(key)} not started{since_of(failed)}: {failed.get('why') or ''}"
                         for key, failed in held)
        return "amber", text, start_hint(config, None, held[0][1].get("why") or "", held[0][0])
    return None


def since_of(failed):
    """" since 22:47" for a start that failed ({why, since}: failing.json), "" without its time."""
    return f" since {prwatch.when(failed['since'])}" if failed.get("since") else ""
