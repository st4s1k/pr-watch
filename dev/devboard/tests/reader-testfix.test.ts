// The reader's tests runner (tmux pr-watch-testfix, LANE=testfix; its queue is dev/queue/tests/): its lines ("[testfix] ")
// read apart from the feature runner's and the bug runner's, its state from made-up log lines and process tables (the bug
// runner's code, its own files), its queue read from its own folder, the item's size and kind found there. Nothing real is read.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { lanes, tagged, TESTFIX } from '../hooks/reader/lanes.ts'
import { filesOf } from '../hooks/reader/paths.ts'
import type { Proc } from '../hooks/reader/procs.ts'
import { sizeKind } from '../hooks/reader/shipping.ts'
import { parse } from '../hooks/reader/testsjob.ts'
import { fakeIo, STATE, TOOLS } from './world.ts'

const proc = (pid: string, ppid: string, secs: number, command: string): Proc => ({ pid, ppid, secs, command })
const FEATURE_LOOP = proc('8001', '1', 900, '/bin/bash /x/run-queue.sh loop')
const LOOP = proc('7001', '1', 900, '/bin/bash /x/run-queue.sh loop')
const BUILD = proc('7002', '7001', 120, 'claude -p You are a fresh pr-watch build session')
const TREE = new Set(['7001', '7002'])
const LOG = [
  '2026-10-06 01:00 start: A feature. (while the item before is tested)',
  '2026-10-06 01:00 [testfix] moved 3 test items from Bugs',
  '2026-10-06 01:01 [testfix] start: test_x.A.test_a fails on v1.2.2.',
  '2026-10-06 01:05 [testfix] start: test_x.A.test_b fails on v1.2.3.',
  '2026-10-06 01:06 [bugs] start: A bug.',
  '2026-10-06 01:30   build session: READY fedcba9876 A feature. · 5.00 M units since 2026-10-05T22:00:00Z (200 replies)',
  '2026-10-06 01:36 [testfix] no tests queued: waiting for one',
]
const split = (log: string[]) => ({ ...lanes(log, parse(log).job), tests: tagged(log, TESTFIX) })

const Q = TOOLS + '/queue/tests/'
const TESTS_FILES_ = {                              // its queue folder: two items
  [Q + '01-test_x.item']: '**test_x.A.test_b fails on v1.2.3.** *(M · bug)* Found by the tests job.\n',
  [Q + '03-test_y.item']: '**test_y.B.test_c fails on v1.2.3.** *(S · bug)* Found by the tests job.\n',
}

test("the tests runner's lines are its own, the tag taken off; the other runners' lines do not hold them", () => {
  const { items, bugs, tests } = split(LOG)
  expect(items.filter((l) => l.includes('[testfix]'))).toEqual([])
  expect(bugs).toEqual(['2026-10-06 01:06 start: A bug.'])
  expect(tests[0]).toBe('2026-10-06 01:00 moved 3 test items from Bugs')
  expect(tests.at(-1)).toBe('2026-10-06 01:36 no tests queued: waiting for one')
})

test("an item's size and kind are found in the tests runner's folder", async () => {
  expect(await sizeKind(fakeIo({ files: TESTS_FILES_ }), 'test_x.A.test_b fails on v1.2.3.', 'pr-watch-testfix')).toEqual(['M', 'bug'])
})

