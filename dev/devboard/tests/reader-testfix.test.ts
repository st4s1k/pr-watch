// The reader's tests runner (tmux pr-watch-testfix, LANE=testfix; its queue is dev/tests-work.md): its lines ("[testfix] ")
// read apart from the feature runner's and the bug runner's, its state from made-up log lines and process tables (the bug
// runner's code, its own files), its queue read from its own file, the item's size and kind found there. Nothing real is read.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { laneRunner, releasing, TESTS_FILES } from '../hooks/reader/building.ts'
import { lanes, tagged, TESTFIX } from '../hooks/reader/lanes.ts'
import { filesOf } from '../hooks/reader/paths.ts'
import type { Proc } from '../hooks/reader/procs.ts'
import { queue } from '../hooks/reader/queue.ts'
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

const TESTS_WORK = '# Tests\n\n## Queue (in order)\n\n1. **test_x.A.test_b fails on v1.2.3.** *(M · bug)* Found by the tests job.\n'
  + '2. **test_y.B.test_c fails on v1.2.3.** *(S · bug)* Found by the tests job.\n\n'

test("the tests runner's lines are its own, the tag taken off; the other runners' lines do not hold them", () => {
  const { items, bugs, tests } = split(LOG)
  expect(items.filter((l) => l.includes('[testfix]'))).toEqual([])
  expect(bugs).toEqual(['2026-10-06 01:06 start: A bug.'])
  expect(tests[0]).toBe('2026-10-06 01:00 moved 3 test items from Bugs')
  expect(tests.at(-1)).toBe('2026-10-06 01:36 no tests queued: waiting for one')
})

test('the tests runner waits, builds, stops, or is off: its own STOP file and idle mark', async () => {
  const io = fakeIo()
  const { items, tests } = split(LOG)
  const state = async (lines: string[], table: Proc[], files = io) => (await laneRunner(files, lines, table, TREE, [], items, TESTS_FILES)).runner.state
  expect(await state(tests, [FEATURE_LOOP, LOOP])).toBe('waiting')                          // "no tests queued"
  expect(await state(tests.slice(0, 3), [FEATURE_LOOP, LOOP])).toBe('running')              // between items: its last line is not the idle one
  expect(await state([...tests, '2026-10-06 01:40 start: x.'], [FEATURE_LOOP, LOOP, BUILD])).toBe('building')
  expect(await state([...tests, '2026-10-06 01:50 stopping: the build session did not finish'], [FEATURE_LOOP])).toBe('stopped')   // no loop
  expect(await state([], [FEATURE_LOOP])).toBe('off')
  const stopFile = fakeIo({ files: { [STATE + '/STOP-testfix']: '' } })
  expect(await state(tests, [FEATURE_LOOP, LOOP], stopFile)).toBe('stopping')
  const bugsStop = fakeIo({ files: { [STATE + '/STOP-bugs']: '' } })                        // the bug runner's file is not its
  expect(await state(tests, [FEATURE_LOOP, LOOP], bugsStop)).toBe('waiting')
  const idle = fakeIo({ files: { [STATE + '/.testfix-idle']: '' } })
  expect(await state(tests.slice(0, 3), [FEATURE_LOOP, LOOP], idle)).toBe('waiting')
  const planned = fakeIo({ files: { [STATE + '/.restart-pr-watch-testfix']: '' } })
  expect(await state(tests, [FEATURE_LOOP], planned)).toBe('restarting')
})

test("a release the tests runner cuts is its own; the feature runner's leaves it out", () => {
  const cut = [proc('7010', '7001', 60, '/bin/bash bin/release.sh v1.2.4'), proc('8010', '8001', 30, '/bin/bash bin/release.sh v1.2.5')]
  const mine = new Set([...TREE, '7010'])                                                   // the tests runner's tree
  expect(releasing(cut, mine, true)?.version).toBe('v1.2.4')
  expect(releasing(cut, new Set(['9001']), false, mine)?.version).toBe('v1.2.5')            // not under the bug runner's or the tests runner's
})

test("its queue is dev/tests-work.md's: the item it builds first marked, the inbox's items in place, the Bugs untouched", async () => {
  const files: Record<string, string> = { [TOOLS + '/inbox/tests/02-test_z.item']: '**test_z.C.test_d fails on v1.2.4.** *(S · bug)* New.\n' }
  const runs = (argv: string[]) => (argv.at(-1) === 'origin/main:dev/tests-work.md' || argv.at(-1) === 'HEAD:dev/tests-work.md' ? TESTS_WORK : undefined)
  const io = fakeIo({ files, runs })
  const q = await queue(io, filesOf(io), null, null, 'test_x.A.test_b fails on v1.2.3.')
  expect(q.testfix.map((i) => [i.title, i.building])).toEqual([['test_x.A.test_b fails on v1.2.3', true], ['test_z.C.test_d fails on v1.2.4', false],
    ['test_y.B.test_c fails on v1.2.3', false]].map(([t, b]) => [t, b]))
  expect(q.bugs).toEqual([])
})

test("an item's size and kind are found in the tests runner's file", async () => {
  const runs = (argv: string[]) => (argv.at(-1) === 'origin/main:dev/tests-work.md' ? TESTS_WORK : undefined)
  expect(await sizeKind(fakeIo({ runs }), 'test_x.A.test_b fails on v1.2.3.', '', 'pr-watch-testfix')).toEqual(['M', 'bug'])
})
