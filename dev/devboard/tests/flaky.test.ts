// The Waiting card's Flaky row counts only the flaky tests of the last 7 days, each test once (the maintainer,
// 2026-10-13: "Flaky 5" of tests that had not failed for a week); with none it is not there. flaky.log is read from
// a made-up world (world.ts), never the real one.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { filesOf } from '../hooks/reader/paths.ts'
import { queue } from '../hooks/reader/queue.ts'
import type { BoardData, Flaky } from '../hooks/model.ts'
import { RUNNING } from './fixtures.ts'
import { fakeIo, STATE } from './world.ts'

// flaky.log as the tests job writes it; the world's now is 2026-10-07 12:00
const flakyOf = async (...lines: string[]) => {
  const io = fakeIo({ files: { [STATE + '/flaky.log']: lines.map((l) => l + '\n').join('') } })
  return (await queue(io, filesOf(io), null, null)).flaky
}
const withFlaky = (flaky: Flaky[]): BoardData => ({ ...RUNNING, queue: { ...RUNNING.queue!, flaky } })
test('exactly 7 days ago still counts; a minute more does not', async () => {
  const flaky = await flakyOf('2026-09-30 11:59 aaaaaaa test_a.A.test_out', '2026-09-30 12:00 bbbbbbb test_b.B.test_in')
  expect(flaky.map((x) => x.test)).toEqual(['test_b.B.test_in'])
})

test('no flaky.log: no flaky tests', async () => {
  const io = fakeIo()
  expect((await queue(io, filesOf(io), null, null)).flaky).toEqual([])
})
