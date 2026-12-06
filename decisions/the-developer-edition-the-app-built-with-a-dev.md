---
name: the-developer-edition-the-app-built-with-a-dev
date: 2026-11-21
section: how-we-build
state: in force
---

# The developer edition: the app built with a `dev` feature docks the devboard's cards as panes, and runs from the last good release (2026-11-21).

The app built with the cargo feature `dev` docks the devboard's cards as panes beside PR Watch's own. A release build
leaves the feature out, so the dev tools still never ship. The developer edition is built on the developer's Mac from the
last good release, never from main. The devboard watches and fixes the app's builds, and a red main must not take it
down. It is installed by choice, as the devboard's app is (DECISIONS "The devboard is an app a developer installs by
choice").
Two Usage panes exist. The app's own Usage pane shows the app's usage and its controls, in both editions. The developer
edition adds a second one for the builds. It is the devboard's Usage card, with the gate modes in `state/gate.json`, the
week chart and each runner's share. Both draw with the toolkit's Usage parts (DECISIONS "The window and the devboard share
one egui toolkit").
The `dev` feature is the one place PR Watch's code reaches the devboard's, and only in this build. A release never
depends on the devboard (DECISIONS "PR Watch never depends on the dev board").
Why: the maintainer, 2026-11-21: "a usage view/tab, same usage we have now, or at least similar, but with the new
style, one for the app itself, usage control, another appears when running the dev edition". It waits for the egui window
item, in the later lane.

Then (2026-12-05, 03:12): the developer edition takes every devboard function, not only its cards. The runners, the chat dock, the menu bar icon and the auto-update move in. Then the devboard's own app goes, so one app is left. It comes right after the provider layer, and the UX sweep no longer holds it. Why: at 03:11 the maintainer asked for the whole devboard in one place, with fewer apps to keep up. At 03:12 they set the order. Work that never stops comes first, then the provider layer, then this.

Then (2026-12-05, 09:44): the dev chat runs in the developer edition's chat, the app's own chat feature, on the provider its rule picks. So it goes on after the Claude plan ends on 2026-12-22, and the terminal session goes once the chat does all of its work. Why: the maintainer, 2026-12-05, "dev chat should be in dev edition pr watch app, it already has chat feature".

Then (2026-12-06): the developer edition is a build of its own. Each release builds a second DMG, `PR Watch (Dev)`,
with the `dev` feature and from the same tag. It goes next to the app's DMG on the release. The developer edition
installs and updates from that DMG, so nobody builds it by hand on the Mac. Why: the maintainer, 2026-12-06,
"developer edition should be a separate build / dmg / exe whatever". That evening the standalone devboard went
(b618dfee4) before a developer edition could be built. `prw-dev run dev-edition` builds only from a release, and
v1.405.0 is older than the dev panes.
