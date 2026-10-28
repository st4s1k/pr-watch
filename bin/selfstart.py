"""`watch-prs.py self-start`: the start of a private review of your own PR (bin/selfreview.py), printed for its session:
the PR's head, base and ticket (bin/cards/ticketkey.py: with none named, there is no ticket to read; bin/myprs/: how
to fetch it and its parent, or the table of its criteria an earlier review made), your rules for the ticket when PR
Watch's session on it made the PR (bin/tickets/rules.py), its story's decisions (bin/tickets/decisions.py), what
pr-watch's own rebase changed since the last review, and the earlier findings; for a recheck (bin/selfrecheck.py), whether it is one
and the range it reads; for a pass on the title and description alone (bin/myprs/textpass.py), the new text in their
place. The head, the title-and-description hash, the branch, the title, "baseHead" (the base branch's commit it is
read against), "ticket" (its key) or "noTicket", "pass" (full or recheck), "textOnly", "ticketRead" (the print of the
ticket and its story it reads: bin/myprs/ticketchange.py) and "ticketReread" (it reads them again: they changed) go
into <pr>.start.json (a session's own: bin/threadread.py), which self-end records."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import prwatch  # noqa: E402
from core import jira  # noqa: E402
import localreview  # noqa: E402
import passfolder  # noqa: E402
from refs import api as refs  # noqa: E402
from reviews import api as reviews  # noqa: E402
from myprs import api as myprs  # noqa: E402
from rebase.api import RANGE_PAIRED  # noqa: E402
import selfrecheck  # noqa: E402
import selfreview  # noqa: E402
from cards.api import ticketkey  # noqa: E402
import ticketsession  # noqa: E402
from tickets import api as tickets  # noqa: E402


ANSWERS_TO = "you answer to: {name}, your story's session: your problems go to it with `pr-watch-ctl.sh report`"


def after_rebase(old, head):
    """self-start's line for a pass after pr-watch's own rebase changed the patches, and whether it gives a range to
    read (else a full review): (line, ranged), or None."""
    done = old.get("rebase") or {}
    if not (done.get("to") == head and done.get("from") and str(done["from"]).startswith(str(old.get("head")))):
        return None
    moved = (f"after the rebase: pr-watch's Auto-rebase moved the PR from {done['from'][:7]} onto {done['base']} "
             f"{str(done['main'])[:7]}, reviewed at {done['from'][:7]}")
    if done.get("patches") is False and done.get("oldBase"):
        return (f"{moved}; git range-diff finds its patches changed. Read only what changed: git range-diff "
                f"{RANGE_PAIRED} {done['oldBase']}..{done['from']} {done['main']}..{head} (a bad revision: git fetch "
                "origin first); the rest is as reviewed, so keep each earlier finding the rebase did not touch"), True
    return f"{moved}; git range-diff could not compare them: a full review", False


def start_info(config, repo, number, text_only=False, who="", more=None, recheck=False, session=None):
    """`watch-prs.py self-start`: what the pass needs, printed; exit 3 when the PR is not open or not yours, or (a pass
    on the title and description alone: text_only) not at the head reviewed, the review of its code queued in its place.
    recheck: a pass after the first review, a recheck unless the PR changed a lot (bin/selfrecheck.py).
    who: a session's own start and findings files (bin/threadread.py), more: fields of its start file; such a reading
    records only a head (and title and description) not reviewed yet (exit 3 for one that is), and only over the
    review it began on ("over", self-end). session: the pass's own (self-start): its steps begin, for its card
    (bin/reviews/passloop.py, with no lock; Lock, Comments and Verdict skipped: reviews.PRIVATE_SKIPS)."""
    what = f"{repo['name']} PR {number}"
    try:
        pr = prwatch.gh(repo["host"], "pr", "view", str(number), "-R", repo["repo"], "--json",
                        "number,title,body,state,author,headRefOid,headRefName,baseRefName,baseRefOid,additions,"
                        "deletions,changedFiles,url", timeout=60)
    except RuntimeError as failure:
        print(f"not started: {what} not read: {prwatch.one_line(failure)}")
        return 1
    if pr["state"] != "OPEN":
        print(f"refused: {what} is {pr['state']}: no pass on it")
        return 3
    if (pr.get("author") or {}).get("login") != repo["me"]:
        print(f"refused: {what} is not yours: a private review is for your own PRs")
        return 3
    old, words = selfreview.read(config, repo["name"], number) or {}, selfreview.text_hash(pr)
    if text_only or who:                                  # a push of the work read before it: the record moves first
        old = localreview.record_at(config, repo, number, pr["headRefOid"], old, fetch=True) or {}
    if who and selfreview.current(old, pr["headRefOid"], words):
        print(f"refused: {what} is reviewed at {pr['headRefOid'][:7]} already, as it is now: nothing to record")
        return 3
    if text_only:
        why = myprs.text_refusal(old, pr)
        if why:
            import background                             # here: only a refused pass needs the queue
            myprs.text_instead(background.queue, config, repo, number, pr, words)
            print(f"refused: {what}: {why}; it is queued")
            return 3
    os.makedirs(selfreview.folder(config, repo["name"]), exist_ok=True)
    draft = selfreview.draft_path(config, repo["name"], number, who)
    if os.path.exists(draft):
        os.remove(draft)                                  # an older pass's, never read
    ticket, rebase = ticketkey.in_pr(config, pr), None if text_only else after_rebase(old, pr["headRefOid"])
    fetch = not (text_only or who)
    if not who:
        refs.forget_reads(config, reviews.session_name(repo["name"], number))   # this pass notes its own reads
    changed = bool(ticket) and fetch and myprs.ticket_marked(old)   # its ticket changed in Jira since: read again
    due = fetch and myprs.refs_marked(old)               # a reference repo changed a file it read: checked in this pass
    short = (due and recheck and not changed and bool(old.get("head")) and pr["headRefOid"].startswith(old["head"])
             and (not old.get("text") or old["text"] == words))   # same head and text: only that change to check
    if short:
        kind, said = "recheck", [myprs.REFS_LINE.format(say=myprs.refs_words(old),
                                                        commands=reference_diffs(config, old))]
    else:
        kind, said = selfrecheck.decide(repo, pr, old, rebase) if recheck and fetch else ("full", [])
    whole = kind == "full" and fetch                     # a first review, Review now's, or a PR that changed a lot
    now = prwatch.clock().strftime(prwatch.STAMP)
    read = (myprs.ticket_snapshot(prwatch.HOST, jira.site_of(config), ticket[0], now)
            if ticket and fetch and not short and myprs.reads_ticket(old, ticket[0], whole or changed) else None)
    if read:                                              # the story's decisions it reads too: a new one marks it
        read = dict(read, decisions=tickets.decisions_print(config["state_dir"], ticket[0]))   # (bin/selfticket.py)
    prwatch.write_json(selfreview.start_path(config, repo["name"], number, who), dict(
        {"head": pr["headRefOid"], "text": words, "branch": pr.get("headRefName"), "title": pr.get("title"),
         "startedAt": now},
        **({"baseHead": pr["baseRefOid"]} if pr.get("baseRefOid") else {}),   # a rebase's compare: bin/myprs/selfcarry.py
        **({"ticket": ticket[0]} if ticket else {"noTicket": True}),   # its table's; else the card says "no ticket"
        **({myprs.TEXT_ONLY: True} if text_only else {}), **({"over": old.get("head")} if who else {}),
        **({} if text_only or who else {selfrecheck.KEY: kind}),   # self-end: its fullHead, or a recheck
        **({myprs.TICKET_READ: read} if read else {}), **({myprs.TICKET_REREAD: True} if changed else {}),
        **({myprs.REFS_TO: myprs.refs_repos(old)} if due else {}), **({myprs.REFS_ONLY: True} if short else {}),
        **(more or {})))
    print(f"PR {number}: {pr.get('title')} · {pr.get('url')}")
    print(f"head: {pr['headRefOid']} ({pr.get('headRefName')}) into {pr.get('baseRefName')} · +{pr.get('additions')} "
          f"-{pr.get('deletions')} in {pr.get('changedFiles')} files")
    print(f"repo: {repo['repo']} ({repo['name']}) on {repo['host']} · me: {repo['me']}")
    passfolder.say(config, repo, number, session, pr["headRefOid"])   # its files: the PR's, or not
    print(ticketkey.ticket_line(ticket, other=ticketkey.other_in_pr(config, pr, ticket)))
    for line in tickets.rules_lines(config["state_dir"], ticket and ticket[0], repo["name"]):   # its session's rules
        print(line)
    for line in tickets.decision_lines(config["state_dir"], ticket and ticket[0]):   # its story's decisions
        print(line)
    boss = ticketsession.above(config, repo["name"], number, dict(
        branch=pr.get("headRefName"), title=pr.get("title"), ticket=ticket and ticket[0]))   # the session it answers to
    if boss:
        print(ANSWERS_TO.format(name=boss["name"]))
    if changed:
        print(myprs.TICKET_CHANGED_LINE.format(say=myprs.ticket_words(old)))
    if not short:                                         # a short pass leaves the criteria as they are
        for line in myprs.criteria_lines(ticket, old, fetch=fetch, again=whole or changed,   # one by one, whole past
                                         before=reviews.unshortened() if ticket and fetch else ""):   # a hook
            print(line)
    for key in ("tickets_dir", "jira_site"):
        if config.get(key):
            print(f"{key}: {config[key]} (read only)")
    print("reference_repos: " + (", ".join(config.get("reference_repos") or []) or "none"))
    print(f"findings file: {draft}")
    if session and not who:                               # the steps its card shows; nothing goes to GitHub
        status, _ = reviews.begin_pass(config, repo, number, session, reviews.NO_LOCK,
                                       dict(ticketkey.skips(ticket), **reviews.PRIVATE_SKIPS),
                                       {"repo": repo["name"], "pr": number, "head": pr["headRefOid"], "private": True})
        print(reviews.status_line(status) + ": your card on My PRs shows the steps (2 the ticket, 3 the code, 4 the "
              "problems); nothing of it goes to GitHub")
    findings, earlier = old.get("findings") or [], "earlier findings"
    if text_only:                                         # the new text and the code's findings, kept as they are
        print("\n".join(myprs.text_lines(old, pr, finding_line)))
        findings, earlier = [item for item in findings if myprs.is_text(item)], f"{earlier} about the text"
    else:
        for line in ([rebase[0]] if rebase else []) + said:   # what pr-watch's rebase changed; a recheck's range
            print(line)
        if old.get("text") and old["text"] != words:
            print("title or description: changed since the last review (gh pr view shows them): check each earlier "
                  "finding about them against the new text")
    if short:
        print(f"{earlier}: {len(findings)} stay as they are; name none of them \"earlier\" or \"fixed\"")
    elif not findings:
        print(f"{earlier}: none" + (f" (reviewed at {old['head'][:7]})" if old.get("head") else ""))
    else:
        print(f"{earlier}, at {str(old.get('head'))[:7]} (id, file:line, mark, problem): name each one still "
              "there as the \"earlier\" of its finding, and each one fixed in \"fixed\"; "
              + (selfrecheck.SETTLED if kind == "recheck" or whole and not recheck   # a recheck, Review now's
                 else "one marked not relevant or left as is was left on purpose: "
                 "never raise it as a new finding"))
        for item in findings:
            print(finding_line(item))
    if due and not short:                                 # a pass that reads the PR anyway also checks the change
        print(myprs.REFS_ALSO.format(say=myprs.refs_words(old), commands=reference_diffs(config, old)))
    return 0


def reference_diffs(config, record):
    """The `refs.py diff` commands for the repos the record's mark names, over the read files that changed."""
    return "; ".join(myprs.refs_commands(record.get(myprs.REFS_READ) or {}, myprs.refs_repos(record),
                                         lambda repo, since, paths: refs.changed(config, repo, since, paths)))


def finding_line(item):
    """An earlier finding as self-start prints it: id, where, mark, problem. The problem is whole, on one line: a cut
    one reads as the whole finding."""
    place = f"the PR {item['where']}" if item.get("where") else f"{item.get('file')}:{item.get('line') or ''}"
    problem = prwatch.one_line(item.get("problem") or "", None)
    return f"  {item.get('id')} {place} {item.get('mark') or 'open'} {problem}"
