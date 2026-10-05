# Settings: the bottom bar keeps only Save's parts; Uninstall at the foot of the sections

The maintainer (2026-10-02), on Settings' bottom bar ("All good. Nothing saved yet." · Check · Undo last save ·
Uninstall PR Watch… · Take the tour · Re-run setup): "this needs improvement: last three colored text buttons can be on
the left bottom where the tabs are, at the most bottom just a big button with background Uninstall no need to specify
what you uninstall, just add a confirmation dialog explaining what will happen, and a delimiter between the uninstall
and those other buttons".

Build:
- The bottom bar keeps the status line, Check and Undo last save (and Save with its count when there are changes).
- The sidebar of sections (General … Advanced) ends with, at its bottom: Take the tour and Re-run setup (as now, link
  buttons), then a delimiter line, then **Uninstall**: a full-width button with a background (the red one of the
  theme, `--red` / `--on-red`), the word alone. Below 700 px (the list of sections): the same three at the end of
  the list, the same order and delimiter.
- Uninstall opens a confirmation first, in the page's own dialog, saying what will happen in plain words: the watcher,
  the review sessions and the dashboard stop; the login item goes; the app moves to the Trash (in the app) ; "Keep my
  settings" (on by default) keeps your settings, team presets, logs and review records in the state folder, off
  removes them too; GitHub is not changed (open locks are taken off first, as today, if it does). Buttons: Cancel
  (focused) and Uninstall (red). Only Uninstall there starts it; the flow after it is the one there is today.
- Hidden where it is hidden today (the phone, a copy that cannot uninstall).
- The tour's Settings stops follow (the sidebar's foot, not the bar). Docs: the configuration overview's picture and
  words at the release.
- Tests (pages): the bar holds only status, Check, Undo (and Save); the sidebar's foot order with the delimiter; the
  button's text is "Uninstall"; a click opens the dialog, Cancel closes it with nothing done; the narrow layout.

**Check says what it checks** (the maintainer, 2026-10-02: "what does check button do? misterious, just "Check" on the
bottom in settings, check what?"). It runs every field's rule, then reads each watched repo and the login from GitHub
(sendConfig(true)), and saves nothing; Save does the same check first. The button reads **Check GitHub access** (the
maintainer on "Test with GitHub": "with it? what are we testing, me and github, two buddies testing stuff"), its hover
"Can each watched repo and your login be read from GitHub? Saves nothing.", and its answer names what it read ("3 repos and
your login read: all good" / the first problem). The tour and the docs say the same words.

**Undo last save shows what it changes** (the maintainer, 2026-10-02: "undo last save should open a dialog with only the
diffs of what was changed, in a confirmation dialog, those are destructive actions"). Today it asks "Put back the
previous config? The version before the last save." with nothing listed and a plain primary button.
- The dialog lists only the settings that change, each as Settings names it (its section and label, the key small),
  then the value now → the value it goes back to ("Checking · Check every: 1 min → 5 min"; a list: "Repos: + web,
  − auth"; a key that goes away or comes back says so). Values in their shown units (min/h, on/off), never raw JSON.
- It says which save it undoes ("the save of today 14:02, from Settings" — the time of the backup; from settings.log
  who wrote it when known). Buttons: Cancel (focused) and **Undo these changes** (red, as a destructive action).
- Nothing to undo (no backup, or the backup equals the config): the button is greyed with a hover saying why; never a
  dialog that lists nothing.
- The server gives the list (a preview of the rollback: the same diff the undo would apply), so the page shows exactly
  what /api/config/rollback will do.
- The page's red "config.json does not read" line's Undo opens the same dialog (with "config.json does not read now"
  as the current side).
- Tests: the preview lists only the changed keys with old → new in shown units; Cancel changes nothing; Undo applies
  exactly the listed changes; no backup: no dialog, the hover.
