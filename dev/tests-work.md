# Tests

The failing tests of the tests job, worked by the tests runner (tmux pr-watch-testfix) beside the Queue's, the Bugs' and
the tools' runners. The tests job adds an item for each test that fails in a release and again in its rerun, and for
each flaky one; this runner fixes one at a time, running that test's file and nothing more. The items are like WORK.md's
(a bold title, *(size · kind)*, the words), and the order is the queue rule's. This file goes when "The queue is a folder
of item files" ships: the items are files in dev/queue/tests/ then.

## Queue (in order)


