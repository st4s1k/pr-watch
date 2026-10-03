"""A conflict with main gets a short pass that suggests the resolution: the watcher's check trial-merges each open PR
based on the default branch into main, in code (no Claude), and only a PR in conflict gets a short session.

The check (look(), after the check's reads): in pr-watch's own clone (<state_dir>/checkouts/<repo>, never your
folder), for each open PR whose (main head, PR head) pair it has not looked at yet, `git merge-tree --write-tree
--name-only --no-messages <main> <head>`: nothing is checked out, no worktree is touched. main's head comes from
`git ls-remote` first; the clone is fetched only when main or a head moved.
  - no conflict: nothing; a suggestion comment it posted earlier is deleted (the conflict is gone), a private one
    on your card dropped, a conflict pass in line taken off;
  - a conflict: one event line ("conflicts with main after #12 merged: a.py, b.py", the merges since the PR's base
    that touched those files, when known) and, once per (PR head, set of conflicting files), a conflict pass in line
    (bin/background.py, the queue and workers of its kind: PR reviews, or My PRs for yours, after the full reviews
    there). Decided as an event: automatic review, the working hours, its repo's Auto review, the size limit (the
    PR's diff in the conflicting files only) and the daily limit (counted). The setting suggest_conflicts (global,
    per repo, per author: prwatch.pr_settings) off, or a Not reviewed PR: no pass (Not reviewed: no event either).
The pass (a session with only the two commands below, Read, Grep and Glob): `watch-prs.py conflict-start` prints,
per file, the PR's change, main's change since the PR's base and the merge's conflict hunks; the session writes its
suggestions into one file; `watch-prs.py conflict-end` posts them as ONE PR comment (replacing its earlier one), or,
on your own PR, keeps them for the My PRs card (nothing on GitHub). No lock, approval, change request or triage note.
State: <state_dir>/conflicts/<repo>.json: {"_default": the default branch, "<pr>": {main, head, files, after, at,
lines, done (the "<head> <files>" a pass was queued for), comment (the posted comment's id, files, head), suggested
(yours: text, files, head, main, at)}}.
"""
import json
import os
import re
import shlex
import shutil
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import prwatch  # noqa: E402
import rebase  # noqa: E402

FOLDER = "conflicts"
MARKER = "<!-- pr-watch:conflicts -->"                 # finds its own comment again
CONTEXT = 6                                            # lines kept around each conflict hunk
MAX_PRINT = 400                                        # lines per diff that conflict-start prints at most
FILE_NAME = "conflicts.md"                             # the suggestions file, in the session's own folder
SOURCE = "conflict suggestions"


def path(config, repo_name):
    return os.path.join(config["state_dir"], FOLDER, f"{repo_name}.json")


def load(config, repo_name):
    return prwatch.read_state(path(config, repo_name), state_dir=config["state_dir"])


def save(config, repo_name, data):
    os.makedirs(os.path.dirname(path(config, repo_name)), exist_ok=True)
    prwatch.write_json(path(config, repo_name), data)


def record(config, repo_name, number):
    return load(config, repo_name).get(str(number)) or {}


def update(config, repo_name, number, **changes):
    data = load(config, repo_name)
    data[str(number)] = dict(data.get(str(number)) or {}, **changes)
    save(config, repo_name, data)


def wanted(config, repo, author, mine):
    """True when a conflict pass may run for this PR: suggest_conflicts on for it, and (not your own) not Not
    reviewed."""
    settings = prwatch.pr_settings(config, repo, author)
    return settings["suggest_conflicts"] and (mine or settings["review_level"] != "none")


def trial(where, main, head):
    """The files a merge of `head` into `main` leaves in conflict ([] for a clean one), or None when git cannot tell
    (a commit missing, an error)."""
    code, out, _ = rebase.git(where, "merge-tree", "--write-tree", "--name-only", "--no-messages", main, head,
                              timeout=120)
    if code not in (0, 1):
        return None
    lines = out.splitlines()
    return [] if code == 0 else [line for line in lines[1:] if line.strip()]


def merges_after(where, base, main, files):
    """The PRs merged into main since the PR's base that touched those files ("#12"), from their subjects."""
    code, out, _ = rebase.git(where, "log", "--reverse", "--format=%s", f"{base}..{main}", "--", *files, timeout=60)
    found = []
    for subject in out.splitlines() if code == 0 else []:
        hit = re.search(r"\(#(\d+)\)\s*$", subject) or re.search(r"Merge pull request #(\d+)", subject)
        if hit and f"#{hit.group(1)}" not in found:
            found.append(f"#{hit.group(1)}")
    return found


def size_in(where, base, head, files):
    """The PR's own diff in the conflicting files: lines added and deleted."""
    code, out, _ = rebase.git(where, "diff", "--numstat", f"{base}..{head}", "--", *files, timeout=60)
    total = 0
    for line in out.splitlines() if code == 0 else []:
        parts = line.split("\t")
        total += sum(int(part) for part in parts[:2] if part.isdigit())
    return total


def default_branch(config, repo, data):
    if not data.get("_default"):
        data["_default"] = prwatch.gh_text(repo["host"], "api", f"repos/{repo['repo']}", "--jq", ".default_branch") \
            or "main"
    return data["_default"]


def have(where, head, number):
    """True when the clone has the PR's head (a fork's is fetched from its pull ref)."""
    if rebase.git(where, "cat-file", "-e", f"{head}^{{commit}}")[0] == 0:
        return True
    rebase.git(where, "fetch", "--quiet", "origin", f"+refs/pull/{int(number)}/head:refs/remotes/origin/pr/{int(number)}")
    return rebase.git(where, "cat-file", "-e", f"{head}^{{commit}}")[0] == 0


def clone(config, repo):
    """pr-watch's own clone of the repo (<state_dir>/checkouts/<repo>, the one its passes use), made the first time
    (gh repo clone, without file contents until they are read) and fetched. Nothing is checked out or trusted here:
    a pass's start does that (background.checkout())."""
    import refs
    where = os.path.join(config["state_dir"], "checkouts", repo["name"])
    if not os.path.exists(os.path.join(where, ".git")):
        shutil.rmtree(where, ignore_errors=True)       # a clone that broke off halfway
        os.makedirs(os.path.dirname(where), exist_ok=True)
        prwatch.gh_text(repo["host"], "repo", "clone", repo["repo"], where, "--", "--filter=blob:none", "--quiet",
                        timeout=600)
    refs.ask_origin(where, refs.fetchable(where), "fetch", "--quiet", "origin")
    return where


def event_text(files, after):
    return ("conflicts with main" + (f" after {', '.join(after)} merged" if after else "")
            + f": {', '.join(files[:8])}" + (f" and {len(files) - 8} more" if len(files) > 8 else ""))


def look(config, repo, prs, background_on, posts=True, forget=True, queue=None, log=None):
    """The check of one repo. prs: [{number, head, base, lines, author, mine, draft}] (its open PRs; another's draft
    is not looked at, its record and comment are kept); background_on: background sessions run (a pass may be queued); posts: gh posts as you there (else no comment
    is deleted); forget: drop the records of PRs not in `prs`. queue(repo, number, lines, why, conflict, private):
    puts a pass in line; log(line): one events.log line. Returns what to say in actions.log.
    Without background sessions (automatic review off) it looks only while a conflict it said is still open (its
    comment goes when the conflict does). Its first look at a repo only notes what conflicts: a pass comes when main
    or the PR moves."""
    data, said = load(config, repo["name"]), []
    if not background_on and not any(isinstance(kept, dict) and (kept.get("files") or kept.get("comment"))
                                     for kept in data.values()):
        return said
    if not any(wanted(config, repo, pr.get("author"), pr.get("mine")) for pr in prs) \
            and not any(isinstance(kept, dict) and (kept.get("files") or kept.get("comment")) for kept in data.values()):
        return said                                    # off for every PR here, nothing said before: no clone, no fetch
    before, first = json.dumps(data, sort_keys=True), not data.get("_seen")
    if forget:
        numbers = {str(pr["number"]) for pr in prs}
        for key in [key for key in data if not key.startswith("_") and key not in numbers]:
            del data[key]
    default = default_branch(config, repo, data) if prs else None
    if prs and not any(pr.get("base") == default for pr in prs):   # renamed since? asked again, once per check
        data.pop("_default", None)
        default = default_branch(config, repo, data)
    candidates = [pr for pr in prs if pr.get("base") == default and not pr.get("draft")]   # a draft keeps its record
    said_before = lambda pr: (data.get(str(pr["number"])) or {}).get("files") or (data.get(str(pr["number"])) or {}).get("comment")
    others = [pr for pr in prs if pr.get("base") != default and said_before(pr)]
    for pr in others:                                  # its base changed: no longer ours to say
        said += gone(config, repo, data, pr, posts, queue)
    if not candidates:
        if json.dumps(data, sort_keys=True) != before:
            save(config, repo["name"], data)
        return said
    where = os.path.join(config["state_dir"], "checkouts", repo["name"])
    main = None
    if os.path.isdir(os.path.join(where, ".git")):
        rebase.AUTH.clear()
        rebase.AUTH.update(rebase.auth(where, repo))
        code, out, _ = rebase.git(where, "ls-remote", "origin", f"refs/heads/{default}", timeout=60)
        main = out.split()[0] if code == 0 and out.split() else None
        if main and all(((data.get(str(pr["number"])) or {}).get("main"), (data.get(str(pr["number"])) or {}).get("head"))
                        == (main, pr["head"]) for pr in candidates):
            if json.dumps(data, sort_keys=True) != before:
                save(config, repo["name"], data)
            return said                               # nothing moved: no fetch
    where = clone(config, repo)                        # pr-watch's own clone, fetched; never yours
    rebase.AUTH.clear()
    rebase.AUTH.update(rebase.auth(where, repo))
    code, main, _ = rebase.git(where, "rev-parse", "--verify", "-q", f"refs/remotes/origin/{default}")
    if code or not main:                               # an empty repo: nothing to merge into
        return said
    data["_seen"] = True
    for pr in candidates:
        number, head = int(pr["number"]), pr["head"]
        old = data.get(str(number)) or {}
        if (old.get("main"), old.get("head")) == (main, head):
            if not old.get("files") and old.get("comment") and posts:   # its delete failed before: again
                said += gone(config, repo, data, pr, posts, queue)
            continue
        files = trial(where, main, head) if have(where, head, number) else None
        if files is None:                             # not fetched, or git cannot tell: again once main or it moves
            data[str(number)] = dict(old, main=main, head=head)
            continue
        stamp = prwatch.clock().strftime(prwatch.STAMP)
        if not files:
            data[str(number)] = dict(old, main=main, head=head, files=[], at=stamp)
            if old.get("files") or old.get("comment"):
                said += gone(config, repo, data, pr, posts, queue)
            continue
        base = rebase.git(where, "merge-base", main, head, timeout=60)[1] or main
        after, lines = merges_after(where, base, main, files), size_in(where, base, head, files)
        key = f"{head} {','.join(sorted(files))}"
        data[str(number)] = dict(old, main=main, head=head, base=base, files=files, after=after, lines=lines, at=stamp,
                                 author=pr.get("author"))
        if old.get("done") == key or first:
            data[str(number)]["done"] = key if not first else old.get("done")
            continue                                  # the same conflict on the same head: nothing new
        mine = bool(pr.get("mine"))
        if not mine and prwatch.pr_settings(config, repo, pr.get("author"))["review_level"] == "none":
            data[str(number)]["done"] = key           # Not reviewed: nothing at all
            continue
        data[str(number)]["done"] = key
        line = f"PR {number} ({lines} lines): {event_text(files, after)}"
        if not wanted(config, repo, pr.get("author"), mine):
            decision = "no conflict pass (off)"
        elif not background_on:
            decision = "no conflict pass (automatic review off)"
        else:
            auto, decision = prwatch.review_decision(config, repo, lines)
            why = "auto" if auto else "hours" if decision.startswith(prwatch.OUTSIDE) else None
            if auto:
                prwatch.count_auto(config)
            if why and queue:
                queue(repo, number, lines, why, {"head": head, "main": main, "files": files, "after": after},
                      mine)
            decision = "conflict pass" + ("" if auto else f" {decision}")
        if log:
            log(f"{repo['name']} {line} · review: {decision}")
        said.append(f"{repo['name']} PR {number}: {event_text(files, after)}: {decision}")
    if json.dumps(data, sort_keys=True) != before:
        save(config, repo["name"], data)
    return said


def gone(config, repo, data, pr, posts, queue):
    """The conflict of this PR is gone (or no longer against main): its comment deleted, your card's suggestions
    dropped, its pass taken off the queue. Changes data in place; returns what to say."""
    number = int(pr["number"])
    old, said = data.get(str(number)) or {}, []
    if queue:
        queue(repo, number, None, None, True, bool(pr.get("mine")))
    kept = dict(old, files=[], done=None, after=[])
    kept.pop("suggested", None)
    comment = old.get("comment") or {}
    if comment.get("id") and posts:
        try:
            delete_comment(repo, comment["id"])
            kept.pop("comment", None)
            said.append(f"{repo['name']} PR {number}: no conflict with main any more: suggestion comment deleted")
        except Exception as failure:
            said.append(f"{repo['name']} PR {number}: suggestion comment not deleted: {prwatch.one_line(failure, 160)}")
    elif old.get("files"):
        said.append(f"{repo['name']} PR {number}: no conflict with main any more")
    data[str(number)] = kept
    return said


def delete_comment(repo, comment_id):
    prwatch.gh(repo["host"], "api", "-X", "DELETE", f"repos/{repo['repo']}/issues/comments/{int(comment_id)}")


def still_due(config, repo, entry):
    """Just before a queued conflict pass starts: None when it is no longer due (the conflict is gone or another one
    replaced it, the PR moved on, the setting is off now), else ""."""
    conflict = entry.get("conflict") or {}
    now = record(config, repo["name"], entry["pr"])
    if not now.get("files") or now.get("head") != conflict.get("head") \
            or sorted(now.get("files") or []) != sorted(conflict.get("files") or []):
        return None
    author = repo["me"] if entry.get("private") else now.get("author")
    if not prwatch.pr_settings(config, repo, author)["suggest_conflicts"]:
        return None
    return ""


# ---------- the session ----------

PROMPT = """Suggest how to resolve the conflicts of PR {pr} of {full} ({url}) with main: one short pass, then stop. \
pr-watch started this session in the background (tmux session {name}); its session id is {session}. {whose}
It runs in don't-ask mode: each Bash call is one plain command with its values written in (no ;, &&, $(...)).
1. Run {watch} conflict-start {repo} {pr} {session}: per conflicting file it prints the PR's change, main's change \
since the PR's base, and the conflict hunks of the merge. Read more of the repo with Read, Grep and Glob when needed.
2. Write {file} with the Write tool: for each conflicting file a line "## <path>", then one line "PR:" (what the PR \
changes there), one line "main:" (what main changed), then "Suggested resolution:" and a short code block of the \
resolved lines. Plain words; suggestions only, the author decides. No other text.
3. Run {watch} conflict-end {repo} {pr} {session} ({where}).
To stop early: {watch} conflict-end {repo} {pr} {session} --none.
The pass has {limit} minutes. When it is done, say so in one line and wait; this window closes {stay} minutes after."""


def prompt(config, repo, number, session, name, own, private, limit, stay):
    watch = shlex.quote(os.path.join(os.path.dirname(os.path.abspath(__file__)), "watch-prs.py"))
    return PROMPT.format(pr=number, full=repo["repo"], url=prwatch.pr_url(repo, number), name=name, session=session,
                         whose="This PR is your person's own: nothing goes to GitHub." if private else
                         "No lock, no review, no approval: one comment on the PR.",
                         watch=watch, repo=repo["name"], file=shlex.quote(os.path.join(own, FILE_NAME)),
                         where="it keeps them on the My PRs card" if private else "it posts them as one PR comment",
                         limit=limit, stay=stay)


def allowed_tools(own, spelled):
    """The session's whole list: the two commands, reading, and writing only in its own folder."""
    watch = os.path.join(os.path.dirname(os.path.abspath(__file__)), "watch-prs.py")
    return (["Read", "Grep", "Glob"]
            + [f"Bash({start} {step} *)" for start in spelled(watch) for step in ("conflict-start", "conflict-end")]
            + [f"Edit(/{own}/**)", f"Write(/{own}/**)"])


def hunks(text):
    """The conflict hunks of a merged file (its <<<<<<< ... >>>>>>> blocks), each with CONTEXT lines around."""
    lines, keep = text.splitlines(), set()
    for index, line in enumerate(lines):
        if line.startswith("<<<<<<<"):
            end = next((n for n in range(index, len(lines)) if lines[n].startswith(">>>>>>>")), len(lines) - 1)
            keep.update(range(max(0, index - CONTEXT), min(len(lines), end + CONTEXT + 1)))
    shown, last = [], None
    for index in sorted(keep):
        if last is not None and index != last + 1:
            shown.append("...")
        shown.append(f"{index + 1:>5}  {lines[index]}")
        last = index
    return "\n".join(shown)


def cut(text):
    lines = text.splitlines()
    return "\n".join(lines[:MAX_PRINT] + ([f"... {len(lines) - MAX_PRINT} more lines"] if len(lines) > MAX_PRINT else []))


def start_info(config, repo, number, own):
    """conflict-start: what the session needs, printed. 0, or 3 when nothing is in conflict any more."""
    now = record(config, repo["name"], number)
    files, main, head = now.get("files") or [], now.get("main"), now.get("head")
    if not files or not main or not head:
        print(f"PR {number} has no conflict with main now: stop with conflict-end --none.")
        return 3
    where = os.path.join(config["state_dir"], "checkouts", repo["name"])
    rebase.AUTH.clear()
    rebase.AUTH.update(rebase.auth(where, repo))
    base = now.get("base") or rebase.git(where, "merge-base", main, head)[1]
    code, out, _ = rebase.git(where, "merge-tree", "--write-tree", "--no-messages", main, head, timeout=120)
    tree = out.splitlines()[0] if out else ""
    print(f"PR {number} of {repo['repo']}: head {head[:12]}, main {main[:12]}, the PR's base on main {base[:12]}.")
    print(f"In conflict: {', '.join(files)}." + (f" Merged into main since: {', '.join(now['after'])}."
                                                    if now.get("after") else ""))
    try:                                              # an older pass's file is never posted again
        os.remove(os.path.join(own, FILE_NAME))
    except OSError:
        pass
    print(f"Write the suggestions to: {os.path.join(own, FILE_NAME)}\n")
    for name in files:
        print(f"=== {name}\n--- the PR's change (git diff {base[:7]}..{head[:7]})")
        print(cut(rebase.git(where, "diff", "--no-color", f"{base}..{head}", "--", name, timeout=60)[1]) or "(none)")
        print(f"--- main's change since the PR's base (git diff {base[:7]}..{main[:7]})")
        print(cut(rebase.git(where, "diff", "--no-color", f"{base}..{main}", "--", name, timeout=60)[1]) or "(none)")
        merged = rebase.git(where, "show", f"{tree}:{name}", timeout=60)[1] if tree and code in (0, 1) else ""
        print("--- the merge's conflict hunks (line numbers of the merged file)")
        print(cut(hunks(merged)) or "(the file itself conflicts: deleted on one side, or added on both)")
        print()
    return 0


def read_file(own, files):
    """(text, problem): the session's suggestions file, checked: one "## <path>" per conflicting file."""
    try:
        with open(os.path.join(own, FILE_NAME)) as source:
            text = source.read().strip()
    except OSError:
        return None, f"no file {os.path.join(own, FILE_NAME)}: write it first"
    if not text:
        return None, "the suggestions file is empty"
    named = {line[3:].strip().strip("`") for line in text.splitlines() if line.startswith("## ")}
    missing = [name for name in files if name not in named]
    if missing:
        return None, f"no \"## <path>\" section for {', '.join(missing)}"
    return text, None


def comment_body(text, now):
    after = f" after {', '.join(now['after'])} merged" if now.get("after") else ""
    return "\n".join([MARKER, f"**Conflicts with main**{after}: suggestions to resolve them; the author decides.", "",
                      text, "", f"_pr-watch, for head {now['head'][:7]} on main {now['main'][:7]}._"])


def end(config, repo, number, own, private, none=False):
    """conflict-end: (exit code, message). Your PR: the suggestions kept for the card; else one comment posted, the
    earlier one deleted. --none: nothing kept or posted."""
    if none:
        return 0, "conflict pass ended; nothing posted"
    now = record(config, repo["name"], number)
    files = now.get("files") or []
    if not files:
        return 0, "no conflict with main any more: nothing posted"
    text, problem = read_file(own, files)
    if problem:
        return 1, problem
    stamp = prwatch.clock().strftime(prwatch.STAMP)
    if private:
        update(config, repo["name"], number, suggested={"text": text, "files": files, "head": now["head"],
                                                        "main": now["main"], "after": now.get("after") or [],
                                                        "at": stamp})
        prwatch.log_action(config["state_dir"], f"{repo['name']} PR {number}: conflict suggestions kept on its card")
        return 0, "suggestions kept on the My PRs card; nothing went to GitHub"
    problem = prwatch.login_problem(repo["host"], repo["me"])
    if problem:
        return 1, problem
    old = earlier(repo, number, (now.get("comment") or {}).get("id"))
    posted = prwatch.gh(repo["host"], "api", "-X", "POST", f"repos/{repo['repo']}/issues/{number}/comments",
                        "-f", f"body={comment_body(text, now)}") or {}
    update(config, repo["name"], number, comment={"id": posted.get("id"), "files": files, "head": now["head"],
                                                  "at": stamp})
    for comment_id in old:
        try:
            delete_comment(repo, comment_id)
        except Exception as failure:
            prwatch.log_action(config["state_dir"], f"{repo['name']} PR {number}: older suggestion comment not "
                                                    f"deleted: {prwatch.one_line(failure, 160)}")
    prwatch.log_action(config["state_dir"], f"{repo['name']} PR {number}: conflict suggestions posted"
                                            + (" (replacing the earlier comment)" if old else ""))
    return 0, "suggestions posted as one PR comment" + (", the earlier one deleted" if old else "")


def earlier(repo, number, known=None):
    """The ids of the suggestion comments of yours already on the PR (MARKER), also one whose id was lost (a PR that
    was a draft for a while); with the one the record names."""
    found = prwatch.gh(repo["host"], "api", f"repos/{repo['repo']}/issues/{int(number)}/comments?per_page=100") or []
    ids = [c.get("id") for c in found if isinstance(c, dict) and str(c.get("body") or "").startswith(MARKER)
           and (c.get("user") or {}).get("login") == repo["me"] and c.get("id")]
    return list(dict.fromkeys(([known] if known else []) + ids))


def card(config, repo_name, number, head):
    """Your PR's card: {branch, files, after, main, at, suggestions (text or None), suggestedAt} while it conflicts
    at this head."""
    data = load(config, repo_name)
    now = data.get(str(number)) or {}
    if not now.get("files") or now.get("head") != head:
        return None
    kept = now.get("suggested") or {}
    same = kept.get("head") == head and sorted(kept.get("files") or []) == sorted(now["files"])
    return {"branch": data.get("_default") or "main", "files": now["files"], "after": now.get("after") or [], "main": (now.get("main") or "")[:7],
            "at": now.get("at"), "suggestions": kept.get("text") if same else None,
            "suggestedAt": kept.get("at") if same else None}


if __name__ == "__main__":
    sys.exit(__doc__)
