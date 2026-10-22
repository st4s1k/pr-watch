"""A ticket's parts: PR Watch's own session in each other watched repo its plan names ("Also in: <repo>: <change>",
plan.py), beside the story's session, same ticket. After each check (follow()), for each story whose session holds a
ticket: once the plan is at step "planned", each such repo PR Watch watches gets a session of its own (begin(): its
record "<STORY>@<repo>" in starts.json, the story's choice of Fully automatic with it); Build it said on the story
reaches each part (start.build_parts()); one that ended while the story's session started again, or crashed or failed
once in this run of it, starts again (again()); one ends with the story's session, once the story's session is on
another ticket or in its repo, once the ticket left you before the push, or once its own PR merged (end()). With
"Merges first: <repo>", the others' PRs wait for that repo's PR to merge from the moment one of them opens (order(),
bin/waits/after.py); each such wait is settled from GitHub at each check (settle()). A repo PR Watch does not watch
stays the plan's "Also needs:" (a ticket for it). Each act is one line in actions.log.

Why: the maintainer, 2026-10-22, on a ticket whose second repo's change went to their own session by hand: "it
should've been a ticket subtask or something auto flow"."""
from __future__ import annotations

import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from core import clock  # noqa: E402
from core.host import Host  # noqa: E402
from tickets import pick, prs, start, starts, storywork, subtasks, work  # noqa: E402
from waits import api as waits  # noqa: E402

BROKE = "My tickets' sessions in a second repo broke"  # its failure in the Errors panel (api.follow())
FROM = work.STEPS.index("planned")                     # a plan this far on starts its parts
STORY_ENDED = "the story's session ended"              # a part's ends, in its record and in actions.log
MOVED_ON = "the story's session is on {key} now"
SAME_REPO = "the story's session works in {repo} now"
STOPPED = "its ticket stopped before the push: {why}"
MERGED = "its PR #{number} merged"


def follow(host: Host, state_dir: str, acts: start.Acts, reads: prs.Reads) -> None:
    """After each check: each story's parts ended, started, told Build it, started again and kept in order; then
    each wait for another PR settled from GitHub."""
    config = start.config_of(host, state_dir)
    for story, record in starts.kept(state_dir).items():
        if not isinstance(record, dict) or not record.get("key"):
            continue
        said = storywork.said(state_dir, story, record)   # a story built as itself: its subtask's plan
        every = starts.parts(state_dir, story)
        running = any(one.get("state") in starts.RUNNING for one in [record, *every.values()])
        end(host, config, state_dir, acts, reads, story, record, said, every)
        have = {repo: part for repo, part in starts.parts(state_dir, story).items() if part.get("key") == said["on"]}
        begin(host, config, state_dir, acts, story, record, said, have)
        if record.get("build") and record.get("state") == "started":
            start.build_parts(host, config, state_dir, acts, story, start.BUILD_IT.format(key=said["on"]))
        again(host, config, state_dir, acts, reads, story, record, said, have)
        if running:                                       # a ticket done with: no look at GitHub
            order(host, config, state_dir, reads, record, said, starts.parts(state_dir, story))
    settle(host, config, state_dir, reads)


def begin(host: Host, config: dict, state_dir: str, acts: start.Acts, story: str, record: dict, said: dict,
          have: dict) -> None:
    """A session in each watched repo the ticket's plan names, other than the story's, not started before: once the
    plan is at "planned" or later (never "done") while the story's session runs."""
    step = said.get("step")
    if step not in work.STEPS or work.STEPS.index(step) < FROM or step == work.DONE:
        return
    now, name = host.clock().strftime(clock.STAMP), record.get("name") or f"{story} · Implementing"
    for also in (said.get("plan") or {}).get("also") or []:
        repo = also["repo"]
        if repo in have or not _may_run(config, record, said, repo):
            continue
        part = {"key": said["on"], "title": record.get("title") or "", "repo": repo, "part": True,
                "change": also["change"], "first": {"repo": record.get("repo"), "name": name}, "state": "starting",
                "at": now, "since": now, "why": f"the plan of {name} names a change here",
                **{field: record[field] for field in ("full", "build") if field in record}}
        if starts.claim(state_dir, starts.unit(story, repo), part):
            acts.launch(config, starts.unit(story, repo))
            host.log(state_dir, f"{said['on']}: its plan names a change in {repo}: PR Watch starts its session "
                                "there")


def _may_run(config: dict, record: dict, said: dict, repo: str) -> bool:
    """True when a part may start in `repo` now: the story's session runs, in another repo, the ticket not stopped
    before its push, the repo watched."""
    return record.get("state") == "started" and repo != record.get("repo") and not said.get("stopped") \
        and bool(pick.watched(config, repo))


def again(host: Host, config: dict, state_dir: str, acts: start.Acts, reads: prs.Reads, story: str, record: dict,
          said: dict, have: dict) -> None:
    """A part that ended or failed, its PR not merged, starts again once the story's session started after it (a
    Resume after Stop or a crash of the story's), or once per run of the story's session after it crashed or failed;
    only where a part may start (_may_run())."""
    for repo, part in have.items():
        if not _may_run(config, record, said, repo):
            continue
        resumed = (record.get("at") or "") > (part.get("at") or "")
        crashed = (part.get("crashed") or part.get("state") == "failed") and part.get("retried") != record.get("at")
        if part.get("state") not in ("ended", "failed") or part.get("merged") or not (resumed or crashed):
            continue
        unit, merged = starts.unit(story, repo), _merged(config, reads, part)
        if merged:                                        # it merged while it was down: nothing to start
            starts.settle(state_dir, unit, part, dict(part, merged=True))
            continue
        if starts.claim(state_dir, unit, dict(part, state="starting", at=host.clock().strftime(clock.STAMP),
                                              retried=record.get("at"), crashed=False,
                                              **{field: record[field] for field in ("full", "build")
                                                 if field in record})):
            acts.launch(config, unit)
            host.log(state_dir, f"{part['key']}: PR Watch starts its session in {repo} again")


def end(host: Host, config: dict, state_dir: str, acts: start.Acts, reads: prs.Reads, story: str, record: dict,
        said: dict, every: dict) -> None:
    """A part's session ends once the story's no longer runs, works on another ticket or in the part's repo, once the
    ticket left you before the push, or once its own PR merged."""
    for repo, part in every.items():
        if part.get("state") != "started":
            continue
        why, merged = _ends(config, reads, record, said, repo, part)
        if not why:
            continue
        ended = dict(part, state="ended", error=why, at=host.clock().strftime(clock.STAMP),
                     **({"merged": True} if merged else {}))
        if starts.settle(state_dir, starts.unit(story, repo), part, ended):
            acts.close(config, part, why)
            host.log(state_dir, f"{part['key']}: PR Watch's session on it in {repo} ended: {why}")


def _ends(config: dict, reads: prs.Reads, record: dict, said: dict, repo: str, part: dict) -> tuple:
    """(why the part's session ends now, "" while it goes on; True when its PR merged)."""
    if record.get("state") not in starts.RUNNING:
        return STORY_ENDED, False
    if part.get("key") != said["on"]:
        return MOVED_ON.format(key=said["on"]), False
    if repo == record.get("repo"):
        return SAME_REPO.format(repo=repo), False
    if said.get("stopped"):
        return STOPPED.format(why=said["stopped"]), False
    found = _merged(config, reads, part)
    return (MERGED.format(number=found["number"]), True) if found else ("", False)


def _newest(config: dict, reads: prs.Reads, repo_name: str | None, key: str, since: str = "") -> dict | None:
    """prs.newest() of ticket `key`'s PR in that repo, opened after `since`; None in a repo no longer watched."""
    repo = pick.watched(config, repo_name)
    return reads.newest(repo, key, since) if repo else None


def _merged(config: dict, reads: prs.Reads, part: dict) -> dict | None:
    """The part's PR once it merged (one opened after its first claim), else None."""
    found = _newest(config, reads, part.get("repo"), part["key"], part.get("since") or part.get("at") or "")
    return found if found and found["state"] == "merged" else None


def order(host: Host, config: dict, state_dir: str, reads: prs.Reads, record: dict, said: dict, every: dict) -> None:
    """With the plan's "Merges first: <repo>": each other repo's open PR of the ticket waits for that repo's PR to
    merge (waits.after_keep(); "<repo>" while it has none yet), kept once, from when it opens."""
    first, key = (said.get("plan") or {}).get("first"), said["on"]
    have = {repo: part for repo, part in every.items() if part.get("key") == key}
    if not first or not have:
        return
    since = min(part.get("since") or "" for part in have.values())   # the first part's claim: after the plan
    found = {repo: _newest(config, reads, repo, key, part.get("since") or "") for repo, part in have.items()}
    found[record.get("repo")] = subtasks.pr_of(config, state_dir, dict(record, key=key), reads)
    if first not in found:
        return
    head = found[first]
    if head and head["state"] != subtasks.OPEN:
        return                                            # it merged or closed before any other opened: no order
    after, at = f"{first}#{head['number']}" if head else first, host.clock().strftime(clock.STAMP)
    for repo, pr in found.items():
        if repo != first and pr and pr["state"] == subtasks.OPEN:
            waits.after_keep(state_dir, f"{repo}#{pr['number']}", after, key, at, since)


def settle(host: Host, config: dict, state_dir: str, reads: prs.Reads) -> None:
    """Each wait for another PR, as GitHub has its ticket's newest PR in the first repo now (opened after the wait's
    "since"): it takes its number, and goes once it merged (waits.after_settle())."""
    waits.after_settle(state_dir, host.log, lambda repo, key, since: _newest(config, reads, repo, key, since))


def card(state_dir: str, story: str, key: str) -> list:
    """The parts of ticket `key` (the one the story's session works on) for its card: [{"repo", "state", "why"}], by
    repo; "why": how it ended, "" while it runs."""
    return [{"repo": repo, "state": part.get("state") or "", "why": part.get("error") or ""}
            for repo, part in sorted(starts.parts(state_dir, story).items()) if part.get("key") == key]
