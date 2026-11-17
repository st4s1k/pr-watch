---
name: a-part-of-the-app-with-a-chat-gives-its-session
date: 2026-10-21
section: how-we-build
state: in force
---

# A part of the app with a chat gives its session the app's tools for that part; the session changes values with them, never the screen's controls alone (2026-10-21).

New ticket's session builds its draft with
`pr-watch-ctl.sh ticket-draft <chat> set | body | edit | needs | show` (`bin/newticket/`): any field of Jira's create
screen, the links, the body. A call that changes the draft is one "Changed: …" line in the chat, with Undo; the
preview shows it at once. The word is in that chat's list only, and only that chat's session runs it. The preview has
no field controls. The session fills them from the newest ticket of the epic (`like`). A field Jira requires that
nothing fills is asked in the chat as a question, never guessed. The maintainer, 2026-10-17: "too many controls, check
write-ticket skill, it handles many parts, it should be used to autofill values", and "there should always be a chat
and the app should have tools to affect the configurations for the given part of the app, that the session can use".
Then (2026-11-14) `set assignee=<name>` looks the person up with Jira's people search, the one mentions use. One
match keeps the account id and shows the name. No match or several refuse the `set`, list names, and the session
asks you in the chat. `set` says "Changed" when the kept value changes even if the shown words stay, and `show`
prints the whole draft. A `show` of a version that has a row adds no row, and the newest row alone has Create in
Jira…. Was: `set` kept any text as the assignee, Jira refused it at your press, and `show` printed only "kept
draft". Why: on 2026-11-14 at 03:47 a draft with a Jira display name as the assignee failed with "Please select a
valid user.". Item draft-assignee-lookup.
Confirmed: "dev chat, 2026-11-14 04:03, night mode, Recommended pick of [jira-assignee-name-1]".
