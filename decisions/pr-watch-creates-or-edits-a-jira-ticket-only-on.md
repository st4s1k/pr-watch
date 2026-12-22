---
name: pr-watch-creates-or-edits-a-jira-ticket-only-on
date: 2026-10-21
section: how-we-build
state: in force
---

# PR Watch creates or edits a Jira ticket only on your press, after its preview (2026-10-21).

The New ticket session
drafts; it never writes to Jira (the guard refuses `jira-create.py` and `jira-description.py` to it). Create in Jira…
on the draft's card opens the preview above the reply box. Only **Create it** (or **Update**) makes PR Watch's server
write, from the create screen Jira gives for that project and type. A ticket that may be the same asks "Create
anyway?" first. A Jira that refuses or fails leaves the draft and says why; Errors gets the status and the key, never
the text or a name. An update reads the ticket again first. One changed since it was read is shown again, and
nothing is
overwritten unseen. A ticket made here is never started by My tickets' flow (one kept note per key, `madeinchat.rs`). Start is yours. Pasted
secrets are cut before the session or the thread has them, and the chat says what was cut.
Then (2026-10-26): the draft opens in the main view area, beside the chat, and the card is one row. The card in the
chat is one compact row ("Create in Jira · Task under API-8068 · title…", Open › and Create it). Open › shows the
draft in the main view below the top bar (no sheet, no dimming); the chat stays visible and usable. Fields on the
left (title editable). The body is in the middle at reading width, rendered as Jira will show it (headings, bold,
italic, code, lists, tables). Close ×, Esc and Close close it. A change the session makes while it is open redraws
the body at once and shows "Updated <time> · <what> · Undo"; Undo works from the view and the chat. Nothing goes
to Jira before Create it. One markdown renderer, the one that matches what `bin/newticket/adf.py` sends. Why: the maintainer found the preview unreadable and asked for a full-page popup leaving chat visible. They approved the drawn mockup (`~/.pr-watch-dev/mockups/ticket-popup/a.png`, `b.png`).
Then (2026-11-22) the press is one way to create or update, not the only way. Typing "create it" or "update it" in a chat does the same as pressing Create it or Update. Was: only your press wrote Jira, and a typed "create it" made the session show the draft row for you to press. Why: on 2026-11-22, the maintainer approved all picks including creating tickets by typing "create it" in chat (topic chat-dock, [chat-dock-4]).
Then (2026-12-01) the press is told to the chat's running session, once, with the new key and link, and it goes on by itself. The draft's Create row hides only while the session edits the draft; it stays while the session builds or pushes. Was: nothing told the session, and the row hid during every turn. Why: a session went on asking for a Create already pressed; the maintainer, 2026-12-01, said yes in the dev chat.
Then (2026-12-22, dev chat pick): a Create that got no answer keeps what it sent. The next press looks in Jira for that ticket first, also when the title was changed since, and says that the changes are not in it. Why: a second ticket is harder to take back than a title.
The same words name a change made while Jira is still making the ticket.
Then (2026-12-22) a press with no answer may have made a ticket, and that ticket waits for your Start. This holds also after its draft is gone or changes another ticket. The project and title of that press stay in a note of their own (`losttickets.rs`). A change of such a ticket keeps its key, so a new title does not free it. Why: the ticket may be in Jira, and its Start is yours.
