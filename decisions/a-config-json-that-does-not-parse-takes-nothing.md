---
name: a-config-json-that-does-not-parse-takes-nothing
date: 2026-10-01
section: product
state: in force
---

# A config.json that does not parse takes nothing down.

The dashboard starts and shows the settings it had (at
start, config.json.bak, else the defaults). Its red line says what is wrong, with Open Settings and Undo last save. It
is one critical record until it reads again. Settings shows only that problem, no form of defaults, and saves nothing
but Undo; updates wait; uninstall goes on with the last good version. Why: from the error audit. One typo and the page
loaded nothing, the app's alert said only "Traceback…", and uninstall stopped before it stopped anything.
Then (2026-12-22): a file that is there and cannot be opened, for example without read rights, is the same critical
record. A missing file is still no error. An automatic update that waits for the file says so on Update, with the reason.
Why: without read rights PR Watch ran on its last good settings and never updated. Only the window's red line named the
file: no error, no notification, and no word that an update waited.
