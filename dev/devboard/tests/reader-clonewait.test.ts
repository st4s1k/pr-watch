// Why the clone cannot take main, on the board's NOW card (reader/clonewait.ts, state/live-wait.json): amber under the
// runners' rows while it waits, nothing once it has main. Nothing real is read: a made-up world (world.ts).
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { cloneWait } from '../hooks/reader/clonewait.ts'
import { cloneWaitLine } from '../hooks/runnerrows.ts'
import { SHIPPING } from './fixtures.ts'
import { board, fits, must, runs, said } from './kit.tsx'
import { inFlow } from '../hooks/layout.ts'
import { fakeIo, STATE } from './world.ts'

const read = (record: string | undefined) =>
  cloneWait(fakeIo({ files: record === undefined ? {} : { [STATE + '/live-wait.json']: record } }), STATE + '/live-wait.json')

test('the wait file: why, how far behind, since when (HH:MM); no file or no reason: nothing', async () => {
  const at = new Date(2026, 9, 21, 14, 23).toISOString()
  expect(await read(JSON.stringify({ why: 'your edits to dev/README.md in the clone', behind: 111, since: at }))).toEqual(
    { why: 'your edits to dev/README.md in the clone', behind: 111, since: '14:23' })
  expect(await read(undefined)).toBeNull()
  expect(await read('{not json')).toBeNull()
  expect(await read(JSON.stringify({ behind: 3 }))).toBeNull()
})

test('NOW: "Clone waits: <why> · N behind · since <HH:MM>" in amber while the clone waits; no line without', () => {
  const wait = { why: 'the clone is not on main', behind: 4, since: '14:23' }
  const lines = (d: typeof SHIPPING) => inFlow(must(board(d, 140), 'now')).map((l) => said(l).trimEnd())
  expect(lines({ ...SHIPPING, clone_wait: wait }).some((l) => l === cloneWaitLine(wait))).toBe(true)
  expect(cloneWaitLine(wait)).toBe('Clone waits: the clone is not on main · 4 behind · since 14:23')
  expect(runs(must(board({ ...SHIPPING, clone_wait: wait }, 140), 'now-clone'))[0]?.[1]).toBe('warning')
  expect(lines({ ...SHIPPING, clone_wait: null }).some((l) => l.startsWith('Clone waits'))).toBe(false)
  for (const cols of [60, 80, 140]) fits(board({ ...SHIPPING, clone_wait: { ...wait, why: 'your edits to ' + 'x'.repeat(200) } }, cols), cols)
})
