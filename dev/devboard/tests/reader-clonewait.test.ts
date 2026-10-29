// Why the clone cannot take main, on the board's NOW card (reader/clonewait.ts, state/live-wait.json): amber under the
// runners' rows while it waits, nothing once it has main. Nothing real is read: a made-up world (world.ts).
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { cloneWait } from '../hooks/reader/clonewait.ts'
import { SHIPPING } from './fixtures.ts'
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
