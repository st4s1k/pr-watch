---
name: speed-and-weight-are-budgets-measured-by-tests
date: 2026-10-22
section: how-we-build
state: in force
---

# Speed and weight are budgets, measured by tests.

Third-party code only vendored, each library ≤ 10 KB gzip and
≤ 15 KB together of what always loads. A bigger one loads only when it is used. The store tells a component only
about its own slice, and it renders again only when that changed. The dashboard's render of its data ≤ 150 ms, a
change to one component ≤ 16 ms, the panel's render ≤ 80 ms (`tests/test_components.py`). The page as served, its
always-loaded JS, CSS and markup (today about 490 KB, the goal 120 KB), may only shrink. A build that makes a budget
worse needs a line here, then `python3 tests/test_architecture.py --raise <count>`.
Raised once by about 3 KB for the Mac app's feel (`native.js` and `native.css`, on every page, also the logs and the
setup). That is what that item is. And by about 5 KB for the Update dialog that names the running jobs
(`ui/updatejobs/`). A component is always served (the gallery shows it), and the dialog must open at
once. And by about 8 KB for Rebase now (`ui/rebase/`, its question, Rebase all, the panel's row), the
same reasons. And by about 4 KB for the start guard (`startguard.js`). It must run before every other
script, so it cannot load later. And by about 5 KB for What's new's Earlier releases (`ui/whatsnew/`,
with the release notes it took out of index.html). A component is always served, and the update dialog
shows its notes at once. And by about 10 KB for the panel's picker menu (`ui/pickmenu/`, `ui/duration/`).
A component is always served, and the menu opens at once. And by about 1 KB for a channel's leave, no
answer and closed note (`ui/channel/`, its gallery states) and a finding's why. The card shows them as they come.
And by about 3 KB for the channel box (`ui/channel/`, each side busy, idle or gone). It moved out of index.html as a
component, and a component's gallery states are always served.
And by about 0.3 KB for review before the push. The card's Ready to push, its "fixed locally" mark and count, and
"reviewed before the push" are words of the My PRs card. That card is always served until it moves out (its own item).
And by about 6 KB for Reduce animations (`ui/motionfield/`, `theme.js`, the still spinner and the sweep's second copy
of the words). The switch is in Settings, but the motion rules run on every page before it paints.
And by about 0.5 KB for two of the page's own races that flaky tests showed. A read that comes back older than a
reviewing card's step reads again. The tour lifts what it lights when its card has no room beside it (a phone). Both
live where the page reads and where the tour places its card, always served until the tour moves out.
And by about 2 KB for Send to channel (`ui/channel/`, its buttons and the press that copies a join line at once). The
buttons are on every My PRs card, and the clipboard must be written inside the click.
And by about 3 KB for the Auto-fix switch (`ui/autofix/`, its gallery states) and Settings' "Open a channel for
findings by itself". The switch sits on the My PRs title and must flip at once.
And by about 0.8 KB for a My PRs card behind another PR's branch (`ui/rebase/`). It has its base by name on the first
line, cut to fit, and "1 commit of feature/x (#72) is not in this branch". They are the words of every card behind its
base.
And by about 7 KB for one look across the app's first part (`fonts.css`, the switch, tab and heading rules, the look's
shades in `ui/tokens.css`). Every page paints in it from the start. The font files are not in it. Each loads on its
own, only when the page shows a character of its range.
And by about 20 KB for its second part. They are the rows (`ui/prrow/`), Reviewing now's bar (`ui/reviewrail/`) and
the line between rows (`ui/hairline/`). The rest are Recent (`ui/recent/`), the header row and the side column
(`ui/shell/`, the stepper in `ui/workers/`). The main page paints in them from the start; index.html
lost the card CSS they replace.
And by about 8 KB for its third part. It has My PRs' rows (`ui/minerow/`), each finding on one line with its fold
(`ui/findings/`) and the header's look (`ui/mineflow/`). My PRs paints in them from the start; index.html lost the
card and findings CSS they replace.
And by about 4 KB for its fourth part. It shows what a PR of yours waits for and on whom, under its row's words and as
the opened row's first sentence (`ui/minesay/`). The tour's words for them are counted too. The stage line lost its My
PRs parts no row draws (the Next check countdown, the result's count of teammates' comments).
And by about 0.04 KB for "no ticket" on a My PRs card whose PR names no ticket. It is a word of that card, always
served until it moves out (its own item).
And by about 0.4 KB for a review's join that was never sent (`ui/channel/`, "the review was not told to join: Open
terminal and press Enter", "idle, not watching", its gallery state). The channel box must never say joined for it.
And by about 0.15 KB for a finding already in the channel (`ui/channel/`, "in api-199 since 20:58" and Send all gone
when nothing is left to send). They are the words of every My PRs finding.
And by about 0.4 KB for an update whose jobs all ended (`ui/updatejobs/`, the hover's "Nothing it waited for runs now"
and Update installing at once). The Update button and its dialog must say it at once.
And by about 1 KB for the PRs that follow a rebase (`ui/rebase/`). It has the question's Follows row and Base label,
Rebase now on the card of a PR left behind, and their gallery states. The question must name them before the push, and
the card must offer the move at once.
And by about 5 KB for telling your session (`ui/channel/`). It has who pr-watch tells, the picker of the sessions on
the branch, Stop telling and Tell again, and their gallery states. Every channel box shows them as they change.
And by about 1.3 KB for cards that stay sharp when the page shows again (`ui/cover/`). It has the cover's facts as
plain functions of the state and the clock. The cover's facts moved out of index.html with them, and the cover must
say why the moment the page shows.
And by about 7 KB for Settings' rows checked as you type (`ui/rowcheck/`). It covers each repo, rule and group by the
rule Save applies, and its mark on its own row. Save's problem is kept there until the row changes. One mistake must
mark one row the moment it is made, and clear the moment it is fixed.
And by about 4.5 KB for a rule's repo that follows a rename (`ui/rulerepo/`). The dropdown keeps the repo the rule
means. A repo no longer watched shows in red. Each rule's repo is kept when the form is drawn again unsaved. A new
short name must show in every rule as it is typed.
And by about 2.7 KB for each PR's own Auto-fix (`ui/autofix/`, the card's switch and what it sent, its gallery
states). The switch sits on every My PRs card and must flip at once.
And by about 0.8 KB for Beta updates. They are the Updates switch in Settings and its help, and the tour's words. They
are also "beta" next to a pre-release's version in Update, its dialog and What's new, and the component's gallery
state. Settings is always served, and the word must show wherever the version does.
And by about 4.3 KB for the ticket's criteria on a My PRs card (`ui/findings/criteria.css`, "AC 6 of 7 met · 1 partly" and its
rows; `ui/findings/`: critical first, its word, "2 findings · 1 critical"). The card shows them as each review ends;
the findings list moved out of index.html with them.
And by about 0.17 KB for the recheck of your own PRs: "recheck since 3b57126" on a My PRs card and the tour's words
for it. These are always served until the card moves out (its own item).
And by about 0.55 KB for a queued PR a free worker takes (`ui/queuestart/`, no Go first, the panel's "starting", the
tour's words). Every card and the panel's queued row must say it the moment the queue changes.
And by about 6.4 KB for a reviewing card's steps (`ui/cardsteps/`, the six steps, What the review did, the finished
fold, the tour's words). Every reviewing card shows them the moment the pass moves, and a finished card at once.
And by about 0.5 KB for every band newest first (`ui/recency/`). It has the sort by each PR's last activity, shared by
the bands and My PRs' groups, and the tour's words. The bands are drawn in that order at once.
And by about 13 KB for Sessions (`ui/sessions/`). It has the sheet beside Activity, its rows and their words, and End
it. It also has the count on its link and the panel's row, Export moved out of index.html, and its gallery states. The
count shows on every page, and a rogue session must show the moment the sheet opens.
And by about 10 KB for Model per review (`ui/reviewmodels/`, Settings' row per kind, its help and the trial's line).
And for Activity's Models this week (`ui/modelweek/`), each with its gallery states. Settings and Activity draw them
the moment they open, from what their answer already holds.
And by about 7 KB for the "?" after each switch's name (`ui/switchhelp/`, its gallery states, and every switch's words
from `bin/settings/switchhelp.py` in the page). The switches are always shown and their words must show at once; the
switches' old hover titles, which said the same in other words, went.
And by about 0.15 KB for two cuts the gallery found. Model per review's rows take one column by their own width (a
container query), not the window's. The panel's Working hours row gets back its switch's empty sides.
And by about 0.7 KB for Base moved on a My PRs card built on another open PR (`ui/rebase/`). It has its grey word and
muted line, red again on a skipped rebase, the band's count, and the tour's words. They are the words of every card
behind its base.
And by about 2 KB for My PRs' Auto review (`ui/mineswitches/`). It has its switch next to the title and the panel's
row, which Auto-rebase's now shares, its Settings field and its "?" words. It is a switch the maintainer asked for by
name.
And by about 1.3 KB for the question before more workers (`ui/workers/`, with the ring and its CSS it took out of
index.html). The question reads "Add another PR-review worker?", past 4 what each review took on this Mac. ▲ must ask
at once.
And by about 1.8 KB for the tour's card on a short window (`ui/tourspot/`). It has where the card goes, and its words
cut to scroll when no side of what it lights holds it whole. A card over what it lights hides the stop it explains,
and the tour is always served until it moves out.
And by about 0.3 KB for the Stale main link (`ui/stalemain/`). It has the PR's page and the status's words, shared by
others' pill and your cards' Behind main, and the tour's words. The run on main it opened said nothing of the PR.
And by about 2.4 KB for settling each finding (`ui/findings/`). It has its state line, both positions and the two
picks of "your call", Left as is in its box, and a fallback beside the fix. It also has the card's first line and the
tour's words. They are the words of every My PRs finding, always served until the card moves out (its own item).
And by about 4.9 KB for a reply that reads as written (`ui/thread/`). It has its parts, lines, lists, code, a diff's
one line and its gallery states. `ui/fold/` holds the fold moved out of index.html, also a diff's Show. Every
finding's thread shows at once, and one reply had pasted a staged diff several screens long.
And by about 6 KB for what waits for your call and Auto-push (`ui/needsyou/`). It has the header's Needs you · 2, the
card's amber needs your call, and its gallery states. `ui/autofix/` has the switch beside Auto-fix and the line under
the findings. The tour's words are counted too. The header's link shows at once on every page and in the panel. A
component is always served until the card moves out (its own item).
And by about 1.5 KB for the note next to Auto-fix of what waits for a session on the PR's branch (`ui/telling/`). It
has its words and the sessions on other branches, the card's empty line moved out of index.html, and the tour's words.
"No Claude session on <branch>" read as if nothing went on.
And by about 4 KB for Health's Check again (`ui/health/`, "Checking…", the line of what came of it, the changed lines
lit). Health's code moved out of index.html with it: "I press check, get no visual feedback".
And by about 1.3 KB for Enable Auto-push (`ui/autofix/`, the title's switch beside Enable Auto-fix and its gallery
state, its "?" words; the tour's words): "Push by itself should be Auto-push with a global toggle as well".
And by about 3 KB for the header's words (`ui/headerfit/`). It has Buy me a coffee's and Update's words measured
against the header's one row, the fixed widths gone from index.html: "why is buy me a coffee button small? doesn't it
have enough space?".
The count took the JS and CSS alone until the page shell (`ui/shell/`) moved the page's markup into its component.
Since then it takes the whole page, so markup a component takes over moves and never adds. It rose once by the 14 KB
of markup it had left out. It rose by about 4 KB for the shell itself (its gallery states, the tabs' slice).
And by about 5 KB for the failing-check pass on My PRs (`ui/ci/`). It has its reading folded under a check's line,
Copy as prompt and its gallery state. It also has its setting, its rules' box, its queue rows and the tour's words.
The card shows it as it comes.
And by about 8 KB for Settings' foot and Undo last save's list (`ui/configundo/`, `ui/settingsfoot/`, the Uninstall
dialog's words, the tour's stop). Undo is a destructive action whose dialog must say at once what it changes
back.
And by about 10 KB for My PRs' flow and Merge (`ui/mineflow/`, `ui/mergeline/`, Merge's help words). It also has
Settings' My PRs section, the tour's words and its two stops. The switches are the header's, drawn with the page.
And by about 10 KB for our own dropdown (`ui/dropdown/`, its list, keys, placing and typing, its gallery states).
`ui/textwidth/` stays for the Groups' names column. The app's WebKit drew the system's list as wide as its field, and
the maintainer: "dropdowns for the rules cut off names", then "don't rely on macos". And by about 6 KB when the page's
other lists moved onto it (its box, menu and filter, their gallery states). And by about 1.4 KB when the time fields
moved onto it (`ui/timefield/`, its gallery states). And by about 10 KB for Your scroll stays yours (`ui/inplace/`,
`ui/scrollhold/`). The maintainer, 2026-10-22: "I want my scroll to be mine and nothing else to affect it."; every
redraw runs through them.
Then (2026-10-25) the page serves JS without its comment lines, as CSS without comments; the baseline went down to
the new count (1107396). Why: the page grew 25 KB over about 70 items, each below notice.
Then the page serves CSS without its line indents too; the baseline went down to 1103448.
Why: the maintainer: "performance is important, quick updates, callbacks, no heavy libraries and bloat".
Then (2026-10-29) a page's own style and script follow the same rules, and Settings › Usage's chart loads the first
time it shows. The baseline went down to 1100822.
