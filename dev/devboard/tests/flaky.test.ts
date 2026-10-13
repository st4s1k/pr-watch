// The Waiting card's Flaky row counts only the flaky tests of the last 7 days, each test once (the maintainer,
// 2026-10-13: "Flaky 5" of tests that had not failed for a week); with none it is not there. flaky.log is read from
// a made-up world (world.ts), never the real one.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { filesOf } from '../hooks/reader/paths.ts'
import { queue } from '../hooks/reader/queue.ts'
import type { BoardData, Flaky } from '../hooks/model.ts'
import { RUNNING } from './fixtures.ts'
import { board, find, must, texts } from './kit.tsx'
import { fakeIo, STATE } from './world.ts'

// flaky.log as the tests job writes it; the world's now is 2026-10-07 12:00
const flakyOf = async (...lines: string[]) => {
  const io = fakeIo({ files: { [STATE + '/flaky.log']: lines.map((l) => l + '\n').join('') } })
  return (await queue(io, filesOf(io), null, null)).flaky
}
const withFlaky = (flaky: Flaky[]): BoardData => ({ ...RUNNING, queue: { ...RUNNING.queue!, flaky } })
const flakyRow = (d: BoardData) => {
  const row = find(must(board(d, 140), 'waiting'), 'flaky')
  return row && texts(row).join('').replace(/ +/g, ' ').trim()
}

test('lines from 8 days ago count for nothing: no Flaky row', async () => {
  const flaky = await flakyOf('2026-09-29 11:54 83201e2 test_sessions.Background.test_one_pass',
    '2026-09-29 21:43 2d234cb test_pages.Pages.test_review_now')
  expect(flaky).toEqual([])
  expect(flakyRow(withFlaky(flaky))).toBeUndefined()
})

test("one from yesterday gives Flaky 1 with its name; an older one before it is not counted", async () => {
  const flaky = await flakyOf('2026-09-28 10:00 1111111 test_old.Old.test_gone', '2026-10-06 21:47 6a23dd5 test_pages.Pages.test_rebase_now')
  expect(flaky).toEqual([{ time: '2026-10-06 21:47', commit: '6a23dd5', test: 'test_pages.Pages.test_rebase_now' }])
  expect(flakyRow(withFlaky(flaky))).toBe('Flaky 1 last 10-06 21:47 · test_rebase_now')
})

test('the count is the distinct tests of those days, each with its last line, the newest last', async () => {
  const flaky = await flakyOf('2026-10-01 09:00 aaaaaaa test_a.A.test_one', '2026-10-02 09:00 bbbbbbb test_b.B.test_two',
    '2026-10-05 09:00 ccccccc test_a.A.test_one', 'not a line of the log', '')
  expect(flaky.map((x) => [x.test, x.commit])).toEqual([['test_b.B.test_two', 'bbbbbbb'], ['test_a.A.test_one', 'ccccccc']])
  expect(flakyRow(withFlaky(flaky))).toBe('Flaky 2 last 10-05 09:00 · test_one')
})

test('exactly 7 days ago still counts; a minute more does not', async () => {
  const flaky = await flakyOf('2026-09-30 11:59 aaaaaaa test_a.A.test_out', '2026-09-30 12:00 bbbbbbb test_b.B.test_in')
  expect(flaky.map((x) => x.test)).toEqual(['test_b.B.test_in'])
})

test('no flaky.log: no flaky tests', async () => {
  const io = fakeIo()
  expect((await queue(io, filesOf(io), null, null)).flaky).toEqual([])
})
