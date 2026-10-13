# Notifications in the header, Automatic review on the Repos heading, the picker in the control bar

The maintainer (2026-10-03), after "let's go back to the current implementation, forget our experiments": "move
notifications to the button in the header, and move auto review to the repos title aligned with other autoreview
buttons". Look: `specs/switches-accepted.png` (the DOM/CSS used: `specs/switches-accepted.js`).

Build (dashboard; the menu-bar panel keeps its own switch rows):
- **Notifications** leaves the controls row and becomes a round icon button in the header's right-hand buttons,
  between the theme button and ⚙, the same size and look as they are: a bell when on, a bell with a slash when off;
  a click switches (as the switch did, at once, logged in settings.log); hover: "Notifications on: click to turn them
  off (a critical error always notifies)" / "Notifications off: click to turn them on". Its aria-pressed follows.
- **Automatic review** leaves the controls row and goes on the **Repos** heading, at its right: the same switch size,
  the same words ("Auto review") and the same column as the repos' Auto review switches under it (their switches
  line up). Its hover says it is for all repos and gives today's count ("3 of 20 today", the count that stood under
  the old switch).
- **Off for all: each repo's switch is disabled and greyed** (the maintainer: "individual repo auto review toggles
  disable and gray out when global auto review off"; look: `specs/switches-off-accepted.png`): not clickable, greyed
  switch and label, keeping its own position (on stays drawn on, greyed), hover "Automatic review is off for all
  repos: turn it on above to use this repo's switch"; turning the global switch on gives them back as they were.
  The same in Settings → Repos & rules where the per-repo switch shows, and in the menu-bar panel if it lists them.
- The controls row keeps what is left: Check now at the left, **Power at the far right** (the maintainer: "move the
  poweroff button to the right").
- **The interval picker moves into the control bar; the status stays in the header** (the maintainer: "move the status
  from the header into the control bar", "add delimiters to the control bar", then "move the status without the picker
  back into the header"; look: `specs/controlbar-status-accepted.png`, the move used: `specs/controlbar-status-accepted.js`):
  the header keeps the status chip without its picker (ring or hand, the state, "next in …"); the control bar reads
  Check now | the picker ("every 1m ▾", its menu as today, opening under it) ... | Power at the far right, with thin
  delimiters (var(--line), 24 px high) after Check now and before Power. Behaviour and texts unchanged.
- **Phone width, top to bottom** (the maintainer: "on mobile Title > buttons > status > control bar"; look:
  `specs/controlbar-phone-accepted.png`, 390 px): the title (and "Watched by …"); the header's buttons on one row
  (version, coffee, theme, bell, ⚙), aligned to the right edge (the maintainer: "buttons aligned to the right"), the version not among them but in the top
  right corner, on the title's row ("version is not in the corner"); the status across the width; the control bar on one row: Check now | the picker
  ... | Power at the right. Even gaps between them; no sideways scroll; the picker's menu inside the screen.
- **Brought back from the experiments** (the maintainer: "we've lost picker arrow improvements and expanding tabs
  container, rerender both desktop and mobile"; looks: `specs/switches-full-desktop.png`, `specs/switches-full-phone.png`,
  all the moves used: `specs/switches-full.js`):
  - The picker: its text centred, a drawn chevron pinned at its right edge (never the ▾ character, never moving with
    the text), a fixed width.
  - The tabs: the tab bar inside the main column, filling its width (the tabs at their own width, no lines between
    them); the links (Logs · Check for updates · Errors, as the queued Logs sheet leaves them) at the top of the side
    column, one line, the side column beside the main column, not under its tab bar.
- The bell is **round, exactly the size of ⚙ and the theme button** ("make the notification button round"); the Repos
  heading's switch is **the size of the repos' switches** ("make the autoreview button same size as other autoreview
  buttons"), its track's left edge on theirs.
- Tour (the stops of the controls row, the header, Repos), docs (header and repos pages), the header-controls test
  that names every control, phone width (the bell fits the header row; the Repos heading keeps one line).
- Tests (pages): the bell toggles notifications and its icon/hover; the Repos heading switch toggles automatic review;
  its track's left edge equals the repos' switches' left edge (within 1 px); no Notifications or Automatic review
  switch left in the controls row.

**The seven pieces brought back from the dropped status pill** (the maintainer, 2026-10-03: "yes all and show em to
me"; the sheet: `specs/switches-seven.png`, each also as `specs/switches-s*.png`; the states and the menu used:
`specs/switches-states.js`). Status in the header, picker in the control bar, as above:
1. After hours: the picker keeps its night tint, plain "every 1h" (no moon, no "after hours ·"), the chevron as always;
   the status "OK · 35 min ago" + muted "next 00:57".
2. Manual: the status keeps "Manual" as the Manual item ships it ("Manual · press Check now · last check …", the
   still hand): the maintainer: "manual was tautology when it was near, same row, now it isn't".
3. Shut down: Check now and the picker stay in place, greyed and disabled (hover: "Shut down: the Power button turns it
   on"); the status a red dot (never the hand: "why is power off showing a hand in the status?"), "Shut down" and muted
   "since 00:54", then what is stopped in words: "no checks · no reviews · no updates" (the maintainer: "off since is not
   informative enough, need to see what is off somehow that can be beautifully represented in mobile as well", picked A;
   looks: `specs/switches-off-words-desktop.png`, `specs/switches-off-words-phone.png`, the drawing:
   `specs/switches-off-words.js`). Desktop: one line. Phone: "Shut down since 00:54" on the first line, the "no checks ·
   no reviews · no updates" line under it, lined up with the words (not under the dot);
   **the "The watcher is off since … Power on" strip goes** ("redundant, we have the status and we have the green power
   button"); Power on is the green Power button only. Look: `specs/switches-s3-off.png`.
4. The picker's menu, top: "Working hours", its switch, and with hours on the times on the same row at the right as
   hour-and-minute fields (`<input type="time">`, no stepper arrows: click the hour or the minutes, type digits or
   ↑ ↓); hours off: "off: the same at any hour" under it.
5. Under a line: "During hours" and "After hours" (hours on) or "Check every" (hours off), each heading over its row;
   never "inside / outside".
6. Each row: manual 1m 5m 15m 30m 1h as plain words, the one in force lit (soft green), then a duration field
   "– h –– m" in the time fields' style for any other interval (in force: a green outline, the picker says "every 2h");
   its rule under the minimum as the other settings' rules show it.
7. The area names in the docs and the tour: Header (title, status, the header's buttons), Control bar (Check now, the
   picker, Power), Main column (tabs and the PR bands), Side column (the links, Review queue, Repos, Recent); the
   docs' "Using the dashboard" overview and the tour's first stops use these names.

**Shut down, what it stops, said everywhere the same way** (the maintainer, 2026-10-03: "how about background jobs and
stuff", then on the dialog: "too much prose, be more technical", "yes"). From the code: shut down stops PR checks,
the start of new reviews (private ones too), updates, auto-rebase and the conflict suggestions (both run in the
checks), notifications (critical ones too: nothing checks); a review already running goes on if "finish" was picked
(its time limit still holds); queued reviews stay queued and start on Power on; the dashboard, phone access, Logs,
Errors and Settings keep working.
- **The status line:** "● Shut down since 00:54 · no checks · no reviews · no updates", then only when true:
  "· api #212 finishing" (a review let finish, per running PR) and "· 3 queued". Desktop: one line (cut with … past
  the width, all of it in the hover). Phone: the first part on line 1, the rest on line 2 lined up with the words.
- **The confirmation** (dashboard dialog and the panel's question, same content), technical, no prose:
  ```
  Shut down PR Watch?
  Stops:   checks · reviews · updates · auto-rebase · notifications
  Keeps:   dashboard · logs · errors · settings
  Queued:  3, start on Power on                  (only if any)
  Running: api #212  ◉ finish  ○ stop             (only if one runs; per PR, finish checked)
  Stays off after a restart.
  [Cancel] [Shut down]
  ```
  Labels muted in one column, values in the other; Cancel focused, Shut down red. The panel: the same lines over its
  rows (Cancel, Shut down, and with a running review "Shut down, let it finish" / "Shut down and stop it").
- Tests (pages): the status line with and without a finishing review and a queue; the dialog's rows appear only when
  true; finish / stop sent as today; the panel's question has the same lines.
