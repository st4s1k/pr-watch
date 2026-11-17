---
name: the-logs-are-one-sheet-of-the-dashboard-events
date: 2026-10-03
section: product
state: in force
---

# The logs are one sheet of the dashboard: Events, Activity and Errors; the Errors sheet stays apart.

No window of
their own. The sheet is built like Errors (title, the open tab's file, Close). Its tabs are Events, Activity and
Errors. Events (events.log) has a row per event in Activity's style, with an icon per kind and the event in bold.
Time, age and details sit under it. Rows go by day, and new lines are followed. Activity (actions.log's actions) takes
the place of the old Actions tab, and the rest stays in the file. Errors (errors-history.log) has every occurrence of
an error, one JSON line, appended under errors.log's lock. Past 5 MB it is moved to .1, and one older file is kept.
The Errors sheet stays the tracker, one record per error with health, Acknowledge and the Support bundle. It is
status, not a log. The Logs sheet's tab row links to it with its open count. The app opens its own pages in its one
window, every other address in the browser; /logs leads to the sheet. A sheet's title takes the focus when it opens
(screen readers) and draws no ring. Its code loads with the page (dashboard_bytes raised). It is the Logs window's
page, moved in.
Why: the maintainer (2026-10-03): "events log needs a design overhaul btw, it shouldn't be a separate window,
inconsistent with other logs"; "errors is something status related doesn't belong there"; "add an error log to the
logs then as well"; "what's up with that green outline on the title?"; on the rows, asked "what do you think?", took
Activity's style. It replaces "The app opens its own pages in a window of its own" (from "events log and actions log
should open in a new popup window instead of opening as a file").
