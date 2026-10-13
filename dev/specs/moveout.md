# Move-outs: the four big files, one component or one module at a time

The audit of the foundation item (2026-10-03, read-only). The maintainer: "it would be your responsibility to keep
everything modular and clean, and SOLID". Every move-out below has **no visible change**: every test green before and
after, the gallery shows the new component's states, and `python3 tests/test_architecture.py --lower` brings the
baseline down in the same commit (the moved file's lines, and the gh / clock / colour counts it takes along).
The builder runs every test module that covers the moved code before and after the move, big ones too (the
maintainer, 2026-10-13; runner/prompt.md step 3).

Rules for each (DECISIONS.md, "How we build"):
- A component: `dashboard/ui/<part>/<part>.js` + `<part>.css`, listed in `dashboard/pages.py` (UI_JS, UI_CSS), its
  slice put in the store by the page's read, its states in `part()`, its server calls through `api`. As the Repos
  list (`ui/repos/`): the old render function and its CSS leave index.html in the same commit.
- Preact renders top-down: a parent moves before its children (the shell before the columns, a sheet before its
  sections). Until its parent moves, a component mounts into the old element by its id.
- A Python module: `bin/<name>.py` (or `dashboard/<name>.py`), one job, ≤ 400 lines; the old names stay as thin
  imports only while callers move, and go in the same commit when they can.
- Page functions the tests call stay reachable by the same name.

Sizes: today index.html 4,839 lines, server.py 4,048, prwatch.py 3,106, background.py 2,654.

## Dashboard (index.html → dashboard/ui/), parents first

1. **The page shell** (`ui/shell/`): header row, the two columns, the tabs row (index.html "tabs" and the grid).
   Mounts the existing children by id until they move. Parent of 2–7.
2. **The health chip and the interval menu** (`ui/chip/`): "header: one health chip", "the interval".
3. **PR cards** (`ui/card/`): "cards: one colour per card" (~210 lines), incl. the lock box and the checks' pills.
4. **My PRs cards** (`ui/mycard/`): "My PRs" (~300 lines), its fold state and findings.
5. **The review queue** (`ui/queue/`): "The review queue" and "Your own order of the queue" (drag, Move up / down,
   the workers ring).
6. **Recent** (`ui/recent/`): the timeline and its pages.
7. **The cover** (`ui/cover/`): why the cards are grey.
8. **Toasts and dialogs** (`ui/toast/`, `ui/dialog/`): one item, two components (each in its own folder);
   `ask()` keeps its name.
9. **The terminal** (`ui/terminal/`): the sheet around xterm.js; xterm stays loaded only when it opens.
10. **The panel** (`ui/panel/`): /panel's tiles, rows and questions (~220 lines).
11. **Settings, its frame** (`ui/settings/`): the sheet, sidebar, search, the Save bar. Parent of 12.
12. **Settings, its sections** (`ui/settings-<section>/`, one item per two or three sections): fields from the
    server's RULES, repos & rules, team presets, phone.
13. **Updates and What's new** (`ui/updates/`).
14. **Errors** (`ui/errors/`) and the Health lines. (The Logs sheet item rebuilds Activity; Errors stays apart.)
15. **The tour** (`ui/tour/`): TOUR and its walker; each later component keeps its stop.

## Python

16. **bin/github.py** out of prwatch.py: "gh" (gh_env, gh_run, gh, gh_text, gh_login, gh_path) and "what a review
    of ours is"; review-status.py's five `["gh", …]` and update.py's one go through it. The gh count goes to 1.
17. **bin/clock.py** out of prwatch.py: now, parse_stamp, clock, the day and span words; server.py's `time.time()`
    for ages goes through it (durations and timeouts may keep `time.monotonic()`).
18. **bin/errors.py** out of prwatch.py: "errors" and "announcing errors" (report(), the records, the toast/notice).
19. **bin/schedule.py** out of prwatch.py: "the watcher's schedule", "Pause, from before", "shut down", the
    working hours.
20. **bin/health.py** out of prwatch.py: "health (written by the watcher)", with server.py's "health" section.
21. **dashboard/cards.py** out of server.py: "what each card says" (~640 lines: split by turn and by lock, two
    modules).
22. **dashboard/presets.py** out of server.py: "team presets" and "team presets of your own".
23. **dashboard/settings_api.py** out of server.py: "Settings" (validate, save, undo) and "the check interval
    presets".
24. **dashboard/setup_api.py** out of server.py: "setup wizard" (~220 lines).
25. **bin/queue.py** out of background.py: "the queue" and "Review now" (order, Go first, reorder).
26. **bin/session.py** out of background.py: "one session" and "Stop and Close"; tmux calls in **bin/tmux.py**.
27. **bin/reopen.py** out of background.py: "a closed session, opened again".
