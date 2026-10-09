# pulse

A log of what moved, for the pulse page: at each check of the watcher, each move it finds since the last check is one
line of `<state_dir>/pulse.log`. Moves: a PR new, pushed, reviewed, approved, merged or closed, its checks gone red,
or green again after red; main's own CI gone red, or green again. Others' PRs and yours alike. Kept 14 days. The pulse
page (the dashboard at `#pulse`, `dashboard/ui/pulse/`) shows it: this feature writes every word of that page
(`page`), and keeps when you last looked at the dashboard (`seen`).

A file of its own, not `events.log`: several parts read `events.log`, and no line here may start a review. A line's
time is when a check saw the move, not when it happened on GitHub.

## What it takes

- From core: `core.files` (files written whole), `core.clock` (stamps), `core.log` (`one_line`), `core.reviewbody`
  (a pr-review lock and the old guard's hold are no review).
- From the host: `check` (after each check of the watcher), `github.gh` (the read of a gone PR's fate), `report` /
  `recovered` (the Errors panel).
- From the dashboard, for the page: its repos as `/api/status` gives them (each PR's `turn` and `activeAt`, main's
  CI), your PRs' cards, the working hours (`working_hours()`) and when the last check ended; and a visit
  (`POST /api/pulse/visit`, only from the Mac itself).
- The cards the check wrote, `<state_dir>/dashboard-cards.json` (`bin/cardread.py`), with `verdicts` on each PR card,
  yours too: the cards' read keeps them with this feature's `verdicts`. And each repo's `mainCi`: main's own CI, read
  by `bin/mainci.py` (green, red, running; the failing check, since when).

## What it gives

| Name | What it does |
|---|---|
| `register` | hooks `check`, and `routes` with its address `POST /api/pulse/visit` (`routes.py`) |
| `verdicts(reviews, author)` | `{login: {"approved" or "reviewed": {commit, at}}}`: each person's latest review of each kind, the commit it was given on and when (`reviews.py`); the cards keep it with each PR |
| `summary(state_dir, since, now)` | `{"counts": {kind: lines since since}, "today": [today's lines, newest first]}`; `since` None: since the day began |
| `page(config, repos, mine, hours, checked, now)` | the pulse page's words (`pageview.py`): the top line since the last visit, Today, a line per repo, Waiting longest |
| `with_page(config, status)` | the dashboard's status read with the page's words as `pulse` (only a read with `pulse=1`) |
| `seen(state_dir, now)` | the dashboard was looked at on this Mac (`visit.py`) |
| `LOG`, `FOLDER`, `VISIT`, `LOCAL` | its log's name, its folder in the state folder, the visit's file in it, its Mac-only address |

## The files it owns

- `<state_dir>/pulse.log`: one JSON line per move, oldest first, `{at, repo, pr, kind, who, mine, check}`. `kind`:
  `new`, `pushed`, `reviewed`, `approved`, `merged`, `closed`, `red`, `green`, and for main `main-red` ("main went
  red") and `main-green` ("main green again"), whose `pr` is none. `who`: the login that moved (the author for new
  and pushed, the reviewer, who merged or closed); none for red and green. `mine`: the PR is yours. `check`: the
  failing check's name, on red and main-red only. Lines older than 14 days go.
- `<state_dir>/pulse/visit.json`: `{"at"}`, when the dashboard last opened or showed again on the Mac itself (never
  the panel, the pulse page, the phone or the window the pulse page opens for its cards). The page counts from it; before the
  day's first visit, from the working hours' start (from midnight while they are off).
- `<state_dir>/pulse/seen.json`: what the last check saw, written whole: `{"<repo>": {"prs": {"<number>": {head,
  author, mine, ci, verdicts, and missedAt for one the list missed}}, "gone": {"<number>": the same and goneAt},
  "main": main's CI as last settled, "red" or "green", or none}}`.

## How it finds a move

It compares the cards this check wrote with `seen.json`:

- A PR not seen before is new; a new head is a push; a new commit under a person's latest approval or review is an
  approval or a review. Two reviews of one kind on one commit are one move. A dismissed review leaves an older one
  listed: an older one never takes the kept one's place, so it is no move.
- `red`: its checks settle red (a required check fails). `green`: they settle green after red. Running, amber and
  no checks leave them as they were.
- `main-red`: main's CI settles red (a check on its newest commit fails). `main-green`: it settles green after red.
  Running, no checks and a read of main that failed leave it as it was. Main's first sight (a repo just added, the
  first check after an update) writes no line.
- A PR gone from the list: one read of its fate (`repos/<repo>/issues/<n>`: merged, who closed it), 20 per check at
  most. Merged or closed is one line. Still open is none: the list missed it (a list at its limit leaves the oldest
  out), so it is kept as listed and is no new PR when it is back; while the list misses it, it is read again once a
  day (`missedAt`). A read that fails is tried at each check for a day; a PR listed again meanwhile is no new PR
  either.
- A repo it has not seen yet (the first check, a repo just added) writes no line. A repo whose read failed keeps
  what was seen: no PR of it reads as gone.
- `seen.json` is written before the lines: a move is never written twice, after a restart neither.

## Its parts

| File | Job |
|---|---|
| `api.py` | the names others may use, `register` |
| `record.py` | the check's turn: the cards and `seen.json` compared, the lines written |
| `moves.py` | what moved in one repo between two checks |
| `fate.py` | a gone PR's fate: merged, closed or still open |
| `reviews.py` | who reviewed a PR (`verdicts`) |
| `logfile.py` | `pulse.log`: its lines added, read, kept 14 days, and `summary` |
| `pageview.py` | the pulse page's words, from the log's summary, the page's cards and the clock |
| `visit.py` | the last visit to the dashboard, and where the page's counts start |
| `routes.py` | its address on the dashboard: a visit |
