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
is kept on this Mac (ui.json). Why: the maintainer, "we need some space between chat and main view", "chat should
always be in the viewport, I don't want to scroll to find the chat text input box", "yes"
(~/.pr-watch-dev/mockups/chat-compact/chat-compact.png panels 1 and 4), "28 px"; "the ability to resize the sidebar, given that we
have chat there now, but a general handle to resize would suffice, no matter what's in the sidebar", "Yes" (panel 6).
2026-10-24: "gap is a kinda big", then "16 px, line on hover" (~/.pr-watch-dev/mockups/column-gap/column-gap.png), replacing 28 px
(20 px at 1100 px).
Then (2026-11-03) below it, at the window's bottom, the page's own end padding (28 px), not 16 px, and the height
follows the scroll. Why: 16 px under it grew the page 12 px on every scroll. So its height was frozen at the top, and
an empty band showed once scrolled (dev/topics/images/341.png). The maintainer, 23:36: "yes to both, build it now".
Then (2026-11-19) the side pane holds every chat you opened as a tab, in one strip over its head. New ticket is a tab
too and leaves My tickets' column; on a phone it is the 50 % sheet. A tab's × hides its chat and touches no session,
and the card's Chat button brings it back. Tabs live while the page is open, not after a reload. A tab's mark is waits
for you (amber, a ready New ticket draft counts), then unread (blue), then working. Why: switching from a Ticket chat
to New ticket closed the first. No place listed the open chats. The picture is ~/.pr-watch-dev/mockups/chat-tabs/sheet.png,
option A. The maintainer, 2026-11-18 about 23:33: "lgtm", to A and the picks for
[chat-tabs-1] to [chat-tabs-3].
Then (2026-11-22) the egui window replaces the side column with the chat dock, a pane on the right by default that moves like any dock. The tab rules carry over. A tab's × hides its chat, the card's Chat brings it back, and a mark shows waits for you, unread or working. The gap, the resize handle and the 50 % phone sheet belong to the web page and go with it. Why: the maintainer, 2026-11-22 02:29, "it needs to be a sidebar, or whatever dock, by default on the right as a sidebar".
