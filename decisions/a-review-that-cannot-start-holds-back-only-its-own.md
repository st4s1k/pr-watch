---
name: a-review-that-cannot-start-holds-back-only-its-own
date: 2026-10-09
section: product
state: in force
---

# A review that cannot start holds back only its own PR; a second PR failing the same way holds back every PR.

A session's start that fails (tmux's "command too long") is held for that PR alone (failing.json `"web#77"`). It is
said once, a warning in the Errors panel, and tried again at each check. The next PR starts in the same round. Only
when a second PR's start fails with the same reason in that round (tmux missing) is it every PR's (`""`, an error).
Then the round ends, as before. A login check that fails (not logged in, no answer in time) is every PR's at once. It
never depends on the PR. The header says *"Review can't start: web #77"*, why in its hover; the PR's card says why;
the Health row names each PR in amber. A PR that leaves the line drops its hold. The page grows by the header's own
module (`ui/bgline/`, about 1.4 KB), and `dashboard_bytes` is raised. While none starts, the header's *"Background
reviews not starting"* opens Setup only when Setup fixes the cause (not logged in, `startfail.setup_fixes()`). Any
other cause opens the Errors panel, whose Health row names it (162 bytes, and `dashboard_bytes` is raised).
Why: on 2026-10-09 from 22:47Z no background review started, because storage #196's start failed at every check and
ended the round. So #195 waited behind it all night. On 2026-10-10 the header sent tmux's "command too long" to Setup,
which has nothing for it. The maintainer pointed out that clicking on background reviews not starting should not send the user to Setup unexpectedly.
