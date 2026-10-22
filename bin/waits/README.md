# waits

A story can wait for someone outside GitHub: a question to a teammate on Slack, an answer in Jira. A mark on the
story, *"Waits for Lena: which markets count as void?"*, makes the PR it was set on and your open PRs stacked on it
(their base chain reaches it) amber on My PRs and the menu-bar panel, and Merge holds them (*"held: waits for
Lena"*) until it is cleared; set for the whole story (`--story`, the form's **The whole story**), every PR of yours
on it. The other PRs of the story go on. Review, Fix and Push go on. A mark on you (who is "you", your login, your
GitHub name or its first word) is your move: **Your go**, its what the card's one sentence, Merge *"held: your go"*.

It is set by any session or tool, `pr-watch-ctl.sh wait <repo> <pr> "<who>" "<what>" [--link <url>] [--story]` and
`unwait <repo> <pr>` (`bin/waitmark.py`), or on the card: its ⋯ menu's **Waits for someone…** opens a small form
(who, what, link, and **This PR and the ones on it** or **The whole story**; the Mac only), and the mark's line in the card's **Waits** part has **Clear** (the phone too). Each change is
one line in actions.log, as settings.log says a change: *"api PR 196: wait mark of API-3937: none → waits for Lena:
which markets count as void? (API-12: pr-watch-ctl.sh wait)"*. A mark goes when it is cleared, once no open PR of
yours is on its story, or once the PR it was set on is not open. A mark kept from before 2026-10-16 names no PR: it
holds the whole story.

The story is the PR's ticket, as one dev session per ticket keys it (`bin/ticketsession.py` `of_pr()`); a PR with no
ticket is its own (`<repo>#<PR>`). The top finds it (`bin/waitmark.py`); this feature only keeps the marks. While
Jira is still asked for a subtask's story, the command refuses, the card offers no form, and no mark goes: a mark
kept under the subtask would cover that PR alone.

A PR can also wait for another PR of its ticket, in another repo: the plan's `Merges first: web` (PR Watch's own
sessions on the ticket, `bin/tickets/parts.py`) keeps `team-repo#118` after `web#45` once both are open. Its card's
point 4 says *"Waits for web #45 to merge"* and Merge holds it (*"held: waits for web #45 to merge"*). It goes at the
check that sees #45 merged, one line in actions.log. Kept before web has a PR, it says *"web's PR"* until one opens. #45 closed unmerged: *"web #45 closed unmerged"*, yours, with
**Clear** on the card's **Waits** part.

## What it takes

- From core: `core.files` (its file, one entry per ticket under its lock), `core.clock` (the stamp of a mark set on
  the card).
- From the host: `clock`, `log` (actions.log), and the routes point.
- From the top, as arguments: the PR's ticket and the keys it goes by (`bin/waitmark.py`), who set it as the card
  says it (a session's name, "you"), the PR and place its actions.log line names, and the names you go by (your
  login, your GitHub name: a mark on one of them is yours).

## What it gives

| Name | What it does |
|---|---|
| `register` | hooks `routes`: `POST /api/waits/set`, `/api/waits/clear` and `/api/waits/after/clear` (the card's form, its Clear, and the Clear of a PR it waits for) |
| `read(state_dir)` | `{ticket: mark}` |
| `of(marks, keys)` | `(ticket, mark)` of the first of a PR's ticket keys that has one (its story first), else None |
| `holds(mark, repo, number, mine)` | whether the mark holds the PR: a story mark every PR; else the PR it was set on and each PR whose base chain reaches it (`mine`: your open PRs in that repo, number, branch, base) |
| `put(state_dir, log, place, ticket, said, by, at)` | sets a ticket's mark from `{who, what, link, story}` and logs it; without `story` it holds the PR of `place` and the PRs on it: `(mark, "")`, or `(None, what is wrong)` (who and what needed, a link only http or https) and nothing changed; `place`: `(repo, PR, where)` |
| `clear(state_dir, log, place, ticket)` | clears it and logs it; the mark it had, or None (no line) |
| `forget(state_dir, open_tickets, open_prs)` | the marks of tickets no open PR of yours is on go, and those set on a PR not in `open_prs` (`"<repo>#<PR>"`); the tickets dropped |
| `after_keep(state_dir, pr, first, key, at, since)` | PR `pr` waits for `first` to merge (`"<repo>#<PR>"` each, or `"<repo>"` before its PR opens, of ticket `key`, a PR opened after `since`); True when kept now, False when it waits already |
| `after_of(state_dir, pr)` | `{"pr": "web #45", "closed"}` of the PR it waits for, or None |
| `after_settle(state_dir, log, look)` | each wait, its first repo looked at (`look(repo, ticket, since)`: that repo's newest PR of the ticket opened after `since`, `{number, state}` or None), takes its number, goes once it merged (one line each), and is kept `"closed"` while it is closed unmerged |
| `after_forget(state_dir, open_prs)` | the waits of PRs not in `open_prs` (`"<repo>#<PR>"`) go; those dropped (`bin/waitmark.py`, at each check) |
| `after_clear(state_dir, log, pr)` | Clear: it waits for no other PR now, one line; the entry it had, or None |
| `card(ticket, found, you)` | a card's `"wait"`: `{"ticket" (None while Jira is asked), "mark": None or {who, what, link, linkName, by, at, ticket, pr, yours}}` (`pr`: None for a story mark; `yours`: its who is "you" or one of `you`, the names you go by, or a name's first word) |
| `waits_for(mark)` | who a card's mark waits for: `"you"` when it is yours, else its who; None for no mark (Merge's and the checklist's `waitsFor`) |
| `FILE`, `SET`, `CLEAR`, `AFTER_CLEAR` | its file's name, its three addresses (`POST /api/waits/after/clear {"repo", "pr"}`: the Clear of a PR it waits for that closed unmerged) |

## The files it owns

- `<state_dir>/waits.json` (and its `.lock`): `{"<ticket>": {who, what, link, by, at, pr}}` (`pr`: `"<repo>#<PR>"` it was set on; none for the whole story).
- `<state_dir>/after.json` (and its `.lock`): `{"<repo>#<PR>": {after, key, at, since, closed}}` (`after`: the `"<repo>#<PR>"` it merges after, or `"<repo>"` before that repo's PR opens). An entry whose own PR is no longer open goes with `forget`.

## Its parts

| File | Job |
|---|---|
| `api.py` | the names others may use, `register` |
| `marks.py` | its file: a mark made, set, cleared, found, forgotten; the PRs it holds |
| `words.py` | a mark in words: its state, its link's name, its line in actions.log |
| `after.py` | its file of PRs that merge after another: kept, settled at a check, cleared |
| `routes.py` | the card's three addresses |
