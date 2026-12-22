---
name: the-apps-look-has-one-page-of-rules-read-before
date: 2026-11-12
section: product
state: in force
---

# The app's look has one page of rules, read before any mockup or build; a button's look follows its weight (2026-11-12).

The page is `dev/specs/design-system.md`. It is an index of the look entries here, one line a rule,
and the mockup agent, ux-check and the runner's prompts read it first. A test holds each rule that code can check. It
adds four rules. One: an action sits at the end of the thing it acts on. For a PR that is the opened card's bar, and a
folded PR row carries none. A press that undoes another takes its slot, so Resume sits where Stop sat. Two: a card
that waits for you opens by itself, and a fold you press stays folded. Three: a button's look follows its weight, on
every screen. A view has one main action as a filled box. The lesser ones are plain blue words, danger is red, and a
dialog's foot uses boxes with the main one at the right. Four: for a case with no rule, GitHub Primer decides for PR
rows and cards. Jira decides for a ticket's status colours. The Mac's guidelines decide for the window, the keys and a
dialog. The page rules the app. The devboard keeps its own sizes and colours and follows only the behaviour rules. A
parts catalogue comes second, on the `/gallery` page, with every part in each of its states.
Why: the place of Resume on a stopped PR was argued three ways in one hour. It happened because about 25 look entries
sat apart and none said where an action goes or when it is a word or a box. On 2026-11-12, the maintainer cited Jakob's law and asked to agree on a design system. One complete system written before any more UI was weighed and dropped for
two steps, which they approved at 14:14. The split by screen (words on PR cards and boxes on My tickets) was dropped for the rule by weight at 14:31. Primer's code was not taken. It needs React and a
build. Built by the items `look-guards-rust`, `design-system-page` and the catalogue's item.
Then (2026-12-06): the earlier rule that the devboard keeps its own sizes and colours no longer holds. The devboard's panes draw with the
app's widgets from prw-ui and with the app's theme. Only the dev logic stays in prw-dev. That evening the maintainer
made the developer edition the highest priority and asked that it work like the standard edition. The maintainer
approved queuing it at about 23:30. The before and after pictures of each pane go to the picture yes. Built by the item
`the-devboard-s-panes-draw-with-the-app-s`.

Then (2026-12-22, kept from the retired rule on the page's fonts): cards and sections are flat, with no lift, no bevel and no top light. Colour is only for state. A mockup of a look also shows other themes. A menu keeps its shadow.
