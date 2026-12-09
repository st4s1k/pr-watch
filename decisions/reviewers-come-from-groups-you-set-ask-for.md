---
name: reviewers-come-from-groups-you-set-ask-for
date: 2026-10-29
section: product
state: in force
---

# Reviewers come from groups you set; Ask for reviewers asks the whole group (2026-10-29).

In Settings a group
is a name and its GitHub logins. Each repo may pick a group, and one group is the default for every repo without
its own. When PR Watch first sees your PR, Ask for reviewers asks every member of the repo's group, or of the
default group, once. Those GitHub already asked count as asked. With no group set, it keeps the rule above. That is
one recent reviewer, in turn. Each PR's card has a Reviewers row. It shows who is asked, an × to take one off, and +
to add a person or a whole group. So no GitHub page is needed. Its look is drawn and shown before it is built.
Why. The maintainer, 2026-10-29, after the team's review was asked by hand on three PRs and #170 had waited with
nobody asked. He said "only guys working in java repos", "there should be a configurable list of usernames, maybe
per repo as well, and with ability to create groups of users, and indicate the group instead of a list each time,
some users may have different needs". Then in the quiz, "The whole group", "A default group", "Yes, a Reviewers row".
Then, on the mockup (~/.pr-watch-dev/mockups/reviewer-groups/sheet.png), the groups are the Groups list Settings › Repos &
rules already has for the review rules. It is one list for both. Each group's line says which repos it is asked
for, one marked Default. The Reviewers row is a row of its own under the card's fold, beside Review, always there, an
approval kept in it (Roman `✓`). Only a PR PR Watch sees for the first time asks its group; PRs already open keep
who they have. Ask for reviewers' switch moves from Your tickets to Your PRs in Settings › Automation, with a
Groups › button to the list. In the quiz, "A: its own row", "Same list", "Only new PRs", "Move to Your PRs".
Then (2026-12-09): the Reviewers row puts its title on a line of its own. One login per line follows under it, at the
title's left edge. Each login's × or approval tick stands in one column after the longest login. + Add, a login taken
off with its Undo, and the asked line follow, in that order. Why: with five long logins the row wrapped side by side
under its title (ops #310). On the mockup (~/.pr-watch-dev/mockups/detail-reviewers-fold/sheet.png) the maintainer
chose the column of marks (A2), "but under the Reviewers title".
