---
name: while-a-sources-master-switch-is-off-a-runners
date: 2026-10-25
section: how-we-build
state: in force
---

# While a source is out or off, an Order runner's dot sits on what runs, and a held runner waits (2026-10-25, updated 2026-12-05).

"● subscription
○ API credit ○ cloud", a line under it "API credit is off for all: back to it when on"; the runner's own pick is kept
and comes back when the master goes on. This replaces "each keeps its pick (shown dim)" of the usage sources
decision. Why: the maintainer, "it looks like we are using API credit and we're not", then "Dot on what runs".
Then (2026-10-31): the line under the row goes, in the wide table and the narrow one. The dropdown still shows what
really runs, and a hover on it says the pick and until when ("Your pick is Antigravity. It is out of quota, so this
runner runs on the subscription until Fri 6 Nov 18:41.", on today's date "until 18:41"; off for all: "Your pick is
Antigravity. It is off for all, so this runner runs on the subscription until you turn it on."). The Settings foot's
Antigravity line says the wait once, "Out of quota, back at 18:41". It adds the day when the time is not today ("back
Fri 6 Nov 18:41"). The runner's log line and its message to the dev chat say the day the same way. Why: the
maintainer, on ~/.pr-watch-dev/mockups/antigravity-note/sheet.png, "looks bad, not neat, out of place, the messages about
antigravity, maybe it should be in the antigravity line? given that it is the same message", "so no need for that
text", "would be nice to know the date as well", quiz "2 with the hover" (tools item settings-flat-dropdowns).

Then (2026-11-26): The Antigravity row of the Sources card says in one dim line why the key does not run. After a refusal it reads "Key refused, billing, back 22:45" or "Key refused, rate limit, back 22:45". With no known reason it reads "Key refused, back 22:45". It adds the day when the time is not today ("back Fri 6 Nov 22:45"). With the switch on and no key in the keychain it reads "No key in the keychain", and the source counts as off. The hover keeps its words. The line was "Out of quota, back at 18:41". Why: Antigravity runs on a paid key, by the maintainer's "ok" of 2026-11-24 21:27 (topic agy-terms).

Then (2026-12-05): a runner held to one source waits while that source is out or off, by the Then of the same day under "Each runner picks one source". Its dot stays on its pick, and the hover says the wait. It reads "Your pick is Antigravity. It is out of quota, so this runner waits until Fri 6 Nov 18:41." With the source off for all, it reads "Your pick is Antigravity. It is off for all, so this runner waits until you turn it on." A runner on "Order" keeps its dot on what really runs. Why: a waiting runner runs nothing, so the dot can only show its pick, by quiz [source-pin-1]. Was: While a source's master switch is off, a runner's source dot sits on what really runs (2026-10-25).
