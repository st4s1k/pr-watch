---
name: a-review-approves-only-where-someone-chose-full
date: 2026-10-12
section: product
state: in force
---

# A review approves only where someone chose Full review: the default is Comments only.

A config that never
set `review_level` reviews every PR no rule answers with Comments only (`bin/settings/rules.py` `DEFAULT_LEVEL`). So
the pass never approves there, and a Review now with Automatic review off runs Comments only too. A config that set it
keeps its own, and so does one Settings or setup saved. Both store every default, so most configs from before hold
`full` and keep approving. What's new says so and how to change it. Full review is a choice. The choice is a rule on a
repo or a person, or the Everyone rule set to it, which still offers it. From Not reviewed, Everyone's Only when you
ask sets Comments only. `config.example.json` (the base of a config `bin/setup.py` writes) says `comments`; the tests'
sandbox config says `full`, as the suite was written for it.
Why: the maintainer (2026-10-12), on Effective settings showing "anyone else: Full review" in every repo:
"approves are a privilege, a conscious decision, may be even risky, I want to be able to specify that by default
repos get comments only without approves", then "queue the Comments only default".
