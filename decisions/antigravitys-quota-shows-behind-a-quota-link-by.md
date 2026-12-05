---
name: antigravitys-quota-shows-behind-a-quota-link-by
date: 2026-10-30
section: how-we-build
state: retired
---

# (Retired 2026-11-26) Antigravity's quota shows behind a Quota link by its switch (2026-10-30).

The devboard reads `agy -p "/usage"`
every 5 minutes (it uses no model): the 5-hour and week % left of each family and when each refills. Settings' foot
shows only a "Quota" link after the Antigravity switch, amber under 25 % left for the Claude models, red at 0 %. A
click opens a popup with the rows and local refill times. Google has no web page to link to. Why: the maintainer,
"there's no usage info on antigravity? or link", "kinda verbose, maybe a button to show in a popup?", quiz "A Quota
link" (tools item antigravity-quota-popup). That night `/usage` said 23 % of the Claude week left, refilling Fri 6
Nov.
Then (2026-11-12, the dev chat, the maintainer remote): the quota is read on need. That is when the popup opens,
before a session picks Antigravity, and after a refusal. Was: every 5 minutes. Why: up to 288 runs a day with nobody
there is the one use of ours that fits the words "unattended polling loop". Replies on Google's forum name that as not
allowed on a personal plan. They are not confirmed as staff, and Google's own pages were not read. The sessions stay
as they are, 50 in 7 days and 2 at once at most. Tools item quota-on-need.
Then (2026-11-24) retired. The Quota link, its popup and the quota read are gone. Nothing runs `agy -p "/usage"`. Why: Antigravity runs on a paid Gemini API key, and a key has no quota to read. The maintainer said "ok" to the key at 21:27 (topic agy-terms). The rule in force is "Each runner picks one source: subscription, API credit, cloud or Antigravity".

Then (2026-12-04). The `agy -p "/usage"` read returns for the two Antigravity sign-in sources on need only. It runs before a session picks a sign-in source and right after a refusal on one, never on a timer and never for API sources. The Usage card shows each family's 5-hour and week `% left` apart from the Claude week. The Sources card keeps no Quota link. The maintainer said "ok" on 2026-12-04 because Antigravity now runs on the Google sign-in.
