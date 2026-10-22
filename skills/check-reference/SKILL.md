---
name: check-reference
description: Answer questions from the reference repos in the pr-watch config (reference_repos, e.g. an architecture repo with decision records, per-service docs, event schemas and OpenAPI contracts, or a shared platform library), always at their latest main, fetched first, never from the local folder's files. Use when asked to check the architecture, read the ADRs or decision records, look up an event schema or an API contract, find which service owns something, or whether the reference repos are up to date.
when_to_use: User asks to "check the architecture", "consult the reference repos", "read the ADRs", "what does the decision record say", "what does the event schema say", "what does the API contract say", "which service owns X", "is the architecture up to date", or "fetch the reference repos". Any question whose answer depends on a reference repo.
allowed-tools: Bash(~/.claude/skills/check-reference/refs.sh *)
metadata:
  skill-docs-version: "1"
---

<!-- From PR Watch. This is your copy: edits made here stay. An update merges them with the new release; when
     both changed the same lines, yours stays and the release's goes next to it as <file>.new, named in the
     dashboard's Errors panel. For everyone: change skills/check-reference/ in the pr-watch repository. -->

Answers from the reference repos come from their latest `main` on the server, never from what the local folder
holds. Why: a local checkout was once found 3 days behind GitHub, and whatever was read from it was out of date.
The folders may also hold the person's own work, so nothing here pulls, checks out, resets, stashes or edits
there: `refs.sh` fetches only `origin/<default branch>` and reads it at the commit that fetch recorded.

```bash
REFS=~/.claude/skills/check-reference/refs.sh      # bin/refs.py of the pr-watch repo (its README)
$REFS sync                                         # 1. first: git fetch each repo, one line each
$REFS status                                       # the repos, the commit read, the last fetch, the last failure
$REFS ls <repo> [<dir>]                            # 2. a folder's names ("/" after a folder)
$REFS grep [-i] [-l] <pattern> [<repo>] [-- <path>...]   # search: <repo>:<path>:<line>:<text>
$REFS show <repo> <path>                           # 3. one file
$REFS permalink <repo> <path> [<line>|<a>-<b>]     # the link to cite, at the commit read
```

`<repo>` is the folder's name, as `status` prints it. The repos are set in pr-watch: dashboard ⚙ Settings →
Reference repos (`reference_repos` in its `config.json`). Settings also shows each one's last fetch and has
**Fetch now**.

## 1. Fetch first

Run `$REFS sync` before the first read, and again when a question comes back later in the session. Each line
says `<repo>: main at <sha>` when its fetch worked. When one failed (exit 1; its line says why: offline, no
access, a moved remote), go on with what is there and say so in the answer: "platform: fetch failed (<why>);
read main at def5678 as of 2026-09-23 10:01 UTC". Every statement that rests on that repo carries that
"as of".

Read only through `$REFS`. Never `cat`, `Read` or `grep` the folder itself: it holds the checked-out branch
and the person's local edits, not main. Never `git pull`, `checkout`, `reset` or `stash` there.

## 2. Find the right place

Reference repos have no common layout. `ls` the root, then the folder that looks right, before trusting a file
name you expect. Typical homes:

- decision records: `adr/`, `adrs/`, `decisions/`, `docs/adr/`, numbered files like `0042-<title>.md`, often
  one set per area (business, platform);
- per-domain or per-service docs: one folder per domain with the same numbered set (status, context, data
  model, service design, flows, deployment, event registry, quality attributes);
- HTTP contracts: `api/*.yaml`, `openapi*.yaml` or `.json`;
- event schemas: JSON Schema or Avro files under `schemas/`, often in the platform library rather than the
  architecture repo, next to a registry config and a changelog.

Two traps that cost real time:

- **A doc set is not always complete.** One domain may have no event registry and list its events inside its
  service design. When an event, a field or a service is not where you expected it, `grep` its name across
  every reference repo: the consuming side often describes a producer the producing side never wrote down.
- **The architecture repo gives the intent; the schema repo gives the contract.** A field list and its meaning
  may live in the architecture docs while the payload's real schema lives in the platform library. They drift.
  Read both and say which one you read.

## 3. Answer with the source

*Lead with the answer, then the evidence, each fact linked at the commit read.*

- Lead with the answer, then the evidence: each fact with the file it comes from, linked at the commit read
  (`$REFS permalink <repo> <path> <line>`), never at a branch name (it moves).
- Name the commit once: "architecture main at abc1234, fetched 2 min ago" (`$REFS status`).
- **Released or registered?** Do not take a ticket's word for it. A schema or an API version on main that
  its changelog lists as released has been released; check the release pipeline on main for what a release
  does (publishes, registers) and for anything it skips.
- **A service's own repo beats the reference copy on wire contracts.** Copies of a service's OpenAPI in an
  architecture repo go stale. For "what does the service accept today", read the service's own spec or code;
  use the reference repo for intent, ownership and decisions, and say so when the two disagree.

## This skill is unfinished on purpose

It is a record of what has been learned so far, not a fixed specification, and Claude should edit it during a
session rather than at the end of one. Update it the moment a pattern shows itself:

- **The user corrects the same thing twice.** One correction is a mistake; the second is a missing rule. Write
  the rule down, with the reason, so the third correction never has to happen.
- **A step turns out to be wrong, incomplete or in the wrong order** — fix the step, do not work around it.
- **Something cost real time to work out** — a non-obvious gotcha, a tool that needed a specific flag, a check
  that had to be read before it could be trusted. That belongs here while it is still fresh.
- **A decision was taken and an alternative rejected.** Record the rejected one and why, or it will be proposed
  again in a later session.
- **The user states a preference about how the work is done**, not just what the work is. That is a standing
  instruction and outlives the task.

**You have standing permission to edit this file at any time — do not ask first.** The user has said so
explicitly; treating each edit as something to be approved is the failure mode this section exists to prevent.
Edit it mid-session, the moment the pattern shows, not in a tidy-up at the end.

Write the rule plus its reason — a rule whose reason is missing gets dropped the first time it is inconvenient.
Say plainly, in the reply, that the skill was updated and what changed, so the user can veto it. Two things are
still worth raising rather than deciding alone: a new rule that contradicts one already written here, and
anything that would rewrite an instruction the user gave in their own words.
