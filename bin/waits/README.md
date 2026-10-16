# waits

A story can wait for someone outside GitHub: a question to a teammate on Slack, an answer in Jira. A mark on the
story, *"Waits for Lena: which markets count as void?"*, makes the PR it was set on and your open PRs stacked on it
(their base chain reaches it) amber on My PRs and the menu-bar panel, and Merge holds them (*"held: waits for
Lena"*) until it is cleared; set for the whole story (`--story`, the form's **The whole story**), every PR of yours
on it. The other PRs of the story go on. Review, Fix and Push go on.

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

## What it takes

- From core: `core.files` (its file, one entry per ticket under its lock), `core.clock` (the stamp of a mark set on
  the card).
- From the host: `clock`, `log` (actions.log), and the routes point.
- From the top, as arguments: the PR's ticket and the keys it goes by (`bin/waitmark.py`), who set it as the card
  says it (a session's name, "you"), and the PR and place its actions.log line names.

## What it gives

| Name | What it does |
|---|---|
| `register` | hooks `routes`: `POST /api/waits/set` and `/api/waits/clear` (the card's form and its Clear) |
| `read(state_dir)` | `{ticket: mark}` |
| `of(marks, keys)` | `(ticket, mark)` of the first of a PR's ticket keys that has one (its story first), else None |
| `holds(mark, repo, number, mine)` | whether the mark holds the PR: a story mark every PR; else the PR it was set on and each PR whose base chain reaches it (`mine`: your open PRs in that repo, number, branch, base) |
| `put(state_dir, log, place, ticket, said, by, at)` | sets a ticket's mark from `{who, what, link, story}` and logs it; without `story` it holds the PR of `place` and the PRs on it: `(mark, "")`, or `(None, what is wrong)` (who and what needed, a link only http or https) and nothing changed; `place`: `(repo, PR, where)` |
| `clear(state_dir, log, place, ticket)` | clears it and logs it; the mark it had, or None (no line) |
| `forget(state_dir, open_tickets, open_prs)` | the marks of tickets no open PR of yours is on go, and those set on a PR not in `open_prs` (`"<repo>#<PR>"`); the tickets dropped |
| `card(ticket, found)` | a card's `"wait"`: `{"ticket" (None while Jira is asked), "mark": None or {who, what, link, linkName, by, at, ticket, pr}}` (`pr`: None for a story mark) |
| `FILE`, `SET`, `CLEAR` | its file's name, its two addresses |

## The files it owns

- `<state_dir>/waits.json` (and its `.lock`): `{"<ticket>": {who, what, link, by, at, pr}}` (`pr`: `"<repo>#<PR>"` it was set on; none for the whole story).

## Its parts

| File | Job |
|---|---|
| `api.py` | the names others may use, `register` |
| `marks.py` | its file: a mark made, set, cleared, found, forgotten; the PRs it holds |
| `words.py` | a mark in words: its state, its link's name, its line in actions.log |
| `routes.py` | the card's two addresses |
