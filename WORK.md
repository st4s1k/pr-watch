# Work tracking

The one place to pick up pr-watch development in a new session. It holds only the work in progress and the queue.
Why things are the way they are: `DECISIONS.md`. What shipped: `CHANGELOG.md` and `git log`.

## Resume here

1. Work from a Claude session opened in this folder (`claude` in the clone), never from a session in a
   service repo.
2. `git fetch && git log --oneline -5 origin/main` and `git worktree list`: a build in progress lives in the worktree
   `../pr-watch-work/dev` on a branch named after the item; `../pr-watch-work/test` is only for test runs.
3. Read `DECISIONS.md`, then **In progress** below, then take the first item of **Queue**.
4. The running app is `/Applications/PR Watch.app`, installed from the DMG and updated by its **Update** from
   releases. This checkout is for development only: never run `install.sh` here and never start its dashboard (its
   `config.json` is unused); the tests run in sandboxes. To deliver: push to `main`, cut a release
   (`bin/release.sh vX.Y.Z`), and the app offers it.
5. **Tools**, in `dev/` (the maintainer, 2026-10-13: "I want to be able to continue development from any github host
   or machine, so pr-watch-tools has to become part of the repo"), each one in `dev/README.md`: the queue runner
   (`dev/run-queue.sh`), the dev board, the build workflow for one queue item (build, one reviewer (Opus), fix),
   `ship.py` (an item's docs at push time), `shoot.py` (screenshots), `usage.py` (Claude usage in % of the 5-hour
   window and of the week), `specs/` (the written-up specs of queued items) and Claude's memory notes (`dev/memory/`).
   On another Mac: clone, `./install.sh`, `dev/setup.sh`. The app never ships `dev/`.
6. **Usage:** a hook runs `usage.py --gate 15` before every build here: a build waits while the week's use is more
   than 15 % ahead of the calendar. Each shipped build says what it cost. Start a new session every 2 or 3 queue
   items (a long session rereads a big context at every reply); before ending one, **In progress** says exactly
   where things are.

## In progress

Next: The chat's message box is its docked bottom section: text on top, a plus and a paper plane below.
Next bug: none

**Live install state:** automatic review is on, in the background (08:00–23:00); the watcher runs as
`local.pr-watch` (renamed 2026-09-28 from a name left from its first days); the app installs releases by itself.

## Waiting for the maintainer

- Questions for others: a question leaves the list once the session read its answer, or stays until its ticket is Done?
- New ticket on a phone: a full-height sheet with a × (picture dev/mockups/new-ticket-phone/phone-sheet.png). Yes?
- **A running review's big step title: its light sweep's copy sits on the words again, not a few pixels up and left.** Parked by the queue runner on 2026-10-23 17:23: not reproducible in headless Chrome: two builds measured the light copy on the words at 1× and 2×, paused and running, on both surfaces; the drift shows only in the app's own view (Safari's engine, WebKit), which the runners cannot run. Choose: a WebKit check by hand, or drop it; nothing was built. Its text: `dev/parked/a-running-review-s-big-step-title-its-light-swee.item` (into `dev/inbox/` with a position puts it back).

## Bugs (in order)

Worked by the bug runner (tmux pr-watch-bugs) beside the Queue's runner: the tests job's failures and the maintainer's bug
reports. Order: size ascending; a new item goes after the ones of its size.

1. **A release that main moved under by notes only goes on, instead of failing.** *(S · bug)* On 2026-10-24 the
   release v1.254.3 was cut four times and failed: main moved during each cut, every time by DECISIONS.md or
   WORK.md commits a few minutes apart, while each cut takes about 4 minutes for its pictures. `bin/release.sh` stops
   with "moved while the tests ran" whenever main moved. When every new commit on main touches only files that never
   ship and none the release commit changes (DECISIONS.md, WORK.md, dev/), the release should replay its commit over
   the new main and go on. Any other move still stops it as now. Test: a cut where a DECISIONS.md commit lands
   during the pictures is released, its tag on top of that commit.
   Queued: 2026-10-24 02:44

## Queue (in order)

One feature per commit, pushed to `main` as soon as its tests pass.
Order (the maintainer, 2026-10-15: "behavior feature and polish first, ordered by size S first, then everything
else"): behaviour, feature and polish first, then every other kind (bug, docs), then the move-outs; in each, size
ascending (S, M, L, XL), then importance descending: bug (wrong things done on GitHub or to PRs) > behaviour (what
runs by itself) > feature > docs > polish. Each item says its size and kind after its title; a new item goes in by
the same rule (runner/groom.py).



1. **× hides the chat and the chat button brings it back where it was, even after its session ended.** *(S · behaviour)*
   The maintainer, 2026-10-24, told that End chat stops the session now and × only hides the box (the session ends by itself after 30 idle minutes and reopening then starts an empty new chat): "I want X to hide the chat, when I press chat button again I want to continue".
   Where: bin/chat/session.py (end(), sweep(), send(), drop(), start()), bin/chat/thread.py (find_open), bin/chat/api.py open_chat(), bin/chat/addresses.py opened()/sent(), bin/chatstart.py launch(), dashboard/ui/chat/chat.js (ended box rule, line ~99 and ~104).
   Cause: end() sets state "ended"; find_open() skips ended chats, so the chat button opens a new empty chat; the page hides the box of an ended chat; drop() empties `session`, so the old Claude session id is lost.
   Resume or restart: today a restart is a NEW Claude conversation (chatstart.launch makes a new uuid; session.prompt_of puts the last 40 messages in the first prompt as "the chat so far"). bin/devhands.py launch() already takes `resume=True` (`claude --resume <id>`, the conversation goes on, its name kept). Prefer resume: keep the old id, resume it, fall back to a new session with the thread only when the resume fails (Claude no longer has it).
   Fix:
   1. Keep the id: drop() writes the old id to `last_session` (a new field) before it empties `session`.
   2. End chat session, idle (30 min) and a window that ended no longer set state "ended" for a chat that keeps its thread (every use but New ticket): they do what stop() does, state "held", hold "stopped", one line in the thread with action "start-and-send": "You ended its session. Your next message starts it again." / "Its session ended after 30 idle minutes. Your next message starts it again." The chat button then finds it (find_open already accepts held), shows the thread and the box.
   3. A message to a held-stopped chat starts the session by itself, then delivers (today send() answers "Not sent: its session is gone" and wants a press): start() runs, then the message goes. start() launches with resume=True and `last_session` when there is one; `text` = the unsent messages (not the 40-message thread, the conversation has it). If the resume fails (devhands.Refused or the window ends at once), start a new session with prompt_of() as today and say so once in the thread: "Its old session was gone; this one has read the thread."
   4. The page: a held-stopped chat shows its box (no "This chat has ended."); × only hides (onClose), nothing to change there.
   5. New ticket keeps its rule (bug dev/inbox/bugs/71-new-ticket-chat-stays.item): End chat session ends the chat (state "ended", kept as today) and Panel closes through its `onEnded`; find_open skips an ended New ticket chat, so the New ticket button opens a new chat. Item b does not change bug 71; the two meet only in end(): add a spec flag (`keeps_thread`, true for all but New ticket) that picks held-stopped or ended. An idle New ticket chat still ends.
   Test first, seen failing: tests/test_chat*.py (fake acts): end a chat of a keeps-thread use, open_chat again returns the same id; send then starts the session with resume and the old id; a New ticket chat ended is not found again. Fails today: a new chat is opened.
   Docs: docs/using/ side chat page: "× hides the chat, the chat button brings it back; End chat session stops the session, the next message starts it again".
   Overlap checked: WORK.md items 1, 3, 5, 6 (chat layout and close mark: no shared code beyond chat.js:88-90, built first); dev/inbox/done 06, 11, 18, 22 built; bug 71 as above; the held item chat-session-end-button.item (look only).
   Confirmed: the maintainer's "Queue both", 2026-10-24, on dev/mockups/chat-session-end/chat-session-end.png.
   Queued: 2026-10-24 02:18

2. **The chat's message box is its docked bottom section: text on top, a plus and a paper plane below.** *(S · polish)*
   The maintainer, 2026-10-24: "too much wasted space here in chat that can be used for the message, I mean the padding, and attach can be a big plus svg with a background on hover, and send could be a plane svg, not a big button" (/private/tmp/claude-…/-Users-team-repo-Workspace-pr-watch/400feb56-141e-4418-8581-468e4d8af124/images/191.png); "like in slack"; "make the bottom part of the chat designated purely for message input, without unused space, padding can be inside the darker area"; "agreed on 8a" on dev/mockups/chat-composer/chat-composer.png row 8. Copy its values from that folder's extra.css (the mk-d8 rules and the icon buttons).
   Where: dashboard/ui/chat/chat.css (.cht-in, .cht-bar), chatbox.js (Box).
   Fix:
   1. .cht-in: margin 0, no border, no radius; background --well; a 1 px --edge line on top; padding 14 px (--space-m); gap 4 px. Its bottom corners follow the chat's (the chat clips them). The phone rule's margin goes too.
   2. Order: attached rows, the quote, the textarea across the full width (min-height 32 px), then the bar.
   3. The bar: Attach becomes a plus SVG (22 px, 2 px stroke) in a 32 px button, --muted, on hover --title on --wash, aria-label and title "Attach"; its menu stays as it is. Send becomes a paper-plane SVG (20 px) in a 32 px button with no fill: --faint and disabled while there is nothing to send, --primary-ink when there is; aria-label "Send", title "Send (⌘Return)". The "⌘Return sends" hint goes. The glyphs line up with the text's left and right edges.
   4. The quote's × lines up with the plane's right edge (it takes ui/closemark/ when the close-mark item ships).
   5. The box's 2 px focus outline goes; each button keeps its own focus ring.
   Test: none (page tests parked); the maintainer checks it in the app.
   Docs: re-shoot docs pictures that show the chat's message box.
   Confirmed: the maintainer's "agreed on 8a", 2026-10-24.
   Queued: 2026-10-24 01:18

3. **Stages: the diagram fills its pane, the legend is one line at the bottom, and it zooms.** *(M · feature)*
   The maintainer, 2026-10-23, v1.253.4: "a lot of unused space, no way to zoom, the legent could be at the bottom, or top" (/private/tmp/claude-…/-Users-team-repo-Workspace-pr-watch/964595c9-6f62-4ec4-aca6-67362e2aaed0/images/189.png: the diagram takes the pane's top third, its words tiny, the lower half empty); 2026-10-24: "A" on dev/mockups/stages-space/stages-space.png (A, and "A zoomed"). Copy its values from that folder's extra.css (.mk-a, .mk-zoom, .mk-pct).
   Where: dashboard/ui/statemap/mapdiagram.js (Diagram, Legend) and mapdiagram.css (.sm-dframe, .smap svg, .sm-legend). One Diagram draws the PR's, the ticket's and the reviewed PR's maps: all three change.
   Fix:
   1. The diagram fills its pane, fit to the width and the height, centred (the svg 100 % wide and high, its own ratio kept): larger than its own size when the pane is larger. .sm-dframe grows to the pane (flex 1 1 auto, overflow hidden, padding 12 px 16 px).
   2. The legend is one line at the pane's bottom, as today but never wrapping: nowrap, gap 0 16 px, padding 10 px 16 px, --size-small; the hover tip at its end cut with an ellipsis when it does not fit.
   3. Zoom controls at the pane's top right (top 8 px, right 12 px), over the diagram: −, the percent, +, Fit, in one small box (--panel, 1 px --line, --radius-m, padding 4 px, gap 6 px); the buttons small (30 px wide, 26 px high), the percent 44 px wide, centred, --muted, --size-small, tabular figures. 100 % is the fitted size.
   4. A pinch or ⌘ + scroll zooms around the pointer, smoothly as macOS does: the zoom follows the fingers at every event, any percent from 100 % to 400 %, no steps, no animation lag. − and + step by 25 %. Zoomed in, a two-finger scroll or the mouse wheel pans, with the Mac's own momentum (apply each wheel event's delta at once, nothing throttled or eased); Shift + the wheel pans sideways (macOS sends it as a sideways scroll); a drag pans too (the grab cursor while zoomed). A mouse wheel's ⌘ + notch zooms one small step around the pointer. At Fit a scroll does nothing. Fit goes back to 100 %, centred. A drag is never a click on a box; hover and click on a box work as today at any zoom.
   5. Opening Stages, picking another PR or going ‹ back starts at Fit.
   6. Under 560 px (the phone's "› The diagram" fold) stays as it is.
   Test: tests/test_components.py:4097 pins the old size ("the diagram is drawn at its own size, smaller only to fit"): it becomes "the diagram fills its pane" (the svg's box is the frame's, less its padding, on one side); + shows 125 %, Fit 100 %.
   Docs: docs/using/my-prs/README.md "Stages": the legend at the bottom and the zoom (⌘ + scroll, pinch, drag, Fit); re-shoot my-prs-map.png, docs/using/my-tickets-map.png and docs/using/cards/cards-map.png.
   Confirmed: the maintainer's "A", 2026-10-24. Two rows: dropped (the maintainer, 2026-10-24, "Drop it"). Scroll pans when zoomed: "Yes"; "touchpad smoothly, like mac does".
   Queued: 2026-10-24 01:18
4. **The chat is bubbles, Telegram style: mine at the right, the time inside, Copy · Quote on hover and right-click.** *(M · polish)*
   The maintainer, 2026-10-23, v1.253.4: "there's too much empty space in chat, can it be more compact style?" (/private/tmp/claude-…/-Users-team-repo-Workspace-pr-watch/964595c9-6f62-4ec4-aca6-67362e2aaed0/images/184.png); "yes" to dev/mockups/chat-compact/chat-compact.png panel 2; "there's that empty space again on the left, I'd like left-right alignment"; "also time can be inside the message like in telegram, bottom right corner"; 2026-10-24: "B4" (dev/mockups/chat-compact/panel5-spacing.png, B4, with 4 px in a run and 14 px between senders). Copy its values from that folder's extra.css (the mk5f, mk6-* and mk7-* rules).
   Where: dashboard/ui/chat/chat.css (.cht-list, .cht-m, .cht-b, .cht-n, .cht-card, .cht-under, the phone rules), chatmessage.js (Message, Head, Under, Mark), and a right-click menu in the chat (the app's ⋯ menu look, ui/cardbar's cbmenu). The message box is 22-chat-composer-docked's (.cht-in, .cht-bar): this item leaves it alone.
   Fix:
   1. No avatar column and no name line: the chat's head already says who the session is. Your messages sit at the right edge, the session's at the left; each at most 80 % wide.
   2. Each say, ask and card is a bubble: --radius-m 6 px, no border, padding 8 px (--space-s) / 12 px, line height 1.4, the text's size kept. The session's on --wash, yours on the primary ink at 15 % (color-mix(in srgb, var(--primary-ink) 15%, transparent)). The ask keeps its amber edge inside the bubble; a card keeps its label, title and buttons inside.
   3. The time sits inside the bubble at its bottom right (right 12 px, bottom 8 px, --size-small, --muted): on the last line when it fits, else one line lower (a spacer as wide as the time ends the last line). The ask's "Waits for you" sits before the time, amber. "Read in <sources>" is the bubble's last line. "Show all ›" stays inside the bubble. Nothing under a bubble.
   4. Spacing: 4 px (--space-xs) between one sender's messages less than 5 minutes apart; 14 px (--space-m) between senders, or after a longer pause. The list's padding 8 px top and bottom, 16 px sides; the chat's head 10 px / 16 px (panel 2). Status lines and changed lines stay full width, centred, 14 px from their neighbours.
   5. Copy · Quote: on a session message, hover shows them in a small box on the bubble's top right edge (right 8 px, top -10 px, --panel, a 1 px --hair ring, --radius-m, padding 2 px 8 px, --size-small); "Copied" for 2 s as today. Not shown at rest.
   6. Right-click (panel 7): on a message with nothing selected, the app's menu at the cursor: Copy message, Quote message, Select message (your own: Copy message, Select message). On selected words inside a message: Copy (⌘C) and Quote, which quotes only the selection. Message text selects like any text; ⌘C copies. Escape or a click outside closes the menu.
   7. A phone (no hover): a long press on a bubble opens the same menu.
   8. The working line (typing dots, what it does now, Stop) is a session bubble at the left, no avatar.
   Test: none (page tests parked); the maintainer checks it in the app.
   Docs: re-shoot docs pictures that show the chat.
   Confirmed: the maintainer's "yes", 2026-10-23 (compact); "B4", 2026-10-24.
   Queued: 2026-10-24 01:18

5. **One fold component for every fold: its content after the chevron with a thin line under it, and the chevron and the whole title bar open and close it.** *(L · behaviour)*
   The maintainer, 2026-10-24, v1.253.4: "content should be after chevron, indentation, can be achieved by having a general component" (/private/tmp/claude-…/-Users-team-repo-Workspace-pr-watch/964595c9-6f62-4ec4-aca6-67362e2aaed0/images/188.png: a card's "Ready for review" fold, its rows under the chevron), pointing at st4s1k/scenario-rs gui/src/app/warp-core/expandable (header grid [icon | title], content grid [an icon-wide column with a line at its middle | content]); then "I like fold indent B with the line, makes it easy to find with my eyes what belongs to what" (dev/mockups/fold-indent/fold-indent.png, B; copy its values from that folder's extra.css).
   Where: a shared fold piece beside ui/caret/ (the caret's 18 px column, 6-8 px gap: make one gap), used by every fold: ui/readyfold/ (the card's state fold), ui/bandfold/ (the band heading: its cards are the h2's siblings, so they need a wrapper), ui/mineopen/ (Settled and its sections), and the other users of caretUi, .fcaret and <details>/<summary> under dashboard/ui (about 24 files).
   Fix: the content starts under the title's first letter; a 1 px --line runs down the middle of the caret column from under the chevron to the content's end; a fold inside a fold steps in one more column with its own line. Drop the own left margins and lines that would double it (findings.css .fsettled, .ffix; mineopen.css .mobody's 20 px). A row whose › sits at its right end (.moopen) is a different kind of fold and stays. On a phone the same, the column 18 px.
   Added 2026-10-24: the maintainer, on My tickets (screenshot /private/tmp/claude-…/-Users-team-repo-Workspace-pr-watch/05594dfd-33c3-4ce3-ac14-0dc36daa50a3/images/203.png, story API-1662 with subtasks opened): "can't close the chevron", "subtask chevrons don't work, but also chevrons usually have titlebars as well that close it, like the story itself, it works, do you have a common component for collapsible element?", then "One fold component" to: the shared fold piece owns opening and closing too, not only the look. Opened directly, not through a jump.
   Behaviour (with the look above, in the same shared piece):
   a. The chevron and the whole title bar toggle the fold; links and buttons on the bar (a Jira key ↗, Stages, ⋯, switches) do their own thing and never toggle it. Keyboard: the bar is one button (Enter, Space), aria-expanded on it.
   b. Every fold uses the piece, including My tickets' story card and its subtask rows (dashboard/ui/mytickets/mytickets.js builds them by hand on caretUi today: :45, :142, :154) and the six fold pieces under dashboard/ui (fold, bandfold, draftfold, foldlast, queuefold, readyfold) and the <details>/<summary> users. One open/close state per fold, kept the way each fold keeps it today.
   c. Also check dashboard/ui/tickettab/tickettab.js:34-41: `wanted` (from an address #my-tickets/<KEY>/map) is cleared only when its Stages button is found, so a closed subtask with no map is opened again on every draw; clear it after its one draw, found or not.
   Test first, seen failing: on My tickets, an opened subtask closes by its chevron and by its title bar, and stays closed after the next draw; the story the same; a click on the Jira key ↗ does not toggle.
   Other folds: none beyond the test above (page tests parked); the maintainer checks them in the app.
   Docs: re-shoot docs pictures that show an open fold.
   Confirmed: the maintainer's pick, 2026-10-24.; the behaviour: the maintainer's \"One fold component\", 2026-10-24.
   Queued: 2026-10-24 02:18
6. **Header: "between checks" readable on a coloured header, the interval picker fits its value, and the header's icon buttons hover well on Ocean.** *(S · polish)*
   The maintainer, 2026-10-24, with a screenshot of the Ocean header: "between checks text contrast", and that the picker should adjust its width to its content; on dev/mockups/header-interval/header-interval.png: "Fit the value exactly" (the white "between checks" on Ocean stays as drawn). Then, with a screenshot of the bell hovered on Ocean: "ocean breeze header button hover problem".
   Where: dashboard/index.html (#everyBtn width 96 px, #everyWords colour, renderPresets line 952 the button's words), the ocean header rules in dashboard/common.css (next to `header .version`) or dashboard/ui/shell/shell.css (ocean block, next to `header .gear { color: var(--on-primary) }`).
   Fix:
   1. "between checks" takes the header's own text colour on Ocean: `:root[data-theme="ocean"] header #everyWords { color: var(--on-band); }`, as the title, owner line and version. No new colour; the other themes keep --muted.
   2. The picker is as wide as its current value plus its padding and chevron: drop `width: 96px` from #everyBtn (`width: auto`); padding stays 14 px left, 30 px right, the chevron pinned at 11 px. "1m" is tight, "manual" wider; the picker and "between checks" shift when the value changes. The menu-bar panel's button already is `width: auto`: unchanged.
   3. Hover on Ocean's band. The sun (theme), bell and gear are all `.gear`; `header .gear:hover { background: var(--grey-bg); color: var(--text) }` (ui/shell/shell.css line 39) paints near-white behind their white icon (Ocean's `header .gear { color: var(--on-primary) }` keeps it white), so the icon vanishes. Add `:root[data-theme="ocean"] header .gear:hover { background: color-mix(in srgb, var(--on-band) 22%, transparent); color: var(--on-band); }`. No new token. Power (`filter: brightness(1.08)`) and every other theme stay as they are.
   Test: none (page tests parked; the maintainer checks it in the app, Ocean first, hovering sun, bell and gear).
   Docs: docs/using/header/README.md and docs/using/themes/ if their pictures show the header with the picker (the picker gets narrower, "between checks" turns white on Ocean); re-shoot those that do.
   Confirmed: points 1 and 2: the maintainer's "Queue it", 2026-10-24, on the redrawn dev/mockups/header-interval/header-interval.png. Point 3: the maintainer's "Yes, fold it in", 2026-10-24, on dev/mockups/header-hover/header-hover.png.
   Queued: 2026-10-24 02:18
7. **"End chat session" is a small button, not a muted link, at the left of the chat's ×.** *(S · polish)*
   The maintainer, 2026-10-24: "end chat should say End chat session to be more precise, and should be more than just a hyperlink I think".
   Where: dashboard/ui/chat/chat.js:88 (the head's `<button class="cht-link muted" ...>End chat</button>`), dashboard/ui/chat/chat.css (head rules, next to .cht-head).
   Fix:
   1. The words are "End chat session" (aria-label the same). Nothing else changes in what it does.
   2. It is the app's small button, the same as Stages: `<button class="small">`, base `button` rule (1 px --line border, --panel fill, --radius-m 10 px, weight 550) plus `padding: 2px 12px; font-size: var(--size-small)` (as `.tkact button.small`, `.s2act button.small`). No chevron, no colour: it opens nothing and is not dangerous enough for red. Hover is the base `button:hover` (--grey-bg).
   3. In the head, in this order at the right: the button, then the close mark in its 28 px button (item "Every close mark is one SVG X", built first; the × sits 6 px closer to the edge so its X lines up with the head's 20 px padding). Gap between them 12 px (the head's own).
   4. The New ticket chat shows the button too (no ×: the New ticket button hides it; on a phone its own × stays top right). A borrowed chat (the ticket's own session) still has none.
   Test: none (page tests parked); the maintainer checks it in the app, Ocean Breeze and Dark too.
   Docs: docs pages whose pictures show a chat head (re-shoot); grep docs for "End chat" (docs/using/my-prs/README.md:77 says "no End chat" for the ticket's chat: unchanged, the words follow).
   Overlap checked: WORK.md item 6 (every close mark one SVG X) edits the same head line; build this after it. Items 18, 22 are built. dev/inbox/bugs/71-new-ticket-chat-stays.item uses the same button ("End chat" in its text: read "End chat session" after this). The held item chat-x-hides-continues.item changes what the button does; this one only its look and words.
   Confirmed: the maintainer's "Queue both", 2026-10-24, on dev/mockups/chat-session-end/chat-session-end.png.
   Queued: 2026-10-24 02:18

8. **Opened subtasks on My tickets stand apart: 8 px under each opened subtask's surface.** *(S · polish)*
   The maintainer, 2026-10-24: "there's no spacing between expanded tickets" (/private/tmp/claude-…/-Users-team-repo-Workspace-pr-watch/05594dfd-33c3-4ce3-ac14-0dc36daa50a3/images/203.png: API-2192's surface ends where API-2194's starts). Picture: dev/mockups/mytickets-subtask-gap/mytickets-subtask-gap.png (today and after, Dark and Light).
   Where: dashboard/ui/ticketsubs/ticketsubs.css, `.s2one { margin: -2px 0 2px; ... }`.
   Fix: the bottom margin of `.s2one` becomes `var(--space-s)` (8 px, the app's gap between rows); the top stays -2px, so the caret keeps its place. Closed lines unchanged. Independent of WORK.md item 6 (fold indent): that one changes folds, this one the space between two opened lines; if item 6 rebuilds `.s2d`, build this after it.
   Test: none (page tests parked); the maintainer checks it in the app.
   Docs: re-shoot a docs picture that shows two opened subtasks, if any.
   Confirmed: waits for the maintainer's yes.
   Queued: 2026-10-24 02:18
9. **Every close mark is one SVG X, 14 px, thick, in a 28 px button.** *(M · polish)*
   The maintainer, 2026-10-23, v1.253.4: "those x symbols are always so small, can't you use a nice thick big X svg?" (/private/tmp/claude-…/-Users-team-repo-Workspace-pr-watch/964595c9-6f62-4ec4-aca6-67362e2aaed0/images/185.png: the chat's ×, about 8 px); "3 close mark B 14px" on dev/mockups/chat-compact/chat-compact.png panel 3. Copy its values from that folder's extra.css.
   Where: a shared piece ui/closemark/ (like ui/caret/: html() and its CSS), used by the 30 text × in instructions, rulebuiltin, chat/chatbox, chat/chat, tourchapters, sidechat, didpanel, mergedlist, ticketchat, newticket, rulegroups, cardsteps, merged (grep '×' dashboard/ui).
   Fix: an inline SVG X, 14 px, 2 px stroke, round caps, the muted tone, centred in a 28 px square button; on hover the X turns the title tone over a soft round wash. Each × that closes or removes takes it, with its aria-label kept; a × inside text (a size like 2×) stays.
   Test: none (page tests parked); the maintainer checks it in the app.
   Docs: re-shoot docs pictures that show a ×.
   Confirmed: the maintainer's pick, 2026-10-23.
   Queued: 2026-10-24 01:18

10. **Every corner takes one of three sizes, 8 / 6 / 4 px, or is round; nothing else.** *(M · polish)*
    The maintainer, 2026-10-24, v1.253.4: "can you also reduce the radius used in the app? and make it consistent"; "I like A your pick in radius.png, but I don't like that it affects this: those should be round and pretty" (dev/mockups/radius/radius.png, A; /private/tmp/claude-…/-Users-team-repo-Workspace-pr-watch/964595c9-6f62-4ec4-aca6-67362e2aaed0/images/190.png: the review's step rail, its segments' ends less round in A).
    Where: dashboard/ui/tokens.css:20 and :33 (--radius-s/m/l, --r-surface) and every border-radius under dashboard/ (about 64 files: 18 values today).
    Fix:
    1. Three tokens: --radius-l 8 px (surfaces: a card, the side chat, dialogs, Settings sections, popups, a menu's box), --radius-m 6 px (controls and boxes in a surface: buttons, fields, dropdowns and their items, the chat's cards, the quote box, menu items), --radius-s 4 px (small marks in text: code, kbd, small badges). --r-surface becomes --radius-l. Every border-radius uses one of them; the mockup's map: 18/16/14/12 → l, 10/9/8/7 → m, 6/5/4/3 → s; the dropdown's --dd-r → m; the non-switch 999px buttons → m, the small badges (.pill, .badge, .rtag) → s.
    2. Round stays round: avatars and dots (50%), switches, and every bar: the review's step rail (ui/reviewrail/: .rail .bar, its segments), the check steps' bars (ui/checksteps/: .cs-slot, .cs-bar, .cs-bar.thin) and any other progress or step bar: ends fully round (half the bar's height, or 999px).
    3. 0, 1.5 px and 2 px hairline cases stay; border-radius: inherit stays. Radii written in JS strings take the tokens too.
    Test: none (page tests parked); the maintainer checks it in the app.
    Docs: re-shoot docs pictures only if a page's look changed in them.
    Confirmed: the maintainer's pick, 2026-10-24.
    Queued: 2026-10-24 01:18




## Later (parked, not in the queue)

- **The move-outs (26 items, no visible change).** Parked 2026-10-06 until builders run tests again: restructuring
  code with no test run is the likeliest way to break things silently (the maintainer: "yes"). Their texts:
  `dev/parked/move-outs/`; moving them into `inbox/` with their numbers puts them back, in their
  order (parents first). The map (ARCHITECTURE.md, "The parked move-outs", 2026-10-13) found each one built or
  covered by a queued item: none went back, all stay here.

- **Public copy on the maintainer's public GitHub.** A separate public repository with no mention of internal
  projects, hosts, orgs or teams. Not now. When done: publish from a filtered export (never this repo's history),
  check it with the company-string check, and ask the maintainer what the public copy ships in place of
  `presets/default-presets.json`. The presets in this repo stay exactly as they are.
  Donations (the maintainer, 2026-10-15: "make buy me a coffee a commonly used way to donate, instead of writing my
  personal phone number"): the public copy asks for support through a Buy Me a Coffee link, never a phone number.
  A private copy with the full history is on github.com/st4s1k/pr-watch since 2026-10-15, kept in step by a second
  push address on origin; the public one is still made from a filtered export.
  Then also: the tests job runs there on GitHub (free for a public repo, Mac machines too), and this Mac only reads
  each run's failures and queues them as bugs (the maintainer, 2026-10-13: not possible on the company GitHub, where
  Actions is off and no machine is free).
  Pictures (the maintainer, 2026-10-13: "yes"): the export drops every picture from the history and adds today's in
  its last commit; old commits show none. Old versions do show real names (ticket keys, a service name, a ticket
  session's name, found in 5 files by a scan of 1,517 of 4,534 versions, stopped there), so neither scanning them
  all nor drawing them again. Today's 90 app pictures read clean (mock repos "web" and "api"); the tools' spec
  pictures show real names and stay out, or are drawn again with mock data.
  And Windows (the maintainer's own machine, 2026-10-13: "a compatibility patch ... a release workflow for windows
  as well"): PR Watch runs there and each release has a Windows build from its own GitHub job. To settle at unpark:
  inside WSL (Linux, tmux and Claude Code as on the Mac; the page in the Windows browser; smaller) or native (a tray
  app, Task Scheduler for launchd, no tmux, the bash scripts rewritten; much bigger). About 26 files use Mac-only parts
  (launchctl, osascript, the Swift app).

- **PR Watch in Rust, someday.** The maintainer, 2026-10-13: "how about migrating the app to rust someday?", then
  WASM. Not for speed: the slow parts are GitHub, Claude sessions and the test suite, and the page does little work.
  The gain would be one program for the Mac and Windows (the item above). Once the plugins exist, one plugin at a
  time. It reopens "PR Watch stays Python" (DECISIONS, the plugin architecture): only on the maintainer's word.
  The stack (the maintainer, 2026-10-13: "y"): the core in Rust; Tauri for the app (the system's own web view, the
  menu bar on the Mac and the tray on Windows); the page stays Preact, its components in TypeScript (.tsx), built by
  Vite and type-checked by tsgo (TypeScript 7). That ends "no build step ships" for the page. Not WASM: it draws
  nothing and the page does little computing. Not Blitz or Sciter: each covers only part of the page's HTML and CSS.

## Rules for building

- Build in a worktree on a branch, directly in a session opened here. No build workflow from a service-repo session.
- Items that touch different files may build side by side, each in its own folder `../pr-watch-<item>` on a branch
  named after it. Builders leave WORK.md and CHANGELOG.md alone; the session applies both when it pushes.
- One feature per commit, pushed to `main` as soon as its tests pass; a queue item with several features becomes
  several commits. Each pushed change adds its "### <title>" under "## Unreleased" in CHANGELOG.md. When a few are on `main`,
  cut a release: `bin/release.sh vX.Y.Z` (its notes are that section). Keep each job to
  minutes, not hours.
- The full `tests/run.sh` runs the tests side by side (about 13 min at `TEST_JOBS=4`: five tests job runs in a row,
  2026-10-06; `TEST_JOBS=1` for one at a time). Each test class may be split into parts that each set up again (an
  install is copied, one Chrome per part): a test never relies on what an earlier test changed.
- Before each push, only a parse check of the changed scripts; then push and release. The full `tests/run.sh` runs
  on each release tag in `../pr-watch-work/test` by the runner's tests job, beside the builds, never in the build folder;
  what fails comes back as an S · bug item. Builders write each test first, run only it, see it fail, then pass (2026-10-13, "TDD"); never a full suite or a
  whole module, except a move-out, which runs the test modules of the code it moves.
  Two runs at once slow each other down: a server test can drop a connection under load; rerun that module before
  calling it a failure.
- Do not push this file while a build is running in `../pr-watch-work/dev`: it forces the build to rebase.
- Tests only with the fake gh (`tests/fake-gh`) in temporary HOMEs; nothing may reach real GitHub or the real
  LaunchAgent. Time-based features use the injectable clock, no long sleeps.
- Headless Chrome runs with `--use-mock-keychain --password-store=basic` and its own `--user-data-dir` (otherwise macOS
  asks for a keychain on the user's screen).
- Before calling a feature done, check: can the user do this without leaving the dashboard?
- No personal or company strings in tracked files, except `support.json` and `presets/default-presets.json`.
- Commit messages plain; no tool attribution.
- A running build agent must not be messaged directly (that starts a second copy editing the same files).

## Decisions

In `DECISIONS.md`. Add a new one there the moment the maintainer settles it, with its reason.
