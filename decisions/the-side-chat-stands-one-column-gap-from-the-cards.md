---
name: the-side-chat-stands-one-column-gap-from-the-cards
date: 2026-10-23
section: how-we-build
state: in force
---

# The chat stands in a dock on the right of the window, one tab per chat. On the web page the side chat stood one column gap from the cards and always fit the window (2026-10-23, gap 2026-10-24, dock 2026-11-22).

One gap, 16 px
(--cols-gap, --space-l), at every width, around it. It is from the cards, above it when stuck, below it at the
window's bottom. At the page's top it starts where it does; scrolled, it sticks one gap from the top. Its thread
scrolls inside; the message field never leaves the window. The side column, whatever it shows, has a resize handle in
that gap (2026-10-24). It is 12 px wide, centred, its line hidden until hovered, focused or dragged, then a 2 px
focus-tone line. A drag sets the width from 320 px to half the page, and a double-click goes back to 400 px. The width
is kept on this Mac (ui.json). Why: the maintainer wanted space between chat and main view, with the chat input always visible. They accepted panels 1 and 4 of `~/.pr-watch-dev/mockups/chat-compact/chat-compact.png`, picked 28 px, and approved panel 6's resize handle. On 2026-10-24, they narrowed that gap to 16 px with a hover line (`~/.pr-watch-dev/mockups/column-gap/column-gap.png`). That replaced 28 px (20 px at 1100 px).
Then (2026-11-03) below it, at the window's bottom, the page's own end padding (28 px), not 16 px, and the height
follows the scroll. Why: 16 px under it grew the page 12 px on every scroll. So its height was frozen at the top, and
an empty band showed once scrolled (dev/topics/images/341.png). The maintainer approved both fixes to be built right away.
Then (2026-11-19) the side pane holds every chat you opened as a tab, in one strip over its head. New ticket is a tab
too and leaves My tickets' column; on a phone it is the 50 % sheet. A tab's × hides its chat and touches no session,
and the card's Chat button brings it back. Tabs live while the page is open, not after a reload. A tab's mark is waits
for you (amber, a ready New ticket draft counts), then unread (blue), then working. Why: switching from a Ticket chat
to New ticket closed the first. No place listed the open chats. The picture is ~/.pr-watch-dev/mockups/chat-tabs/sheet.png,
option A. On 2026-11-18, the maintainer approved option A and the picks for `[chat-tabs-1]` to `[chat-tabs-3]`.
Then (2026-11-22) the egui window replaces the side column with the chat dock, a pane on the right by default that moves like any dock. The tab rules carry over. A tab's × hides its chat, the card's Chat brings it back, and a mark shows waits for you, unread or working. The gap, the resize handle and the 50 % phone sheet belong to the web page and go with it. Why: on 2026-11-22, the maintainer asked for the chat to be a dockable pane that defaults to a right sidebar.
