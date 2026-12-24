---
name: the-rust-plans-choices
date: 2026-10-29
section: how-we-build
state: in force
---

# The Rust plan's choices (2026-10-29).

The Rust plan (in git's history until 2026-12-22) holds the order of every piece and its
"Decided" list. Only prw opens pr-watch.db. prw is required. Logs go through tracing (not tracing-appender). The bugs
lane first builds its four items that change the state tables, and session-owner-one-record moves to the Rust lane.
Windows and Linux build and test on the private github.com copy. The maintainer's Windows PC is a self-hosted
runner. Linux runs in Docker on this Mac. The maintainer's ask that "no workflows unless the maintainer asks" needs
this. macOS installers come at every release, Windows and Linux once a day and on the maintainer's word. The dev
tools stay on this Mac. There is an early Windows and Linux preview. The weight budget is raised for htmx. Live
sessions are capped by a setting, 4 by default. The state folder is `%USERPROFILE%\.pr-watch` on Windows.

Why: on 2026-10-29, the maintainer accepted all of our picks for the plan's thirteen questions.
Then (2026-11-03): no limit on live sessions. The workers of each review queue are the only limit, as "Each review
queue has its own number of workers" says. Was: live sessions capped by a setting, 4 by default.

Then (2026-11-17): the rust workflow on the github.com copy is disabled, and its file stays. Windows and Linux give no
verdict until it is turned on again. Its last 19 runs were all cancelled.

Then (2026-12-17, topic security-tokens-updates-network): no self-hosted runner is set up any more; Windows, Linux and
macOS jobs run on GitHub's own machines. Why: the repo is public and a fork PR can run a job on a self-hosted runner.

Then (2026-12-17 13:36): the two old self-hosted runners are gone from the maintainer's Mac. The macOS one went with its
launch agent and its folder, the Linux one with its container, volume and image. They served the old private repo and had run no
job since 2026-11-17.
