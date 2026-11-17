---
name: page-tests-are-parked-until-the-app-is-in
date: 2026-10-23
section: how-we-build
state: in force
---

# Page tests are parked until the app is in maintenance, but a feature's own tests and the tests queue's fixes of old ones go on (see Tests).

They come back when the maintainer is mostly satisfied with the app, the queues are small
and the changes small. Tests never draw the dashboard or the panel in a browser to check its elements, words or looks.
This covers test_pages, test_components, test_carets and their kind. The maintainer looks at the running app and sends
screenshots, and that is the page's test. The existing page tests stay where they are, untouched. Their queued test
bugs are parked (out of the tests queue, kept for later). The tests job queues no new bug for a page test's failure.
No build, test fix or prompt writes a new page test. Tests stay for what a break would hurt (pushes, merges, replies,
state) and the size limits ("The architecture check is never raised"). The README pictures stay as docs, not tests.
Why: the maintainer, 2026-10-23: "I don't want page tests, I am looking at the app and giving you feedback no?
screenshots and stuff", then "park page tests", "leave those that exists", "park page tests as a hole, only after i'm
satisfied mostly with the app, and queues are small, changes are small, development becomes maintenance, then we can
add them"; 30+ of the 53 queued test bugs were page tests broken by planned layout changes.
Was: Page tests are parked as a whole until the app is in maintenance; until then the maintainer checks the page by
looking at it.
Then (2026-10-26): the tests queue now fixes the old parked page tests like any failing test (the maintainer: "Yes,
the tests queue fixes them"). It follows his words of 2026-10-26, "old failing tests should be cleaned up by the test
queue, but my hope is that it will empty with time and all features will be green tested and well covered", and the
rule "a feature ships fully covered by its own tests". The tests job still queues no new bug for a page test's
failure. A batch item with no commit, or whose fix cannot leave the batch, is built again alone first ("Retry alone"); a
second miss parks it (2026-10-26).
Then (2026-10-27): see Tests.
