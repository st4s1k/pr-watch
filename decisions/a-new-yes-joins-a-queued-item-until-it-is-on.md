---
name: a-new-yes-joins-a-queued-item-until-it-is-on
date: 2026-11-18
section: how-we-build
state: in force
---

# A new yes joins a queued item until it is on main; only then is it a follow-up item.

A yes that changes an item still building goes to its build session as an extra part. A yes on an item in its check
or ready to merge goes onto the same branch, and the check runs again. A follow-up item is written only once the item
is on main.

Why: on 2026-11-18 the maintainer's pass rule for orders#208 could not join "A review pass is told what is new". That
item was built at 17:02 and in its check, so the rule became a second item that waits for the first. The maintainer
asked at 17:07 to make the rule more flexible and said yes at 17:49.
