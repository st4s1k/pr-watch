---
name: the-apps-lanes-are-app-features-and-app-bugs
date: 2026-11-28
section: how-we-build
state: in force
---

# The app's lanes are App features and App bugs; a dev tools bug goes to the tools lane (2026-11-28).

The Features lane is named App features and the Bugs lane App bugs. Each holds items for PR Watch, the app, only. A bug
in the dev tools (the devboard, the runners, the watches, `prw-dev`) goes to the tools lane, never to App bugs. The
queue folders keep their names (`app`, `bugs`); only the words on screen change.

Why: on 2026-11-28, the maintainer noted that the lanes mix items from two applications, and asked to route dev tools bugs into the tool lane. It matters for releases too. An App bugs item bumps the app's patch number and holds the app's release
(DECISIONS "Releases follow the lanes"). A dev tools bug there holds an app release for nothing.
