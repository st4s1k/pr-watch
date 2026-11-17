---
name: one-dropdown-of-our-own-never-the-systems-list
date: 2026-10-09
section: how-we-build
state: in force
---

# One dropdown of our own, never the system's list.

Every choice list on the page is `ui/dropdown/`. It is a Preact
list in one box over the page, on `ui/floatmenu/`'s placing, keys and outside press. It is as wide as its widest
choice, never past the window. It opens upward when there is no room below, and scrolls past about 10 rows. The up and
down arrows, Enter and Esc pick, typing narrows it, and the control keeps the focus. So a screen reader reads a
combobox and its listbox. A word to pick is a button. Its value is the choice in force, and its choices sit in
`data-choices`. A field to type in names its list (`dropdown.list()`). There Enter picks only a row lit with the down
or up arrow. A pick sends input, change and pick from the control. Every other choice is a box (`dropdown.box()`). It
is a button with the choice in force and a drawn chevron. Its size is set per place (a field, a filter, a card's
moves, a finding's mark). A menu (`data-dd-menu`: a session's name on a card) keeps its words, and each pick acts, the
same one again too. A row that is `off` reads muted and is never picked. An open list closes when its control is drawn
again, and follows it when the page moves it. A filter fills by `dropdown.filter()` ("All" first, the choice in force
kept while it is there). A time field is `ui/timefield/`. Its presets and its unit are boxes, and Other is in its list
only while it is in force. The setup page loads the dropdown and the time field (`dashboard/pages.py` `SETUP_UI_JS`,
`SETUP_UI_CSS`). It keeps its own CSS in `@layer base`, as the page does, so a component's style wins. No select or
datalist is left in `dashboard/` (tests/test_architecture). The menu-bar panel's native menu rows stay, because the
panel is frozen.
Why: the maintainer, 2026-10-09, when a rule's author list showed as narrow as its field ("bayv", "Dani"): "how about
we create a plugin or component whatever for the dropdown ... this way we have more control and don't rely on macos",
then "makes it a feature, and removes the bug fix".
