"""A failing check gets a short pass that investigates it and suggests a fix (the maintainer: "if tests fail, comment
with an investigation result and fix suggestion"). Finding it is code: the cards' read already has each PR's failing
checks (bin/cardread.py, "ci"), others' PRs and yours, required or not.

The check (look(), after each repo's cards' read): a check failing at a PR's head that no pass was queued for at that
head is one event line ("test failed") and, once per (head, check) of a check GitHub requires, a failing-check pass in
line (your PR: once per failure, a new attempt or run that fails again on the same head is another; bin/background.py,
the queue and workers of its kind, after the full reviews there: bin/shortpasses/). One GitHub does not require blocks
no merge: its event line only, no pass and no fold (the maintainer: "CI red should ignore PR size labeler, its non
blocking"), and no pass ever suggests splitting the PR. Decided as an event: automatic review, the working hours, its
repo's Auto review, the size limit and the daily limit (counted). The setting
investigate_checks (global, per repo, per author: prwatch.pr_settings) off, or a Not reviewed PR: no pass (Not
reviewed: no event either). Another's draft is not looked at. Its first look at a repo only notes what fails.
The pass (a session with pr-watch's commands, `gh run view <run> --log-failed`, the PR's base, head and checks by
`gh pr view` (PR_READ), Read, grep, rg, find, git's reads in its folder (bin/guard/gitreads.py), in pr-watch's own clone at
the PR's head, never your folder; its launch refuses what denied_tools() names): `watch-prs.py checks-start` prints per
check what bin/failingchecks/checkread.py reads, and checks-log (--whole: into a file of its own folder), checks-runs and
checks-summary read more on its asking; the session writes per check a verdict line and the details into one file;
`checks-end` keeps them and prints the section as it now reads on GitHub (posted_text()): the session has no gh read of
the PR's comments to check it.
On GitHub (others' PRs): one fold per failing check (bin/failingchecks/words.py), as a "Failing checks" section of
the PR's triage note, edited in place (an edit notifies nobody); with no triage note yet, a comment of its own, taken
into the next triage note (end-pass: into_note(), noted()). A check that turns green leaves the section, and the
section goes (the comment deleted) when none is left. Never a lock, an approval or a change request. Your PRs: on the
My PRs card under the check's line (card()), nothing on GitHub; a red required check is yours to fix whoever broke
it, so its verdict names the fix, in this PR or its own small PR to rebase on, never "not this PR" or "re-run" alone
(the ticket-workflow skill's rule; checks-end refuses one that does). The record: bin/failingchecks/record.py.
"""
import os
import shlex
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from failingchecks.api import checkread  # noqa: E402
import checktell  # noqa: E402
from guard.api import ghbrowser  # noqa: E402
from guard import api as guard  # noqa: E402
import passfolder  # noqa: E402
import prwatch  # noqa: E402
import shorttop  # noqa: E402
from reviews.api import triagenote  # noqa: E402
from core import git  # noqa: E402
from failingchecks import api as failingchecks  # noqa: E402
from shortpasses import api as shortpasses  # noqa: E402

SOURCE = "failing-check investigation"
NOUN = "failing-check pass"                            # how the logs name it (bin/shortpasses/)
GONE = "the checks went green, the PR moved on, or the investigation is off"   # why one in line did not start
AGAIN = "A new failing check, or a push that fails one, starts another."       # after one that died
KEPT = ("name", "required", "url", "at")               # a failing check as the record keeps it
SETTING, FAILED, READS = "investigate_checks", "failing-check look failed", "cards"   # its switch; its look's


def failed_text(names):
    return ", ".join(names[:6]) + (f" and {len(names) - 6} more" if len(names) > 6 else "") + " failed"


def look(config, repo, cards, background_on, posts=True, forget=True, queue=None, log=None):
    """The check of one repo, after its cards' read (cards: {"prs": others', "mine": yours}, each with its "ci").
    posts: gh posts as you there (else nothing changes on GitHub); forget: drop the records of PRs not listed.
    queue(repo, number, lines, why, data, private): puts a pass in line; log(line): one events.log line. Returns what
    to say in actions.log."""
    state, name, said = config["state_dir"], repo["name"], []
    data = failingchecks.read(state, name)
    first = failingchecks.LOOK not in data
    prs = [dict(pr, mine=False) for pr in cards.get("prs") or []] \
        + [dict(pr, mine=True, author=repo["me"]) for pr in cards.get("mine") or []]
    if forget:
        failingchecks.forget(state, name, [pr["number"] for pr in prs])
    for pr in prs:
        number, head, mine = int(pr["number"]), str(pr.get("head") or "")[:7], pr["mine"]
        if pr.get("draft") and not mine:               # another's draft: not looked at, its record kept
            continue
        kept = data.get(str(number)) or {}
        failing = [{key: check.get(key) for key in KEPT} for check in (pr.get("ci") or {}).get("failing") or []]
        fresh = failingchecks.due(kept, head, failing, again=mine)
        read = {"head": head, "author": pr.get("author"), "mine": mine, "failing": failing,
                **failingchecks.marked(kept, head, failing, fresh)}
        now = dict(kept, **read)
        if now != kept:                                # only what the check reads: a pass's end may write meanwhile
            failingchecks.change(state, name, number, read)
        if posts and not mine and failingchecks.block(now) != (kept.get("posted") or {}).get("block", ""):
            try:                                       # a check went green or red again, the head moved, a post failed
                said += publish(config, repo, number, now)
            except Exception as failure:               # tried again at the next check: its record still differs
                said.append(f"{name} PR {number}: failing checks not updated on GitHub: "
                            f"{prwatch.one_line(failure, 160)}")
        if queue and failingchecks.required(kept.get("failing")) and not failingchecks.required(failing):
            queue(repo, number, None, None, True, mine)     # its checks went green: a pass in line (held too) leaves
        if not fresh or first:
            continue
        if not mine and prwatch.pr_settings(config, repo, pr.get("author"))["review_level"] == "none":
            continue                                   # Not reviewed: nothing at all
        line = f"PR {number} ({pr.get('lines')} lines): {failed_text(fresh)}"
        names = [check["name"] for check in failingchecks.required(failing)]
        if set(fresh) & set(names):
            decision = shortpasses.decide(shorttop, config, repo, pr, SETTING, NOUN, background_on, queue,
                                          {"head": head, "names": names})
        else:                                          # only checks GitHub does not require: no pass
            decision = f"no {NOUN} (not required)"
        if log:
            log(f"{name} {line} · review: {decision}")
        said.append(f"{name} PR {number}: {failed_text(fresh)}: {decision}")
    if first:
        failingchecks.change(state, name, failingchecks.LOOK, {"at": prwatch.clock().strftime(prwatch.STAMP)})
    return said


def ours(repo, number):
    """(the latest triage note of yours on the PR {id, body}, or None; the failing-checks comments of yours: ids)."""
    found = prwatch.gh(repo["host"], "api", f"repos/{repo['repo']}/issues/{int(number)}/comments?per_page=100",
                       timeout=60) or []
    mine = [c for c in found
            if isinstance(c, dict) and (c.get("user") or {}).get("login") == repo["me"] and c.get("id")]
    notes = [c for c in mine if triagenote.TRIAGE.match(c.get("body") or "")]
    return (notes[-1] if notes else None), [c["id"] for c in mine if failingchecks.is_comment(c.get("body"))]


def comment_api(repo, comment_id, *args):
    prwatch.gh(repo["host"], "api", *args, f"repos/{repo['repo']}/issues/comments/{int(comment_id)}", timeout=60)


def publish(config, repo, number, kept):
    """The PR's section on GitHub as it reads now (failingchecks.block()): in its triage note, edited in place; with
    no triage note, a comment of its own, edited in place; nothing left: the section taken out, the comment deleted.
    Returns what to say."""
    block, tag, posted = failingchecks.block(kept), f"{repo['name']} PR {number}", None
    note, comments = ours(repo, number)
    if note and (block or failingchecks.has_section(note.get("body"))):
        comment_api(repo, note["id"], "-X", "PATCH", "-f", f"body={failingchecks.into(note.get('body'), block)}")
        said, posted = f"failing checks {'in' if block else 'taken out of'} its triage note", {"where": "note",
                                                                                              "id": note["id"]}
    elif block and comments:                           # its comment of its own: edited in place
        comment_api(repo, comments[-1], "-X", "PATCH", "-f", f"body={failingchecks.comment(block)}")
        said, posted, comments = "failing checks updated in their comment", {"where": "comment",
                                                                             "id": comments[-1]}, comments[:-1]
    elif block:
        new = prwatch.gh(repo["host"], "api", "-X", "POST", f"repos/{repo['repo']}/issues/{int(number)}/comments",
                         "-f", f"body={failingchecks.comment(block)}", timeout=60) or {}
        said, posted = "failing checks posted as one comment", {"where": "comment", "id": new.get("id")}
    else:
        said = "no failing checks any more"
    for comment_id in comments:                        # taken into the note, or gone with the section
        comment_api(repo, comment_id, "-X", "DELETE")
    failingchecks.change(config["state_dir"], repo["name"], number,
                         {"posted": dict(posted, block=block) if block else None})
    said += f"; {len(comments)} comment{'s' if len(comments) > 1 else ''} of its own deleted" if comments else ""
    return [f"{tag}: {said}"]


def into_note(config, repo, number, text):
    """end-pass: the triage note about to be posted, with the PR's failing-checks section (the comment of its own,
    taken in)."""
    kept = failingchecks.of(config["state_dir"], repo["name"], number)
    block = failingchecks.block(kept) if kept and not kept.get("mine") else ""
    return failingchecks.into(text, block) if text.strip() and (block or failingchecks.has_section(text)) else text


def noted(config, repo, number, note_id):
    """end-pass, once the new triage note is up: the failing-checks comment of its own deleted (the note has its
    section now), and the section recorded there. A delete that fails is logged; the comment goes at the section's
    next change (publish() deletes every one of its own)."""
    kept = failingchecks.of(config["state_dir"], repo["name"], number)
    posted = kept.get("posted") or {}
    if posted.get("where") == "comment" and posted.get("id"):
        try:
            comment_api(repo, posted["id"], "-X", "DELETE")
        except Exception as failure:
            prwatch.log_action(config["state_dir"], f"{repo['name']} PR {number}: failing checks' comment not deleted: "
                                                    f"{prwatch.one_line(failure, 160)}")
    if kept:
        block = failingchecks.block(kept)
        failingchecks.change(config["state_dir"], repo["name"], number,
                             {"posted": {"where": "note", "id": note_id, "block": block} if block else None})


def still_due(config, repo, entry):
    """Just before a queued pass starts: None when it is no longer due (its head moved, none of its checks fails now,
    every one was read already, the setting is off now), else ""."""
    given = entry.get("checks") or {}
    kept = failingchecks.of(config["state_dir"], repo["name"], entry["pr"])
    if kept.get("head") != given.get("head") or not unread(kept):
        return None
    author = repo["me"] if entry.get("private") else kept.get("author")
    return "" if prwatch.pr_settings(config, repo, author)[SETTING] else None


def unread(kept):
    """The required failing checks at the record's head that no pass read at that head; your PR's also one that failed
    anew since its pass read it."""
    found = kept.get("found") or {}
    return [check for check in failingchecks.required(kept.get("failing"))
            if (found.get(check["name"]) or {}).get("head") != kept.get("head")
            or kept.get("mine") and failingchecks.anew(check.get("at"), (found.get(check["name"]) or {}).get("failed"))]


# ---------- the session ----------

PROMPT = """Investigate the failing checks of PR {pr} of {full} ({url}) and suggest a fix: one short pass, then stop. \
pr-watch started this session in the background (tmux session {name}); its session id is {session}. {whose}
It runs in don't-ask mode: each Bash call is one plain command with its values written in (no ;, &&, |, $(...)).
1. Run {watch} checks-start {repo} {pr} {session}: it checks out the PR's head in this folder and prints, per failing \
check, its attempts on this commit, its failed log's error lines and end, main's last runs of the same workflow and \
its artifacts. Read the failing test and the code it runs with Read, search with grep or rg in Bash (or the Grep \
tool where there is one), find files with find (or Glob), and git's reading commands \
(log, show, diff, blame) here: git runs in this folder, no git -C. The same short view of another run's failed log \
(one of main's): {watch} checks-log {repo} {pr} {session} <run>. A run's whole failed log, saved in a file of your \
own folder to Read and grep: {watch} checks-log {repo} {pr} {session} <run> --whole (it prints the file's path; \
not gh run view). An attempt before a run's newest: --attempt <n> after <run>. A workflow's last runs on every \
branch (does it fail on other PRs too, does it ever pass): {watch} checks-runs {repo} {pr} {session} <its file's \
name, as checks-start prints it>. A run's jobs, failed steps and annotations: {watch} checks-summary {repo} {pr} \
{session} <run>. An artifact's files, and a Trivy report's findings listed one per line (severity, ID, package, \
versions, target), highest severity first: {watch} checks-artifact {repo} {pr} {session} <run> <name>; no python3 \
to read a report. The PR's base and head branches, merge state and checks: gh pr \
view {pr} --repo {host}/{full} --json {fields} as written. No other gh command is on your list.
2. Per check, in this order: its attempts ({flaky}); the failing test and the code it runs against what the PR \
changes; main's runs ({main}; each run's line has every attempt, the newest last); a timing test (a measured number \
against a limit, as a p99 of 5090 ms against 2000): the same number in main's earlier runs' logs (checks-log <run> \
--whole, then grep its name; a green run's is its whole log), and when it climbs across runs the verdict is "slower \
since <commit>", the first commit it climbed at, with the numbers (850 → 5090 ms): a re-run stays red; infra when \
the runner, the network or a service failed. Never suggest moving a failing test out of the required job.
3. Write {file} with the Write tool: for each check checks-start names a line "## <check name>", then one line \
"Verdict: {verdict}", then three or four bullets: "- What failed: \
`<the failing test, as Class.method>` ..." (the test first, in backticks: the step that failed when no test did; then \
the assertion and the first error line), "- Why ...", "- Suggestion: ..." with a small code snippet when \
the fix is in the code (the author decides). Never suggest splitting the PR, whatever the check fails on. Plain words; \
no other text.
4. Run {watch} checks-end {repo} {pr} {session} ({where}).
To stop early: {watch} checks-end {repo} {pr} {session} --none.
The pass has {limit} minutes. When it is done, say so in one line and wait; this window closes {stay} minutes after."""


WORDS = {   # the prompt's words by whose PR it is: another's (private False), your person's own (True)
    False: {"whose": "No lock, no review, no approval: a section of the PR's triage note.",
            "flaky": "a flaky check only when this same commit went red, then green; the PR innocent then, no code "
                     "change",
            "main": "the same failure there: not this PR",
            "verdict": "<the PR, slower since <commit>, flaky or infra, and what to do, in one sentence>",
            "where": "it puts them in the PR's triage note, or one comment while it has none, and prints them as "
                     "posted; do not read the PR's comments with gh, they are not on your list"},
    True: {"whose": "This PR is your person's own: nothing goes to GitHub. A red required check is theirs to fix, "
                    "whoever broke it: never only re-run and wait.",
           "flaky": "a flaky test only when this same commit went red, then green; still theirs to fix",
           "main": "the same failure there: main's, still theirs to fix, in its own small PR",
           "verdict": "<the PR, main's, slower since <commit>, flaky or infra, and the fix: in this PR, or in its own "
                      "small PR to rebase this one on; one sentence, never \"not this PR\" or \"re-run\" alone>",
           "where": "it keeps them on the My PRs card"},
}


def prompt(config, repo, number, session, name, own, private, limit, stay, here):
    watch = shlex.quote(os.path.join(here, "watch-prs.py"))
    return PROMPT.format(pr=number, full=repo["repo"], host=repo["host"], url=prwatch.pr_url(repo, number), name=name,
                         session=session, watch=watch, repo=repo["name"],
                         file=shlex.quote(os.path.join(own, failingchecks.FILE_NAME)), fields=PR_READ, limit=limit,
                         stay=stay, **WORDS[bool(private)])


READ_COMMANDS = checkread.ARGS                          # its session's reads between checks-start and checks-end
COMMANDS = ("checks-start", *READ_COMMANDS, "checks-end")
PR_READ = "baseRefName,headRefName,headRefOid,mergeStateStatus,statusCheckRollup"   # its gh pr view, as written


def allowed_tools(own, spelled, here):
    """The session's whole list: its commands (in `here`), a failed log as gh prints it (only as written: its prompt
    names checks-log --whole for a whole log), the PR's base, head and checks as gh prints them (its prompt keeps it
    off the comments), reading and searching (bin/guard/searchreads.py), git's reads in its folder, and writing only in its
    own folder."""
    watch = os.path.join(here, "watch-prs.py")
    return (["Read", "Grep", "Glob", "Bash(gh run view * --log-failed)", f"Bash(gh pr view * --json {PR_READ})"]
            + [f"Bash({start} {step} *)" for start in spelled(watch) for step in COMMANDS] + guard.git_reads()
            + guard.searches() + [f"Edit(/{own}/**)", f"Write(/{own}/**)"])


def denied_tools(spelled):
    """What it may never run, also after an allowed start: git's, grep's, rg's and find's options that run a command or
    write a file (bin/guard/searchreads.py), and gh's --web (-w), which opens a browser on the person's screen
    (bin/guard/ghbrowser.py)."""
    return guard.git_reads_refused() + ghbrowser.denied() + guard.searches_refused()


def command(config, action, args, repo, number, session, own):
    """Its commands, as bin/shortpasses/ runs them: checks-start prints what the session needs, a read what it read
    (bin/failingchecks/checkread.py), checks-end keeps the verdicts and posts them. (exit code, what to print)."""
    try:
        if action == "checks-start":
            os.makedirs(own, exist_ok=True)
            return start_info(config, repo, number, own, passfolder.short_folder(config, repo, number, session,
                                                                                 "checks")), ""
        if action in checkread.READS:
            return 0, checkread.READS[action](repo, args[3:], own)
        private = bool(failingchecks.of(config["state_dir"], repo["name"], number).get("mine"))   # yours: the card
        return end(config, repo, number, own, private, none=len(args) == 4)
    except Exception as failure:                          # gh: not read, or not posted
        return 1, f"{action} failed: {prwatch.one_line(failure, 200)}"


def start_info(config, repo, number, own, folder):
    """checks-start: the PR's head checked out in the session's `folder` (pr-watch's own), then per check to read what
    bin/failingchecks/checkread.py reads, printed. 0, or 3 when nothing is left to read."""
    kept = failingchecks.of(config["state_dir"], repo["name"], number)
    checks = unread(kept)
    if not checks:
        print(f"Nothing fails at PR {number}'s head that a pass has not read: stop with checks-end --none.")
        return 3
    pr = prwatch.gh(repo["host"], "pr", "view", str(number), "-R", repo["repo"], "--json",
                    "headRefOid,baseRefName,files", timeout=60) or {}
    head = pr.get("headRefOid") or ""
    if not head.startswith(kept["head"]):
        print(f"PR {number} moved to {head[:7]} since its checks failed at {kept['head']}: "
              "stop with checks-end --none.")
        return 3
    git.use(folder, repo)
    git.fetch_head(folder, number)
    moved = git.run(folder, "checkout", "--quiet", "--detach", head)[0] == 0
    failingchecks.change(config["state_dir"], repo["name"], number, {"reading": {
        "head": kept["head"], "names": [check["name"] for check in checks],
        "failed": failingchecks.latest(checks)}})
    try:                                               # an older pass's file is never kept again
        os.remove(os.path.join(own, failingchecks.FILE_NAME))
    except OSError:
        pass
    files = [one.get("path") for one in pr.get("files") or []]
    branch = prwatch.gh_text(repo["host"], "api", f"repos/{repo['repo']}", "--jq", ".default_branch") or "main"
    print(f"PR {number} of {repo['repo']}: head {head[:12]}" + (" (checked out in this folder)" if moved else
          " (not checked out: the files here are not the PR's)") + f", into {pr.get('baseRefName')}.")
    print(f"It changes {len(files)} files: " + ", ".join(files[:40]) + (" …" if len(files) > 40 else ""))
    print(f"Write the findings to: {os.path.join(own, failingchecks.FILE_NAME)}\n")
    for check in checks:                               # one that does not read: said, the next one still read
        try:
            print("\n".join(checkread.check_text(repo, check, branch, mine=bool(kept.get("mine")))))
        except Exception as failure:
            print(f"=== {check['name']}: could not read it: {prwatch.one_line(failure, 300)}. Its page: "
                  f"{check.get('url')}\n")
    return 0


def end(config, repo, number, own, private, none=False):
    """checks-end: (exit code, message). The file read into the record; your PR: kept for the card (refused while a
    red required check's verdict names no fix: failingchecks.dodges()); else the PR's section put on GitHub
    (publish()). --none: nothing kept or posted."""
    if none:
        return 0, f"{NOUN} ended; nothing posted"
    kept = failingchecks.of(config["state_dir"], repo["name"], number)
    reading = kept.get("reading") or {}
    if not reading.get("names"):
        return 0, "checks-start gave no check to read: nothing posted"
    found, problem = failingchecks.read_findings(own, reading["names"])
    if problem:
        return 1, problem
    red = [check["name"] for check in failingchecks.required(kept.get("failing")) if check.get("name") in found]
    dodged = private and failingchecks.dodges(found, red)
    if dodged:
        return 1, (f"the verdict of {dodged} says only re-run or not this PR: a red required check of your "
                   "person's PR is theirs to fix, whoever broke it. Name its fix in the verdict (in this PR, or in "
                   "its own small PR to rebase this one on), then run checks-end again")
    stamp, failed = prwatch.clock().strftime(prwatch.STAMP), reading.get("failed") or {}
    kept = failingchecks.change(config["state_dir"], repo["name"], number, {"found": dict(
        kept.get("found") or {}, **{name: dict(one, head=reading["head"], at=stamp, failed=failed.get(name))
                                    for name, one in found.items()})})
    if private:
        prwatch.log_action(config["state_dir"], f"{repo['name']} PR {number}: failing checks read, kept on its card")
        said, reran = checktell.found(config, repo, number, reading["head"], found)   # flaky: re-run; else: told
        for line in said:
            prwatch.log_action(config["state_dir"], line)
        return 0, "kept on the My PRs card; PR Watch re-ran the flaky check's failed jobs" if reran \
            else "kept on the My PRs card; nothing went to GitHub"
    problem = prwatch.login_problem(repo["host"], repo["me"])
    if problem:
        return 1, problem
    said = publish(config, repo, number, kept)
    for line in said:
        prwatch.log_action(config["state_dir"], line)
    return 0, "; ".join(said) + posted_text(config, repo["name"], number)


def posted_text(config, repo_name, number):
    """checks-end's last lines: the PR's section as publish() left it on GitHub; the session has no gh read of it."""
    block = (failingchecks.of(config["state_dir"], repo_name, number).get("posted") or {}).get("block")
    return f"\nOn GitHub it now reads:\n{block}" if block else ""


def card(config, repo_name, pr):
    """Your PR's card's "ci" (bin/cards/minechecks.py), each failing check with its Actions run ("run": its id, or None), what
    a pass found ("found": {verdict, details, failingTest, at}: failingchecks' parse()) when one read it at this head,
    and its re-run at this head ("rerun": {at, ok, why, by}: bin/checktell.py's, or by "you": dashboard/checkrerun.py)."""
    kept, ci = failingchecks.of(config["state_dir"], repo_name, pr["number"]), pr.get("ci")
    if not isinstance(ci, dict):
        return ci
    head = str(pr.get("head") or "")[:7]
    read = {name for name, *_ in failingchecks.shown(kept)} if kept.get("head") == head else set()
    found = kept.get("found") or {}
    said = lambda name: {key: found[name].get(key) for key in ("verdict", "details", "failingTest", "at")}   # noqa: E731
    again = lambda name: {key: value for key, value in (checktell.rerun_of(kept, name, head) or {}).items()
                          if key in ("at", "ok", "why", "by")} or None   # noqa: E731
    return dict(ci, failing=[dict(check, run=checktell.run_of(check.get("url")), rerun=again(check.get("name")),
                                  **({"found": said(check["name"])} if check.get("name") in read else {}))
                             for check in ci.get("failing") or []])

if __name__ == "__main__":
    sys.exit(__doc__)
