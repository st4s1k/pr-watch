# Tests

The failing tests of the tests job, worked by the tests runner (tmux pr-watch-testfix) beside the Queue's, the Bugs' and
the tools' runners. The tests job adds an item for each test that fails in a release and again in its rerun, and for
each flaky one; this runner fixes one at a time, running that test's file and nothing more. The items are like WORK.md's
(a bold title, *(size · kind)*, the words), and the order is the queue rule's. This file goes when "The queue is a folder
of item files" ships: the items are files in dev/queue/tests/ then.

## Queue (in order)



1. **updates.tests.test_releasefiles.Groups.test_every_tracked_file_is_in_exactly_one_group fails on v1.259.11.** *(S · bug)* Found by the tests job on release v1.259.11 (2026-10-25 21:40), and it fails in the rerun too. First error: AssertionError: None not found in ('jobs', 'app') : add it to JOB_…. Alone: `tests/run.sh updates.tests.test_releasefiles.Groups.test_every_tracked_file_is_in_exactly_one_group`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.
   Queued: 2026-10-25 21:40
