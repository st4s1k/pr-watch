---
name: pr-watchs-sessions-settle-by-rule-what-a-rule
date: 2026-10-13
section: product
state: in force
---

# PR Watch's sessions settle by rule what a rule answers, and ask only what blocks.

pr-implement and pr-fix hold one
list of rules, word for word, in "What a rule settles, and the one thing you ask". It covers the repo, the base, an
unclear criterion, a decision record against the ticket and Phase 2 items. It also covers scope, work blocked on
another ticket, comments outside the ticket and style asks. It also covers optional comments on an approved PR,
behaviour disputes and a third round with the review. The ticket wins over a decision record or a contract, in
ticket-workflow's words: "The ticket wins when it contradicts an ADR or the OpenAPI — flag the conflict, do not
stall." A question (`ask`, or "your call" in a fix) is only for what blocks and no rule answers. A wrong guess there
would change an API, data or money. The repo is the one exception. Start's pick stands, but a ticket that points
elsewhere, or a pick with no clue, is still asked. A session that moved itself would show "you named <repo>"
(bin/tickets/repomove.py). Each choice goes, with its reason, into plan.md, the reply or the PR's description. The
rules are words in the skills. The 3-round count that makes a finding "your call" (bin/settle/) is unchanged. Before
the third round, the session's answer names the rule; the review weighs it as evidence. `tests/test_settlebyrule.py`
holds both skills to the list and to ticket-workflow's words. An optional comment on an approved PR ("nit",
"optional", "could", "consider"; 2026-10-16) is done when it is small and inside the ticket. It is folded into the one
commit and pushed, so the approval goes, Ask again asks the reviewer again and Merge waits for it. Otherwise the
session answers why not (outside the ticket, or too big, with the follow-up named), and the approval stands. Never
skipped without a reply. An open comment already holds Merge (`tests/test_mergestep.py` Facts). The maintainer,
2026-10-16: "sometimes devs approve and leave comments at the same time, first address the comments then the approve,
some optional fixes might be worth implementing and asking for a re-approve".
Then (2026-11-06) the maintainer said: "I prefer addressing comments, and if even a nit is a valid suggestion, to be
implemented rather than ignored". The rule above already says it. It now sits in the shared rules file
(`skills/pr-implement/references/rules.md`, and `skills-prw/` beside it) that a fix session reads through pr-fix's
"The shared rules" line. The Rust test `the_shared_rules_file_holds_the_optional_comment_rule`
(`crates/prw/tests/testsuite/skills.rs`) holds that file to the rule's words in both trees; the Python test
`tests/test_settlebyrule.py` is not kept up.
Why: the maintainer, 2026-10-13, a thought experiment of a ticket going from assigned to merged with nobody touching
it: "consistency and congruency is key, take from ticket workflow the inspiration and make it automated", then "if
session has to ask me something, it should be rare, because most of the cases it asks can be robust good practice
rules".
