---
name: settings-is-in-sections-with-a-sidebar
date: 2026-10-13
section: product
state: in force
---

# Settings is in sections with a sidebar.

General, GitHub, Checking, Automation, Reviews, Usage, My PRs, Tickets,
Repos & rules, Jira, Updates, Claude Code, Phone, then Advanced apart. Reference repos are in Repos & rules, under the
watched repos. Jira holds only the Atlassian login, which is site, work email, API token and Jira team. Tickets holds
what PR Watch does with tickets, the tickets folder too. A second planning platform would get its own login tab next
to Jira, as GitHub has. Why: the maintainer, 2026-11-10, asked whether Tickets and Jira should merge in case another
planning platform comes. The two tabs were kept and no other platform is planned. One section at a time, a search over
all of them. One line of help per field with More, the Save bar pinned with the sections it changes. Below 700 px: the
list of sections (each with a line of what it holds), then one section with "‹ Settings" back. `#settings/<section or
key>` opens there. Why: the maintainer: "anything about improving the layout of the settings to be more intuitive?",
picked the sidebar; then "there should be a different display for phone settings, those we agreed on are good on
desktop"; then (2026-10-15) "jira and references should be split, you have repo stuff in jira settings tab, move the
references to somewhere relevant in settings"; 2026-10-13: "github settings should have a separate tab in settings"
(GitHub holds the host, the login and Check GitHub access). Automation holds every switch PR Watch turns by itself, in
three groups in the order things happen (Your tickets, Your PRs, Teammates' PRs). They use the same keys as the
steppers of My tickets and My PRs (one state, two places). Their numbers and lists stay in Reviews, My PRs and
Tickets. A switch whose item has not shipped is not shown. Why: the maintainer, 2026-10-13: "those flow configs can be
a separate tab on settings, enabling and disabling certain automated features that are default", "this doesn't mean
toggles should go away in My PRs/tickets". The My tickets stepper names the first switch that is off, "stops at Merge:
off". The page grows about 2.2 KB (the component, the tour's stops): `dashboard_bytes` raised. Then (2026-10-27): your
instructions live in Claude Code, not Tickets. Claude Code is how Claude works for you, the sessions PR Watch starts
and the ones you open. The maintainer: the instructions in Tickets "seem unfitting". Then (2026-11-05): the Rust
Settings and setup pages take the look of the last page before htmx (74b3a5d99^), with every later change kept on top.
They link the main page's own live styles through `/look.css`, so both pages share one look and one set of tokens.
Only the styles of Settings alone came back from git (da987264d). Why: the switch deleted those styles and the new
pages were written plain. The maintainer: "port the layout, don't reinvent", "the latest version before HTMX", "plus
improvements on top of it". Then (2026-11-05): its controls come back as the old page had them. Every choice is our
own list, never the system's. It is drawn as a word with a dotted underline and a small caret, no box and no fill. An
interval is a preset, or a number and a unit. The Jira moves' statuses are a pick of the statuses read from Jira. A
model and an effort name what runs ("Default · Opus 5.5"). Working hours are two 24 h text fields. The Usage limits
are a grid. A heading, a name, a control and a help line each have one size. Why: the maintainer: "check the old app,
before htmx better, cause it was a bit different, the inputs, the buttons, dropdowns, hovering actions etc, not only
visual placement and style"; "would be nice to have dropdown pickers with an underline, without the background". Then
(2026-11-06): text and number fields are on the dotted underline too. No box and no fill at rest; a soft box on hover
and focus. An empty one shows a grey example. A click on the value side focuses it. The search and a box of several
lines keep their box. Control text goes back to 14 px. The dev chat added this, from the topic app-look-parity. Then
(2026-11-06): solid means type, dotted means pick. A typed field (text, number, password, the title you rename in the
header) has a thin solid line. It is neutral and at least 3:1 against the panel in every theme (WCAG 1.4.11, the token
`--field-line`). A dropdown keeps its dotted line; typed fields were dotted too. On hover and focus the line, or the
box, takes the theme's accent (`--hl`, green in Spring, amber in Steampunk). Both number fields show their arrows on
hover and focus only. Mode's chosen segment wears the accent too, not blue. A typed value starts where a dropdown's
word, the switch and the tiles do. The sidebar's chosen section, links and Uninstall share one left edge. The bar with
Undo last save is at the bottom of the sheet, whatever the content, and "Config file" names the path above it.
General's fold is called "More options"; the sidebar's page keeps "Advanced". The dev chat added this, from the
Settings › General look findings. Then (2026-11-07): every toggle in Settings is an IntelliJ-style checkbox, one
column at every width. The box is dark like an empty one, with a green tick (`--primary-ink`) and a green border when
checked, never a solid green fill. A toggle's row is the box, then the label (regular weight), then the "?". Rows
stand 29 px apart, flush left, inset 20 px under a group title. The title has a 1 px line running right from it to the
content edge. A click on the label flips the box (a real label), a click on the "?" does not; the keyboard focuses the
box with a ring. A switch alone among other fields is a checkbox row too. So are the Repos' Auto review, Phone, the
Claude Code tools and a part like Resume or Working hours. Keys, defaults and saving are as before. The maintainer,
quiz 02:40: "1: checkboxes, one column", from his words "what if we replace toggles with checkboxes and make vertical
spacing between labels smaller, tighter, like in intellij"; then 02:41: "I expected a dark bg and green checkmark for
checkbox, also let's see all toggles in settings replaced with intellij style checkboxes". Was: a group's switches
were boxes, two to a row on a wide page (a container query on `.cfgmain` at 520 px). A lone switch was a plain row
with its switch. The maintainer had picked A (a line between the columns, 02:11), then B: "I actually like this"
(02:15). B is replaced; A stays dropped. Then (2026-11-07): a checkbox has one thin neutral line, ticked or empty
(`--field-line`, 1 px). Only the tick is green, so the green border above is gone. The row under the pointer gets a
faint wash (the text colour at 5 %, as My PRs' rows, no new token) and the pointer hand. On a checkbox row the wash
covers only what clicks, which is the box, the label and the "?". On a repo row in Repos it covers the whole row,
which opens the repo. "Read my plan's usage" is a checkbox row of its own. Its box is left of its title and the
numbers sit under it. The "Spend less" line has its "Model per review ›" link again. Why, the maintainer at 12:10:
"can checkbox border not be colored and thinner?" and "highlight on hover a bit to show what is selected and can be
clicked". His quiz pick at 12:25: "Build B (Recommended)". Was: a 1.5 px border, green when checked; no mark under the
pointer; the Read box alone under the numbers. Then (2026-11-07): a typed field and a dropdown change their hover and
typing, not their rest. Under the pointer they get the faint wash of the rows (the text colour at 5 %), top corners
rounded, and the line stays neutral. While you type there is no fill and the line is 2 px in the theme's accent, with
no ring. A dropdown keeps its dotted line and gets the same 2 px accent line in focus. The line grows in place of a
padding, so nothing moves. This changes the soft box on hover and focus of 2026-11-06 above (the line or the box takes
the accent). Why, the maintainer at 12:15: "there's this dark rounded background on hover ... is that how inputs were
decided?"; his quiz pick at 12:31: "Build B (Recommended)". Was: a dark rounded box with the accent line on hover and
in focus. A dropdown under the pointer had an accent line and chevron, and a ring in focus. Then (2026-11-07): a box
that turns other content on greys it while the box is off. Everything it controls is at half strength and takes no
click, as a disabled box already does. That is the numbers, the words, the pickers and the clock fields. The parts
keep `disabled` for the keyboard. The "?" stays live. The line "Turn on the read to see your plan and this in %."
stays bright. The boxes: Read my plan's usage (its figures, the four limits), Working hours (From, to), and Resume
with its Gap and Outside the hours. Why, the maintainer at 12:49: "if a checkbox and text controls some content
underneath, if checkbox is off, content is grayed out, for example for read my plan's usage"; his quiz pick at 13:00:
"B, hint stays bright (Recommended)". Was: only the controls were dimmed, by the browser. The figures, the names,
"From" and "to" stayed bright. Resume's Gap and Outside the hours were never gated. Then (2026-11-22): the window adds
Credentials, the logins beside GitHub and Jira, which today is Claude Code's. Then (2026-12-02): Credentials goes and its provider sign-ins sit at the top of AI provider. Keys is called Shortcuts. Why, the maintainer, 2026-12-02, "some good point" and "yes on all", after Gemini said Credentials is a leftover of the API-token days and Keys reads like API keys.

Then (2026-12-15): Settings consolidates from 14 sections into 8 in Plus and 6 in base PR Watch (`General`, `Accounts`, `Repos & rules`, `Reviews`, `My PRs`, `Tickets`, `AI provider`, `Shortcuts`), moving the 13 model rows into a collapsed fold under `AI provider` and folding `Automation`, `Appearance`, `Checking`, `Updates`, `GitHub`, `Jira`, and `Advanced` into their logical owners (`decisions/settings-has-8-sections-in-plus-and-6-in-base.md`).
