---
name: the-tour-follows-the-page-an-item-that-adds
date: 2026-10-09
section: how-we-build
state: retired
---

# (Retired 2026-11-23) The tour follows the page: an item that adds, removes or changes a part changes its stop in the same commit.

It runs in chapters, in this order. They are Main page, My PRs, Panels and menus, Settings, Menu-bar panel
(`dashboard/ui/tourchapters/`). Inside a chapter the stops follow the page's reading order. Each one is below the one
before, or on its row to its right. A stop in a panel or a menu the tour opened counts in that one. Each card is a
tooltip, not a manual. It has a title of up to 4 words and one line of up to 15, written to the writing-std skill
(screen text). A stop whose part is empty shows an Example, never a bare heading. Chapter 1 walks the header left to
right, the tabs and the links (on the tabs' row, so after them, not last). Then it walks Your turn, one card and its
buttons, each band and Merged today, then the side column. On a phone it is the same order. Each band has its stop. A
band with no PR shows an example band in its place (ui/tourexample/, bandFold.sample). dashboard_bytes raised.
Reviewing now's example has liveLock, like a lock read from GitHub, so its card draws the stages' bar (141 bytes:
`dashboard_bytes` raised). Chapter 2 opens the My PRs tab (ui/tourtab/) and walks the tab, Auto-rebase and the flow.
Then it walks one PR of yours from top to bottom. It takes its row and sentence, a required check that runs, its
findings with their owners, its steps, Auto-fix and Review now. Then it walks your merged PRs. They all light the
first opened card, and a part it lacks has no stop. With none opened, an Example row with findings stands after your
PRs (dashboard_bytes raised). Leaving the chapter gives your tab back. An example goes when the tour moves on, so what
follows may take its place. Chapter 3 opens each panel and menu (ui/tourpanel/), in the header's order and then the
link row's. They are the interval menu, What's new, Themes, Logs, Activity, Sessions and Errors, with one stop per
part. It closes each before the next. Notifications, Power and Check for updates are shown, never pressed. It sends
only reads, and what it opened is inert under it. An empty list (events, Activity, Sessions, Errors) shows an Example
row (dashboard_bytes raised). The first setup starts chapter 1; Settings' Take the tour and the app's menu open the
menu of chapters (rows, no pills). A part only in Settings is named in the stop of what it serves. Chapter 4
(ui/toursettings/) starts at the gear, then walks each section in the sidebar's order. In each, it walks its heading,
then every setting in the order on screen. For the rules, that is their heading, each group, Add rule, Effective
settings, Groups. Then Search, the sidebar's foot and the Save bar, in reading order. On a phone: the list of sections
first, the frame's stops on the list. The tour opens and closes Settings and saves nothing. Every setting has its
stop. A new one without fails the tour's test (dashboard_bytes raised, about 8 KB). Chapter 5 (ui/tourmenubar/) is
walked in the menu-bar panel only, in the desktop app. It walks Power, the picker, Check now and the state. It walks
each tile picked with its list (an empty one shows an example row), then the switches, the menu's rows and Quit. The
tile you had picked comes back, closing the panel ends it. The app window's menu of chapters offers it (a browser's
never). Picked, the app opens its panel at #tour/panel (ui/tourplace/). The panel walks it once by itself at its first
open with tiles. #tour/main, the first setup's way in, makes it walk it again (dashboard_bytes raised, about 9 KB).
The panel is as tall as its page. So a stop with no room above or below for the whole card (the switches) makes the
page as tall as the card needs. It stays so until the next stop or the tour's end (tourMenuBarChapter.room(),
dashboard_bytes raised, about 1.6 KB). An example keeps its parts' names (data-part). The stops of chapter 2 light
them by name.
Why: the maintainer: "don't forget to update the tour while adding/removing features"; parts shipped without a stop.
Then: "the walkthrough guide needs to do the same" (cover the settings). Then (2026-10-09): "it jumps around", "those
are explanation tooltips not manuals", and "go, queue them" to the five chapters and the word limits. Then
(2026-10-09): "doesn't show Your turn example item, should go over the whole main page", and "go, queue them" to "My
PRs: a row, its steps, its findings, Review now, Auto-rebase and Fix". Then (2026-10-09): "doesn't cover the whole
app", and "go, queue them" to "the tour opens each one, walks it, then closes it". Then (2026-10-09): "the settings
tour doesn't cover everything", and "go, queue them" to "every setting gets a stop, in the order shown on screen".
Then (2026-10-09): "go, queue them" to "Menu-bar panel: its own short walk, shown only in the desktop app".
Why, the words (2026-10-09), after builds grew the stops to 15-143 words: "what are you writing romances? did you even
use writing-std? ... those are explanation tooltips not manuals". The build prompt had sent only release notes through
writing-std; the tour also jumped around and skipped most of Settings.
Then (2026-10-31, the switch): Settings and the setup are pages of their own (prw serve: `/settings`, `/setup`), not a
dialog of this page. So the tour cannot light their parts. The Settings chapter is two stops at the gear
(`ui/toursettings/`). The dashboard only links to the new pages (the gear, `#settings/<section>`, Re-run setup and My
tickets' Connect Jira, with the token).
Then (2026-11-20): there is no tour. The egui window gets none, and from now on an item no longer changes a tour stop.
The web tour stays only until the web window goes, and gets no new work. Why: the maintainer, 2026-11-20: "we can
drop the setup and tour guide shenanigans, it should be intuitive enough".
Retired (2026-11-23, the dev chat added this on the maintainer's word). The egui window has no tour, and part 36b deleted
the web tour (`dashboard/ui/tour*`). An item changes no tour stop, and BUILDING.md, the build prompts and the ux-check
skill no longer ask for one. The maintainer, 2026-11-23, from the live try of the egui window: "no tour at all". The
Welcome tab stays and lists what the setup lacks. The name stays.
