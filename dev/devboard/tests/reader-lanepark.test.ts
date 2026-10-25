// What each lane's Parked part lists (reader/lanepark.ts): the app lanes' entries under WORK.md's Waiting for the
// maintainer, each in the lane its item belongs to; the tools' files in dev/queue/parked/tools/ and its old Waiting
// entries; every other lane's cut items in dev/queue/parked/<lane>/; "parked by you" kept as written; an item already back in a queue left out. Nothing real is read.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { filesOf } from '../hooks/reader/paths.ts'
import { itemsIn } from '../hooks/reader/parked.ts'
import { entryRow, lanePark } from '../hooks/reader/lanepark.ts'
import { fakeIo, TOOLS } from './world.ts'

const ENTRY = '- **test_kit fails on v1.236.1: 2 tests.** Parked by the queue runner on 2026-10-24 23:37: its tests still fail and ' +
  'the commit could not be dropped from the batch; its build is `refs/parked/test-kit-fails` (79783ce). Its text: ' +
  '`dev/parked/test-kit-fails.item` (into `dev/inbox/tests/` with a position puts it back).'
const BUG = '- **A bug item.** Parked by the queue runner on 2026-10-22 16:05: parked by you; nothing was built. Its text: ' +
  '`dev/parked/a-bug-item.item` (into `dev/inbox/` with a position puts it back).'
const HAND = '- Questions for others: a question leaves the list once the session read its answer?'
const OLD_TOOLS = '- **An old tools item.** *(S · bug)* Parked by the tools runner on 2026-10-20 09:12: the check failed twice. ' +
  'Its branch: tools/x (git log -p origin/main..tools/x). Back into the queue once settled.'

const world = (files: Record<string, string> = {}) => {
  const io = fakeIo({ files: { [TOOLS + '/parked/a-bug-item.item']: '**A bug item.** *(S · bug)* Text.\n',
    [TOOLS + '/parked/test-kit-fails.item']: '**test_kit fails on v1.236.1: 2 tests.** *(S · bug)* Found.\n', ...files } })
  return { io, f: filesOf(io) }
}
const app = itemsIn([ENTRY, BUG, '- **Hand written.** A hand-written question?'].join('\n'))

test('an entry by the runner: its day and time, its why up to where the build is told', () => {
  expect(entryRow(app[0]!)).toEqual({ title: 'test_kit fails on v1.236.1: 2 tests', day: '10-24 23:37',
    why: 'its tests still fail and the commit could not be dropped from the batch' })
  expect(entryRow(itemsIn(OLD_TOOLS)[0]!)).toEqual({ title: 'An old tools item', day: '10-20 09:12', why: 'the check failed twice' })
  expect(entryRow(itemsIn(BUG)[0]!)!.why).toBe('parked by you')
  expect(entryRow(itemsIn(HAND + '\n- **Q.** Just asking?')[0]!)).toBeNull()
})

test("each app entry lands in its lane: the tests' by its inbox, a bug by its tag, else Features; a hand-written one is Features, with its question", async () => {
  const { io, f } = world()
  const rows = await lanePark(io, f, app, [], [])
  expect(rows.testfix).toEqual([{ title: 'test_kit fails on v1.236.1: 2 tests', day: '10-24 23:37', file: TOOLS + '/parked/test-kit-fails.item',
    why: 'its tests still fail and the commit could not be dropped from the batch' }])
  expect(rows.bugs).toEqual([{ title: 'A bug item', day: '10-22 16:05', file: TOOLS + '/parked/a-bug-item.item', why: 'parked by you' }])
  expect(rows.queue).toEqual([{ title: 'Hand written', day: '', why: 'A hand-written question?' }])   // no file: no Unpark
})

test("the tools' parked files come first in time order with their why; an old Waiting entry has no file", async () => {
  const files = { [TOOLS + '/queue/parked/tools/one.item']: '**One.** *(S · bug)* Words.\nParked: 2026-10-24 09:12 · check failed twice\n',
    [TOOLS + '/queue/parked/tools/two.item']: '**Two.** *(S · bug)* Words.\nParked: 2026-10-25 08:00 · parked by you\n' }
  const { io, f } = world(files)
  const rows = await lanePark(io, f, [], itemsIn(OLD_TOOLS), [])
  expect(rows.tools).toEqual([
    { title: 'Two', day: '10-25 08:00', why: 'parked by you', file: TOOLS + '/queue/parked/tools/two.item' },
    { title: 'One', day: '10-24 09:12', why: 'check failed twice', file: TOOLS + '/queue/parked/tools/one.item' },
    { title: 'An old tools item', day: '10-20 09:12', why: 'the check failed twice' }])
})

test('an app item whose title is in a queue again (an Unpark half applied) is left out', async () => {
  const { io, f } = world()
  const rows = await lanePark(io, f, app, [], ['A bug item.'])
  expect(rows.bugs).toEqual([])
})

test("a cut item's file in parked/bugs lands in Bugs, one in parked/tests in the tests' lane, one in parked/app in Features, each with its why and file", async () => {
  const cut = (title: string) => `**${title}** *(S · bug)* Words.\nParked: 2026-10-24 09:12 · cut: not now\n`
  const files = { [TOOLS + '/queue/parked/bugs/a.item']: cut('A cut bug.'), [TOOLS + '/queue/parked/tests/b.item']: cut('A cut test.'),
    [TOOLS + '/queue/parked/app/c.item']: cut('A cut feature.') }
  const { io, f } = world(files)
  const rows = await lanePark(io, f, [], [], ['A cut feature.'])
  expect(rows.bugs).toEqual([{ title: 'A cut bug', day: '10-24 09:12', why: 'cut: not now', file: TOOLS + '/queue/parked/bugs/a.item' }])
  expect(rows.testfix).toEqual([{ title: 'A cut test', day: '10-24 09:12', why: 'cut: not now', file: TOOLS + '/queue/parked/tests/b.item' }])
  expect(rows.queue).toEqual([])                    // its title is queued again: a half-done Unpark
  const again = await lanePark(io, f, [], [], [])
  expect(again.queue!.map((r) => r.title)).toEqual(['A cut feature'])
})
