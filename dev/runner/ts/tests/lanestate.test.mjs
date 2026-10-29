// A lane's marks in one file, state/lane-<lane>.json (runner/ts/lanestate.mjs): the old files moved into it once,
// nothing lost, and two kinds written one after the other both kept. Run:
//   node --test runner/ts/tests/lanestate.test.mjs
import assert from 'node:assert/strict'
import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { test } from 'node:test'
import { LANE_IDS } from '../../../devboard/hooks/reader/lanetable.ts'
import { laneMark, migrateLanes, setLaneMark } from '../lanestate.mjs'
import { tempDir } from './tempdir.mjs'

const marks = (s, lane) => JSON.parse(readFileSync(join(s, `lane-${lane}.json`), 'utf8'))

test('migration moves every mark kind into the lane file, and a second run has nothing to move', (t) => {
  const s = tempDir(t, 'lanestate')
  mkdirSync(s, { recursive: true })
  const old = { '.watchdog-seen-runner': 'a\n', '.watchdog-seen-bugs': 'b\n', '.watchdog-tries': '1\n2\n', '.watchdog-tries-tests': '3\n',
    '.shipped': 'abc\n', '.shipped-bugs': 'def\n', '.shipped-testfix': 'ghi\n', '.done-seen-queue': '2026-10-24T12:30:00 f1\n',
    '.done-seen-testfix': '2026-10-24T09:00:00\n', '.tools-done-seen': '2026-10-25T10:00:00\n' }
  for (const [name, text] of Object.entries(old)) writeFileSync(join(s, name), text)
  writeFileSync(join(s, '.watchdog-seen'), 'x\n')   // dead: unread
  writeFileSync(join(s, '.queue-base-bugs'), 'y\n')   // dead: no writer left
  writeFileSync(join(s, '.mac-dark'), 'z\n')         // not a lane's: stays
  assert.equal(migrateLanes(s), 10)
  assert.deepEqual(marks(s, 'queue'), { seen: 'a\n', tries: '1\n2\n', shipped: 'abc\n', doneSeen: '2026-10-24T12:30:00 f1\n' })
  assert.deepEqual(marks(s, 'bugs'), { seen: 'b\n', shipped: 'def\n' })
  assert.deepEqual(marks(s, 'testfix'), { shipped: 'ghi\n', doneSeen: '2026-10-24T09:00:00\n' })
  assert.deepEqual(marks(s, 'tests'), { tries: '3\n' })
  assert.deepEqual(marks(s, 'tools'), { doneSeen: '2026-10-25T10:00:00\n' })
  assert.deepEqual(readdirSync(s).filter((n) => !n.startsWith('lane-')), ['.mac-dark'])
  assert.equal(migrateLanes(s), 0)
  assert.ok(!existsSync(join(s, '.watchdog-seen')))
})

test('two writers keep both: a seen mark and the tries of one lane', (t) => {
  const s = tempDir(t, 'lanestate')
  setLaneMark(s, 'runner', 'seen', 'line\n')
  setLaneMark(s, '', 'tries', '5\n')               // '' and runner are the same lane: queue
  assert.equal(laneMark(s, 'runner', 'seen'), 'line\n')
  assert.equal(laneMark(s, 'queue', 'tries'), '5\n')
  assert.equal(laneMark(s, 'bugs', 'seen'), '')
})

test('with the mark, marks go to lane-<id>.json', (t) => {
  const s = tempDir(t, 'lanestate')
  writeFileSync(join(s, LANE_IDS), '2026-10-29T10:00:00\n')
  setLaneMark(s, 'runner', 'seen', 'a\n')
  setLaneMark(s, 'tests', 'tries', 'b\n')            // the watchdog's key for the tests job
  setLaneMark(s, 'testfix', 'seen', 'c\n')
  assert.deepEqual([marks(s, 'app').seen, marks(s, 'suite').tries, marks(s, 'tests').seen], ['a\n', 'b\n', 'c\n'])
  assert.equal(laneMark(s, 'testfix', 'seen'), 'c\n')
})
