# Fixture "default"

What the fake gh answers (see `tests/fake-gh/fakegh.py`). `{{now-5m}}` style placeholders (in `config.template.json` and `state-seed/` too) are filled in when the
sandbox copies the fixtures (`{{now}}`, `{{now-<N>m}}`, `{{now-<N>h}}`, `{{hhmm-<N>m}}` = HH:MM UTC).

| Repo | PR | Meant to show |
|---|---|---|
| acme/api (`api`) | #209 | your turn: james replied after your last pass |
| | #214 | reviewing now: a live "reviewing" lock, step 4 of 6, claimed by session 5e55a0b1 (`state-seed/claims/`) |
| | #203 | quiet: approved by you, nothing new |
| | #212 | quiet: draft |
| | #215 | your turn: new PR, the smallest (the panel lists it first) |
| acme/web (`web`) | #77 | author's turn: nothing new since your last look |
| | #80 | author's turn: a real change request from anna (8001), a hold the old Stale-main guard left (8002), the repo's own "Stale main" status red, its required "test" check red and its "PR Size Labeler" (not required) amber |
| | #81 | author's turn: merge conflicts |

`state-seed/actions.txt` also holds the old guard's holds and releases (web #74, api #205), so Recent has two pages.

Automatic review runs all day (`auto_review.hours` 00:00 to 00:00), so a test's result does not depend on the time
it runs at; the tests of the working hours set their own hours and clock (`PR_WATCH_NOW`, `TZ`). Its background
sessions are off (`auto_review.background` false: a session you open follows the events), although the fake tmux and
claude are on the PATH; the tests of background reviews turn them on.

The reviewer is `octo-reviewer` on github.com. `state-seed/.pr-watchd.tidied` says the sweep after the update ran
already (its round, prwatch.TIDY_ROUND): only the tests of the sweep take it away.

Session 5e55a0b1 is also the watch owner (`state-seed/watch-owner.json`, heartbeat a minute ago). The
one-session tests (`tests/test_sessions.py`) start without the seed and set their own clock (`PR_WATCH_NOW`).
