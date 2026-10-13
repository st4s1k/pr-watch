# The status pill: Check now, the interval and the state in one piece

The maintainer (2026-10-03), on the dashboard: "we need to move check now button into the status of the check, button
hidden while checking, visible while counting down, with somehow visible countdown"; after several rounds: "seems like
you try to build on top of bad code, how about a complete redesign from scratch?", then on the redesign: "the
connections should be straight, not button shaped", "can you swap the status and the button?", "manual seems
tautological", "the widths are inconsistent", "power on doesn't belong there, it belongs in the same button as power
off", "the arrow down is... weird" / "can't it be just on the side?" / "I want text centered for the picker section",
"after hours bothers me visually" → "keep the color, ditch the moon, bring back the ok"; the menu: "inside/outside?",
"don't like the connected pill for the time choices", "still, too... raw, have a time picker", "can we move the time
pickers same row as the toggle?", "ditch the arrows", background "1".

**Build from scratch** (replace the header chip's markup, CSS and render code; do not patch the old chip) to:
`specs/statuspill-accepted.png` (all states; markup and CSS used: `specs/statuspill-accepted.body.html` / `.css`) and
`specs/statuspill-menu-accepted.png` **variant 1** (the open menu; `specs/statuspill-menu-accepted.body.html` / `.css`).

The pill (dashboard header, in place of the status chip):
- **Its place: on the controls row, beside its box, not inside it** (the maintainer, 2026-10-03, on the full
  dashboard: "there's a row taking too much real estate with the toggles and the power button, and the check pill could
  go there", then "not inside"): one row under the header: the pill on its own at the left, then the controls box
  (Notifications · Automatic review · Power at its right end) filling the rest; the header keeps the title and its
  right-hand buttons only. Look: `specs/statuspill-place.png`.
- **Phone width** (the maintainer: "remember we have mobile view as well, should survive phone width"; look:
  `specs/statuspill-phone.png`, 390 px): below 700 px the pill becomes a two-row block (rounded corners, not ends): the
  status on top at full width (nothing cut at 390 px in any state of the accepted sheet), Check now and the picker side
  by side under it, half each; the switches box under the block: the two switches stacked, Power at the box's right
  edge, never in the header (the maintainer, on Power next to the gear: "brave placement of the power off"). The menu
  opens full width under the block. Tests at 390 px: no sideways scroll, every state's status uncut, Power in the box.
- **It fits the header on one line at 1240 px** (seen on the full dashboard: 600 px pushed the version, coffee, theme
  and gear to a second line): about 520 px there (action and picker 118 px each), the status part giving way first
  (cut with …, full in the hover) on narrower windows; below the page's narrow layout it takes the full row.
- The Logs and Activity links of the tab row become one **Logs** link when the item "Logs: one sheet" is in.
- One pill, 40 px high, rounded only at its two outer ends; three parts joined by straight 1 px seams; **one width in
  every state** (each part a fixed width: action 132 px, picker 132 px, the status the rest; a long status is cut with
  … and given in full in the hover).
- **Action (left):** green **Check now**; while a check runs the same part, same size: **Checking…** with the spinner
  (blue-tinted, not clickable). Shut down: Check now greyed and disabled (its hover: "Shut down: the Power button turns
  it on"). Power on is never here: it stays the Power button's.
- **Picker (middle):** the interval ("every 1m", "manual", "every 1h"), the text centred, a drawn chevron pinned at the
  part's right edge (never a text ▾, never moving with the text). After hours: the part keeps a blue night tint; no
  moon. Shut down: greyed and disabled.
- **Status (right):** the countdown ring (or a dot while checking, or the hand in Manual) and the words: "OK · 20 s ago"
  + muted "next in 40 s"; checking: a still green dot and "OK · 20 s ago" (one spinner only: the action's); Manual: the
  hand and "last check 00:31" (no "Manual" word: the picker says it); after hours: "OK · 35 min ago" + "next 00:57";
  "Can't reach GitHub" + "since 23:41" (red; the host and "check the VPN" in the hover); "Shut down" + "since 22:21";
  old data: grey dot, "20 s ago" + "data from 00:02". The countdown stays visible through the ring and "next in …";
  no fill animation on any button.
- The controls row loses its Check now (it is in the pill now); the row keeps the switches and Power at the far right.
- The menu-bar panel is not changed by this item (its own accepted line 1 stays).

The picker's menu (opens under the picker): build to `specs/statuspill-menu-accepted.png` (it replaces the earlier
grid version; the maintainer: "could we try the original layout?" — headings stacked over their controls — then "move
the toggle next to the Working hours", "move the time same row as the title and toggle", "seems like there's space for a
custom input box next to the choices" → "maybe a time picker", "lgtm"):
- Row 1, one line: **Working hours** (heading) · its switch · and at the right the times **08 : 00 – 19 : 00**: system
  time fields (`<input type="time">`), no stepper arrows (click the hour or the minutes, type a digit or ↑ ↓; no colon
  or zero to type), each a dark field with a thin outline. Hours off: the times hide and the line under the heading says
  "off: the same at any hour".
- A divider; then the heading **During hours** with its choices on the line under it, and **After hours** the same
  (hours on), or one **Check every** (hours off).
- The choices: manual 1m 5m 15m 30m 1h as plain words in a row, the one in force lit (soft green), no shape around the
  others; after "1h" a **duration field** in the time fields' style: "– h –– m" when empty, hours and minutes each
  clicked and typed or stepped; in force: a green outline, and the pill's picker says it ("every 2h", "every 45m"). The
  rule under its minimum shows as the other settings' rules do (min or h, never seconds).
- Escape or a click outside closes it; a choice or a duration saves at once.

Tour, docs (header part), DECISIONS.md ("The chip never hides its state" and the interval/working-hours decisions get
the new places), with the maintainer's words. Tests (pages): the pill's three parts keep their widths in every state;
Check now turns into Checking… in place and back; shut down disables both; the picker text centred, the chevron at a
fixed x; the menu's rows, the time fields accept "8" → 08:00 and ↑ steps; no Check now left in the controls row.
