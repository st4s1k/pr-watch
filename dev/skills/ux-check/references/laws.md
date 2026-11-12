# UX laws and heuristics for PR Watch's screens

Read this at step 6 of the check. Pick the laws that bite on the path you measured; skip the rest.
Each entry: what it says · **Check:** the question to ask of the screen · **PR Watch:** an example · the source.
Quotes are from the source pages, read 2026-10-22; Cognitive bias, Flow and Parkinson's law read 2026-10-24.

## 1. Attention and memory

**Recognition rather than recall** (Nielsen #6). Show the options and the facts; do not make people remember them.
Check: does the user have to carry a word, number or row from one place to another? PR Watch: Chat opened from
the bar starts empty, so the user retypes "AC 9" and its words; Ask › on the row quotes it.
https://www.nngroup.com/articles/ten-usability-heuristics/ · https://www.nngroup.com/articles/recognition-and-recall/

**Working memory.** It holds about 4–7 chunks, each fading in 20–30 s. "Place burden of memory on the system, not the
user." Check: count what must be held across the step; more than one or two items is a fail. PR Watch: a popup
that hides the card while you answer a finding. https://lawsofux.com/working-memory/

**Miller's law.** About 7 ± 2 items, but do not use the number to justify cuts; chunk instead.
Check: is a long list grouped into meaningful parts? PR Watch: ten criteria in the opened Review, split by a
hairline, met ones folded into the count. https://lawsofux.com/millers-law/

**Chunking.** Group pieces into meaningful wholes so people can scan. Check: can the user find their part of the card
by its heading? PR Watch: the opened card's named parts (Open, Session, Checks, Merge, Review).
https://lawsofux.com/chunking/

**Cognitive load.** Intrinsic load is the task itself; extraneous load is what the design adds and what does not help.
Check: which elements on this screen do not help the task at hand? PR Watch: repeated status lines on a card
("Cards are calm": each thing once). https://lawsofux.com/cognitive-load/

**Selective attention.** People filter out what is not tied to their goal; weak cues cause change blindness.
Check: when something changes (a card moves band, a check fails), does the user notice? PR Watch: a card moving
from Author's turn to Your turn after a push. https://lawsofux.com/selective-attention/

**Serial position effect.** First and last items are remembered best. Check: are the key actions at the ends of a row
or list? PR Watch: the bar's first and last links; the state sentence first on the card.
https://lawsofux.com/serial-position-effect/

**Von Restorff effect.** The one that differs is remembered. Use emphasis sparingly, never by colour alone.
Check: is exactly one thing on the card loud, and is it the right one? PR Watch: only state gets colour (look A).
https://lawsofux.com/von-restorff-effect/

**Zeigarnik effect.** Unfinished tasks stay in mind; show progress and signal more content.
Check: does an open item look open, with its owner? PR Watch: "Not ready · 3 left before merge" as a fold.
https://lawsofux.com/zeigarnik-effect/

**Goal-gradient effect.** People speed up near a goal; show how far they are. Check: does the card show steps done
against steps left? PR Watch: the step bar (Built, Fix, Push, Merge). https://lawsofux.com/goal-gradient-effect/

**Peak-end rule.** An experience is judged by its peak and its end. Check: how does the flow end: a clear "done", or
silence? PR Watch: after Approve or Push, the row says "Pushed", the card moves. https://lawsofux.com/peak-end-rule/

## 2. Motor and pointing

**Fitts's law.** "The time to acquire a target is a function of the distance to and size of the target."
ID = log2(D/W + 1) bits. Check: measure D and W; is a frequent control near where the eye and pointer already are?
PR Watch: Chat in the bar 320–820 px below criterion 9 is 4.1–5.4 bits for a 20 px target. The 1.3 bits between
them are small next to a re-find. https://lawsofux.com/fittss-law/ · https://en.wikipedia.org/wiki/Fitts%27s_law

**Fitts in practice** (NN/g). Options should appear near what triggers them; group controls used in sequence; screen
edges are free targets for a mouse, not on touch. Check: does the result open near the click? PR Watch: the map
popup opening on the PR's part; a phone bottom sheet far from the tapped row. https://www.nngroup.com/articles/fitts-law/

## 3. Decision and expectation

**Hick's law.** Decision time grows with the number and complexity of choices; highlight the recommended one.
Check: how many equal-weight choices sit at the trigger? PR Watch: the bar's row of links; the Review dropdown
showing a count, not every verdict. https://lawsofux.com/hicks-law/

**Cognitive bias.** Shortcuts from past experience speed decisions but distort them, and the user does not notice.
Knowing about them helps, but does not remove them. Confirmation bias: people "seek out, interpret, and recall
information in a way that confirms their preconceived notions". Check: does the screen show the fact that could
disprove the user's first guess, as loud as the one that confirms it? PR Watch: a green check on a card that is
still Not ready; the failing item must show first, not hide in a fold. https://lawsofux.com/cognitive-bias/

**Choice overload.** Too many options hurt the decision; prioritise what is seen at each moment.
Check: is there a default, with the rest one click away? PR Watch: the ⋯ menu for rare actions.
https://lawsofux.com/choice-overload/

**Krug's laws.** First: "Don't make me think!" A page should be self-evident. Second: "It doesn't matter how many
times I have to click, as long as each click is a mindless, unambiguous choice." Check: is every click a sure one?
PR Watch: "What it did ›" says where it goes; a bare "Details" does not.
Krug, Don't Make Me Think, Revisited (2014), ch. 1 and 4:
https://www.ciscopress.com/content/images/9780321965516/samplepages/0321965515.pdf

**Jakob's law.** Users spend most of their time on other sites and expect yours to work the same way.
Check: what do GitHub, Jira, Slack and the IDE do for this? PR Watch: a PR link opens GitHub; Esc closes a popup.
https://lawsofux.com/jakobs-law/

**Mental model.** A user's compressed picture of how the system works; match the design to it.
Check: what does the user think happens when they click? PR Watch: a card in Author's turn means "I wait", so
it must not show a control that asks the user to act. https://lawsofux.com/mental-model/

**Gulfs of execution and evaluation** (Norman). Execution: working out how to act. Evaluation: understanding the
system's state. Check: can the user tell what to do and whether it worked? PR Watch: the card's state sentence
("Waits for you") bridges evaluation. https://www.nngroup.com/articles/two-ux-gulfs-evaluation-execution/

**Signifiers** (Norman). "What people need, and what design must provide, are signifiers": a perceivable cue that an
action exists. Check: is every clickable thing visible as clickable at rest? PR Watch: blue › on folds; grey is never
clickable; hover-only Ask › has no signifier at rest. https://jnd.org/signifiers-not-affordances/ ·
https://www.nngroup.com/articles/clickable-elements/

**Natural mapping** (Norman). Controls match the layout of what they act on. Check: does the control sit on, or line up
with, the thing it changes? PR Watch: Ask › on the criterion it asks about; a switch beside the rule it turns off.
https://www.nngroup.com/articles/natural-mappings/

**Match with the real world** (Nielsen #2) and **consistency and standards** (#4). The user's words; one word for one
thing. Check: does every label use the word the user would search for? PR Watch: "finding" never becomes "issue".
https://www.nngroup.com/articles/ten-usability-heuristics/

**Tesler's law.** Some complexity cannot be removed, only moved; the system should take it.
Check: is PR Watch handing the user a puzzle it could solve? PR Watch: Jira status paths ("Cards are calm").
https://lawsofux.com/teslers-law/

**Occam's razor.** Remove elements until nothing more can go without losing function. Check: what can be cut?
PR Watch: no "Open in Jira" when the key link opens Jira. https://lawsofux.com/occams-razor/

**Pareto principle.** About 80 % of effects come from 20 % of causes. Check: are the top tasks the cheapest paths?
PR Watch: answering findings and pushing beat Settings. https://lawsofux.com/pareto-principle/

**Parkinson's law.** "Any task will inflate until all of the available time is spent." Keep a task's time near what
users expect, and use autofill for what you already know. Check: which step takes longer than the user expects, and
what could the system fill in? PR Watch: Ask › quotes the criterion into the chat draft, so the user does not type it.
https://lawsofux.com/parkinsons-law/

**Paradox of the active user.** Users never read manuals; help must sit in the moment of use. Check: does the screen
work with no tour? PR Watch: tour stops as tooltips, not manuals. https://lawsofux.com/paradox-of-the-active-user/

## 4. Perception (Gestalt)

**Proximity.** Near things are seen as related. Check: is each control nearer its own content than its neighbour's?
And the gap between groups ÷ the gap inside a group is 2 or more (`measure.py 'A<>B'`). PR Watch: "What it did ›" on
the Review row, not in the bar; the gap between two bands against the gap between two cards in one band.
https://lawsofux.com/law-of-proximity/ · the 2.0 ratio:
https://github.com/Jacobinwwey/frontend-law-auditor/blob/main/rules/gestalt-proximity.md

**Common region.** Things inside one bounded area are one group. Check: does each surface hold one thing?
PR Watch: the opened card on its own darker flat surface. https://lawsofux.com/law-of-common-region/

**Similarity.** Things that look alike are seen as alike; links must look different from text.
Check: do two things that look the same do the same? PR Watch: blue for every fold and link, grey for none.
https://lawsofux.com/law-of-similarity/

**Uniform connectedness.** Things joined by a line, colour or frame are seen as more related.
Check: does a connector join the right things? PR Watch: the map popup's lines between states.
https://lawsofux.com/law-of-uniform-connectedness/

**Prägnanz.** People read a complex picture as its simplest form. Check: does the layout read as one simple shape?
PR Watch: one column of cards per band, not a mosaic. https://lawsofux.com/law-of-pr%C3%A4gnanz/

**Aesthetic-usability effect.** Attractive designs are judged easier to use, and can hide problems in a test.
Check: did a pretty mockup pass the table, or just the eye? PR Watch: judge look A mockups with the table too.
https://lawsofux.com/aesthetic-usability-effect/

## 5. Feedback and error

**Visibility of system status** (Nielsen #1). Keep users informed with feedback in reasonable time.
Check: after each click, what on screen says it worked or is running? PR Watch: "Reviewing · step 3 of 6", "PR Watch
works", the live count. https://www.nngroup.com/articles/ten-usability-heuristics/

**Response time limits.** 0.1 s feels instant; 1 s keeps the flow of thought; 10 s is the limit of attention, so show
how long. Check: which step takes over 1 s, and what does it show? PR Watch: a recheck that takes minutes shows its
step. https://www.nngroup.com/articles/response-times-3-important-limits/

**Flow.** Deep, absorbed work happens when "there is a balance between the difficulty of a task with the level of
skill at the given task". Too hard frustrates, too easy bores. Design for it with feedback, and remove friction.
Check: what breaks the user's focus on this path (a popup, a re-find, a wait with no sign)? PR Watch: answering
findings one after another in the card and side chat, each with a clear "Pushed" or step line. https://lawsofux.com/flow/

**Doherty threshold.** Productivity rises when system and user respond within about 400 ms; use progress to make waits
easier. Check: does the click show a change within 400 ms? https://lawsofux.com/doherty-threshold/

**User control and freedom** (Nielsen #3). A clear way out of an action taken by mistake. Check: can every popup,
sheet and draft be left with Esc or ×, and is the quote in a draft removable? PR Watch: the quote's × in the chat
draft. https://www.nngroup.com/articles/ten-usability-heuristics/

**Error prevention** (Nielsen #5). Prevent problems first: constraints, previews, undo; confirmations only where they
count, or people click through them. Check: what can go wrong here, and what stops it? PR Watch: Stop asks first;
a push shows what it pushes. https://www.nngroup.com/articles/user-mistakes/

**Recognize, diagnose, recover** (Nielsen #9). Plain words, the exact problem, a way out. Check: does the error say
what to do next? PR Watch: the Errors panel. https://www.nngroup.com/articles/ten-usability-heuristics/

**Modal or not.** A modal blocks the main content; do not use one when the decision needs information it hides.
Check: does the user need what the popup covers? PR Watch: the chat must not cover the criterion it answers.
https://www.nngroup.com/articles/modal-nonmodal-dialog/

**Panes, sheets and side panels** (Apple HIG, Material). A sheet is for a short task before people go back.
For things used while working in the main view, use a nonmodal panel, inspector or split view. A standard side sheet lets people
view and use the main content at the same time; a modal side sheet blocks it. Check: does the task need the main view
live? PR Watch: the side chat in the side column's place, card still usable; on a phone a bottom sheet with AC 9 above
it. https://developer.apple.com/design/human-interface-guidelines/sheets ·
https://developer.apple.com/design/human-interface-guidelines/panels ·
https://developer.apple.com/design/human-interface-guidelines/split-views ·
https://github.com/material-components/material-components-android/blob/master/docs/components/SideSheet.md

**Postel's law.** Accept varied input, send strict output, say what is allowed. Check: does a field accept what the
user pastes (a URL, a key, "#120")? https://lawsofux.com/postels-law/

## 6. Accessibility

**Target size, minimum** (WCAG 2.2, 2.5.8, AA). Pointer targets at least 24 × 24 CSS px, or spaced so a 24 px circle
on each does not touch another target. Check: `measure.py` says "meets 24 px"; if not, is the spacing there?
https://www.w3.org/WAI/WCAG22/Understanding/target-size-minimum.html

**Target size, enhanced** (2.5.5, AAA). 44 × 44 CSS px, with exceptions for inline links and equivalent targets.
Check: do the most frequent controls reach it? https://www.w3.org/WAI/WCAG22/Understanding/target-size-enhanced.html

**Text contrast** (1.4.3, AA). 4.5:1, or 3:1 for large text (18 pt, or 14 pt bold: about 24 px and 18.5 px).
Not rounded: 4.499 fails. Check: `shoot.py --scan` in every theme. PR Watch: muted grey labels that read as disabled.
https://www.w3.org/WAI/WCAG22/Understanding/contrast-minimum.html

**Non-text contrast** (1.4.11, AA). Controls, their states and focus rings 3:1 against what is next to them.
Check: is the switch's off state and the focus ring visible in every theme?
https://www.w3.org/WAI/WCAG22/Understanding/non-text-contrast.html

**Flexibility and efficiency** (Nielsen #7). Shortcuts for experts, hidden from novices. Check: is there a keyboard way
for the top task? https://www.nngroup.com/articles/ten-usability-heuristics/

## Sources

- Jon Yablonski, Laws of UX: https://lawsofux.com/ (each law's page as linked above)
- Nielsen Norman Group articles, each linked above. The cognitive walkthrough is in walkthrough.md.
- Don Norman, The Design of Everyday Things (revised 2013); "Signifiers, not affordances", ACM Interactions 15(6),
  2008, reprinted at https://jnd.org/signifiers-not-affordances/
- Steve Krug, Don't Make Me Think, Revisited (2014), publisher's sample pages (above)
- Jacobinwwey, frontend-law-auditor: the group spacing ratio of 2.0 (link in the Proximity entry)
- W3C, WCAG 2.2 Understanding pages for 2.5.8, 2.5.5, 1.4.3, 1.4.11 (above)
- Apple Human Interface Guidelines: sheets, panels, split views (above)
- Material Design side sheets, Android component docs (above)
- Card, Moran, Newell, "The keystroke-level model for user performance time with interactive systems",
  CACM 23(7), 1980, https://doi.org/10.1145/358886.358895 (values via https://en.wikipedia.org/wiki/Keystroke-level_model)
