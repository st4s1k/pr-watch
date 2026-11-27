---
name: pr-watch-measures-itself-with-tracing-spans-kept-a
date: 2026-11-27
section: how-we-build
state: in force
---

# PR Watch measures itself with tracing spans, kept a week; slow parts become bugs through Errors triage (2026-11-27).

PR Watch measures its GitHub and Jira calls, check rounds, sessions, queue steps and window frames with `tracing`
spans. The spans go to a local file, one a day, and 7 are kept. Nothing leaves the Mac. A span over its budget sends
one error report, and the Errors triage job opens the bug, as draw lag does. The Refactor finder reads the spans
written since its last run, never the archive, and suggests speed items. It opens no bugs. No new job is added.

Why: on 2026-11-27 the maintainer asked for a tested library. They wanted every useful part of the window and the
backend tracked, without a cost to speed. They first asked for OpenTelemetry. `tracing` is already in four
crates and is as well tested, so they said "yes tracing, I forgot about it, great library". OpenTelemetry can be
added later as a layer on the same spans. The finder reads one day because the maintainer did not want it going
through the archive. "Since its last run" keeps a day from being skipped after a pause.

The build starts with a plan session that works out the spans, their budgets and the file format first.
