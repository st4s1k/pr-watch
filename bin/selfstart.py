"""`watch-prs.py self-start`: the start of a private review of your own PR (bin/selfreview.py), printed for its session:
the PR's head, base and ticket (bin/ticketkey.py: with none named, there is no ticket to read), what pr-watch's own
rebase changed since the last review, and the earlier findings. The head, the title-and-description hash, the branch,
the title and "noTicket" go into <pr>.start.json, which self-end records."""
import os
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import prwatch  # noqa: E402
import selfreview  # noqa: E402
import ticketkey  # noqa: E402


def after_rebase(old, head):
    """self-start's line for a pass after pr-watch's own rebase changed the patches: what to read, or None."""
    done = old.get("rebase") or {}
    if not (done.get("to") == head and done.get("from") and str(done["from"]).startswith(str(old.get("head")))):
        return None
    moved = (f"after the rebase: pr-watch's Auto-rebase moved the PR from {done['from'][:7]} onto {done['base']} "
             f"{str(done['main'])[:7]}, reviewed at {done['from'][:7]}")
    if done.get("patches") is False and done.get("oldBase"):
        return (f"{moved}; git range-diff finds its patches changed. Read only what changed: git range-diff "
                f"{done['oldBase']}..{done['from']} {done['main']}..{head} (a bad revision: git fetch origin first); the "
                "rest is as reviewed, so keep each earlier finding the rebase did not touch")
    return f"{moved}; git range-diff could not compare them: a full review"


def start_info(config, repo, number):
    """`watch-prs.py self-start`: what the pass needs, printed; exit 3 when the PR is not open or not yours."""
    what = f"{repo['name']} PR {number}"
    try:
        pr = prwatch.gh(repo["host"], "pr", "view", str(number), "-R", repo["repo"], "--json",
                        "number,title,body,state,author,headRefOid,headRefName,baseRefName,additions,deletions,"
                        "changedFiles,url", timeout=60)
    except RuntimeError as failure:
        print(f"not started: {what} not read: {prwatch.one_line(failure)}")
        return 1
    if pr["state"] != "OPEN":
        print(f"refused: {what} is {pr['state']}: no pass on it")
        return 3
    if (pr.get("author") or {}).get("login") != repo["me"]:
        print(f"refused: {what} is not yours: a private review is for your own PRs")
        return 3
    os.makedirs(selfreview.folder(config, repo["name"]), exist_ok=True)
    draft = selfreview.draft_path(config, repo["name"], number)
    if os.path.exists(draft):
        os.remove(draft)                                  # an older pass's, never read
    words, ticket = selfreview.text_hash(pr), ticketkey.in_pr(config, pr)
    prwatch.write_json(selfreview.start_path(config, repo["name"], number), dict(
        {"head": pr["headRefOid"], "text": words, "branch": pr.get("headRefName"), "title": pr.get("title")},
        **({} if ticket else {"noTicket": True})))       # the card says "no ticket" after the pass
    print(f"PR {number}: {pr.get('title')} · {pr.get('url')}")
    print(f"head: {pr['headRefOid']} ({pr.get('headRefName')}) into {pr.get('baseRefName')} · +{pr.get('additions')} "
          f"-{pr.get('deletions')} in {pr.get('changedFiles')} files")
    print(f"repo: {repo['repo']} ({repo['name']}) on {repo['host']} · me: {repo['me']}")
    print(ticketkey.ticket_line(ticket))
    for key in ("tickets_dir", "jira_site"):
        if config.get(key):
            print(f"{key}: {config[key]} (read only)")
    print("reference_repos: " + (", ".join(config.get("reference_repos") or []) or "none"))
    print(f"findings file: {draft}")
    old = selfreview.read(config, repo["name"], number) or {}
    rebase = after_rebase(old, pr["headRefOid"])
    if rebase:
        print(rebase)
    if old.get("text") and old["text"] != words:
        print("title or description: changed since the last review (gh pr view shows them): check each earlier "
              "finding about them against the new text")
    findings = old.get("findings") or []
    if not findings:
        print("earlier findings: none" + (f" (reviewed at {old['head'][:7]})" if old.get("head") else ""))
    else:
        print(f"earlier findings, at {str(old.get('head'))[:7]} (id, file:line, mark, problem): name each one still "
              "there as the \"earlier\" of its finding, and each one fixed in \"fixed\"; one marked not relevant was "
              "left as is on purpose: never raise it as a new finding")
        for item in findings:
            place = f"the PR {item['where']}" if item.get("where") else f"{item.get('file')}:{item.get('line') or ''}"
            print(f"  {item.get('id')} {place} {item.get('mark') or 'open'} "
                  f"{prwatch.one_line(item.get('problem') or '', 160)}")
    return 0
