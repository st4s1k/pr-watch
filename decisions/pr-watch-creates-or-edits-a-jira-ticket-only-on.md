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
overwritten unseen. A ticket made here is never started by My tickets' flow (`created.json`). Start is yours. Pasted
secrets are cut before the session or the thread has them, and the chat says what was cut.
Then (2026-10-26): the draft opens in the main view area, beside the chat, and the card is one row. The card in the
chat is one compact row ("Create in Jira · Task under API-4657 · title…", Open › and Create it). Open › shows the
draft in the main view below the top bar (no sheet, no dimming); the chat stays visible and usable. Fields on the
left (title editable). The body is in the middle at reading width, rendered as Jira will show it (headings, bold,
italic, code, lists, tables). Close ×, Esc and Close close it. A change the session makes while it is open redraws
the body at once and shows "Updated <time> · <what> · Undo"; Undo works from the view and the chat. Nothing goes
to Jira before Create it. One markdown renderer, the one that matches what `bin/newticket/adf.py` sends. Why: "this
is unreadable, I would prefer it open as a popup, like the state diagram, over the whole page that I can inspect",
"but can I chat about it if I want changes?", "let it use the main view area, and leave chat visible"; to the
mockup (`~/.pr-watch-dev/mockups/ticket-popup/a.png`, `b.png`), "Yes, as drawn".
