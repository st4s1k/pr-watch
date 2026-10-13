# Logs: one sheet on the dashboard, Events and Activity

The maintainer (2026-10-03): "events log needs a design overhaul btw, it shouldn't be a separate window, inconsistent
with other logs"; on the options: "errors is something status related doesn't belong there", "I haven't see actions
tab", "what's up with that green outline on the title?"; then "I like the log events view for now, open question".
Facts: the Logs window (logs.html) has Events (events.log) and Actions (actions.log); the dashboard's Activity sheet
also reads actions.log (filters Kind and Repo, pages): two views of one log. This replaces the decision "The app opens
its own pages in a window of its own … The Logs window is the first".

Build to `specs/logs-accepted-events.png` and `specs/logs-accepted-activity.png` (the DOM/CSS used for the picture:
`specs/logs-accepted.js`):
- One **Logs** sheet on the dashboard, built like the Errors and Activity sheets (header with title, path line,
  Close): tabs **Events** (events.log: what happened on GitHub; Repo filter, text filter, Follow new lines, day headers,
  rows time · repo · #N · text · review, the file line and Show the file in Finder at the bottom) and **Activity**
  (actions.log, as the Activity sheet shows it today: Kind and Repo filters, pages). The path line names the open
  tab's file.
- The separate Logs window goes (logs.html, the app's Logs window and its remembered size); the panel's Logs row, the
  dashboard's Logs and Activity links, Cmd-L if there is one, open this sheet at their tab (#logs/events,
  #logs/activity). The Actions tab goes (Activity is that log).
- **Errors stays its own sheet** (status: health, errors).
- **No focus ring on a sheet's title**: the title still takes the focus when a sheet opens (screen readers), but draws
  no outline (Errors, Logs, What's new, every sheet); keyboard focus on controls keeps its ring.
- **Events rows in Activity's style** (decided: the maintainer asked "what do you think?" and took B; look:
  `specs/logs-accepted-events.png`, the rows used: `specs/logs-accepted-rows.js`): an icon per kind (new PR, push,
  reply, resolve, …), the event in bold on one line ("web #81: new PR by lena · Move the footer"), under it the time,
  the age and the details ("18:18 · 9 h ago · 120 lines · review: auto"); the same row component as Activity and the
  dashboard's Recent; rows a little tighter than Activity's today (8 px padding) so a day fits.
- **A third tab, Errors: a real error log** (the maintainer: "what is an error log? and why it is a log?", then "add an
  error log to the logs then as well"). Every occurrence of a failure, in time order: time, severity, source, the
  message, its detail folded, in the same row style (the icon by severity: critical, error, warning, info). For it,
  prwatch.report() also appends each occurrence, one JSON line, to `<state_dir>/errors-history.log` (append-only,
  never rewritten; rotated at 5 MB keeping one old file); the records file stays the tracker. Filters: severity and
  source, as the Errors sheet's. The **Errors sheet stays the tracker** (one record per distinct error, count, first
  and last seen, Acknowledge, health, Support bundle); the Logs sheet's tab row also links to it ("Errors · 2 open").
  The Support bundle includes errors-history.log.
- Tour, docs (docs/using/<logs part>), DECISIONS.md (the window decision replaced), with the maintainer's words.
- Tests (pages): the panel's Logs opens the dashboard at #logs/events; the tabs switch and keep their filters; Follow
  new lines; no logs.html route left (or it redirects to the sheet); no outline on a focused sheet title.
