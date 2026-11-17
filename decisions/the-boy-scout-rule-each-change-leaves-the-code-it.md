---
name: the-boy-scout-rule-each-change-leaves-the-code-it
date: 2026-10-19
section: how-we-build
state: in force
---

# The boy-scout rule: each change leaves the code it touches a bit cleaner

(PR Watch, the dev board and the
tools). Near the change, in the files the item touches, a wrong or stale comment is fixed. Dead code is removed, a
name is made clear, a second copy is turned into one shared function, and a long function is split. Behaviour stays
the same, the tests near it stay green, and it goes in the item's own commit. Small only. A cleanup
past about one function becomes its own queue item. So does one that reaches files the item does not
touch (a move-out, a rename across files). The skills that write code in the team's repos follow it
too (ticket-workflow, code-style-rules, pr-implement, pr-fix), the cleanup named in the PR's description.
But pr-review does not raise such a cleanup unless it changes behaviour or reaches far past the change.
Why: the maintainer, 2026-10-19: "let's adopt the boy-scout rule of coding for PR Watch and devboard/tools", then
"update the skills, including ticket workflow, to follow the boy-scout rule".
