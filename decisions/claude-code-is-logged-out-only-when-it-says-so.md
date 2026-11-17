---
name: claude-code-is-logged-out-only-when-it-says-so
date: 2026-10-06
section: how-we-build
state: in force
---

# Claude Code is logged out only when it says so.

`claude auth status` with `"loggedIn": false`, or a failed check
with no answer in it, is "not logged in" and its fix. A check that does not answer in 30 s is "did not answer its
login check". There is no login fix, and the PRs wait for the next check. A good answer is kept 10 min
(bin/health/login.py).
Why: on the maintainer's Mac the check takes about 24 s even when logged in, more while builds run. Reviews said "not
logged in" twice in a day (2026-10-06) while Claude Code was logged in all day.
Then (2026-11-07, 22:40). The login fix shows only when Claude says it is logged out. A failed check with no answer in
it shows its own words and Open Logs. Was: such a check was "not logged in", with the login fix. On 2026-11-07 a
server left in a deleted app folder failed the check. The row said to log in, though Claude Code was logged in. The
maintainer picked C (topic health-red-rows).
