# tickets

My tickets: the Jira tickets assigned to you and not done, for the dashboard's My tickets tab
(`dashboard/ui/mytickets/`). It reads Jira after a check of the watcher, at most once every 5 minutes, and at once
when the tab opens with an older read. It keeps one read in the state folder; the tab draws what it read. Read only:
nothing goes to Jira.

Only with a Jira login: the site in Settings › Jira & references (`jira_site`), the email and the token in
`~/.config/jira/credentials`. Without one the tab says "Connect Jira to see your tickets." and reads nothing.

## What it takes

- From core: `core.jira` through the host (`login`, `call`; the fake in tests), `core.files` (files written whole),
  `core.clock` (stamps, "14:41", "Tue 14 Oct"), `core.log` (`one_line`).
- From the host: `check` (after each check of the watcher), `jira`, `report` / `recovered` (the Errors panel, source
  "Jira").
- From the dashboard, for the tab: `on(config)`, what is on each ticket from its side, `{key: {"pr": {repo, number}}}`
  for your PR that names the key, or `{key: {"session": its name}}` for a Claude session of yours on it
  (`dashboard/mytickets.py`).

## What it gives

| Name | What it does |
|---|---|
| `register` | hooks `check`: Jira read when due (`read.py`) |
| `routes(host, on)` | the tab's addresses, `GET /api/tickets` (the kept read's words) and `POST /api/tickets/read` (Jira read first when due: the tab opened) |
| `answer(host, state_dir, on, fresh)` | the tab's answer (`view.py`): `{login, note, stale, refused, count, points, groups, later}` |
| `FOLDER`, `SOURCE`, `TICKETS`, `READ` | its folder in the state folder, its source in the Errors panel, its two addresses |

## The files it owns

- `<state_dir>/tickets/read.json`: the last read, written whole: `{at, site, rows, sprints, points, triedAt}`, and
  while the last try failed `failedAt`, `error` and `refused` (Jira refused the login). A failed read keeps the rows
  it had; the tab greys them under "Jira did not answer at 14:46". A row: `{key, title, url, status, category, type,
  priority, parent, points, sprint, blockedBy}`, in Jira's rank.
- `<state_dir>/tickets/fields.json`: the ids of the sprint and story points fields, read once a day from
  `/rest/api/3/field` by their schema, never by a name: `{at, site, sprint, points}`.

## How it reads

- The search: `assignee = currentUser() AND statusCategory != Done ORDER BY Rank ASC` through
  `/rest/api/3/search/jql` (the old `/search` is retired), page by page with `nextPageToken`: every ticket, cut only
  at 50 pages of 100.
- The sprint field is `com.pyxis.greenhopper.jira:gh-sprint`; the points are `jsw-story-points` (team-managed) or
  the number field named "Story Points" (company-managed). A field not found hides its column.
- A ticket's sprint: an active one, else the next future one; a closed sprint does not count.

## The tab's words

- One heading per active sprint, "Sprint 42 · ends Wed 14 Oct · 9", the one that ends first first. Then the fold
  "Later · Sprint 43 and backlog · 3", closed until you open it. Without a sprint field: one list, no heading.
- In a group: tickets that ask you, then running (both from item 2 on), then with a PR, then the rest in Jira's rank.
- A row: key, title (its hover: the parent and the type), status (To Do grey, In Progress blue, In Review green,
  others muted), points, priority (High and Highest amber), and what happens now: "PR #194 · on My PRs", a link to
  its card, or "Your session is on it".
