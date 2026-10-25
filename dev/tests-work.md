# Tests

The failing tests of the tests job, worked by the tests runner (tmux pr-watch-testfix) beside the Queue's, the Bugs' and
the tools' runners. The tests job adds an item for each test that fails in a release and again in its rerun, and for
each flaky one; this runner fixes one at a time, running that test's file and nothing more. The items are like WORK.md's
(a bold title, *(size · kind)*, the words), and the order is the queue rule's. This file goes when "The queue is a folder
of item files" ships: the items are files in dev/queue/tests/ then.

## Queue (in order)



1. **test_decisions.FailureLog.test_a_host_is_reached_only_when_no_step_failed_to_reach_it fails on v1.259.9.** *(S · bug)* Found by the tests job on release v1.259.9 (2026-10-25 18:05), and it fails in the rerun too. First error: AttributeError: module 'pr_watchd' has no attribute 'reached_hosts'. Alone: `tests/run.sh test_decisions.FailureLog.test_a_host_is_reached_only_when_no_step_failed_to_reach_it`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.
   Queued: 2026-10-25 20:55

2. **test_harness.Cleanup.test_the_unit_tests_leave_nothing_in_the_temp_folder fails on v1.259.9.** *(S · bug)* Found by the tests job on release v1.259.9 (2026-10-25 18:05), and it fails in the rerun too. First error: AssertionError: 1 != 0 : failed: FailureLog.test_a_host_is_reached_only_when_no…. Alone: `tests/run.sh test_harness.Cleanup.test_the_unit_tests_leave_nothing_in_the_temp_folder`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.
   Queued: 2026-10-25 20:55
