// The lock on origin on the board (reader/originlock.ts, components/Header.tsx; the runner's side:
// runner/ts/tests/originlock.test.mjs): state/origin-lock.json read into the top line's words: another Mac's host and
// since when, or the network; none while this Mac holds it or there is no file. The top line says them in amber in
// place of what the board shows, cut to fit from 60 to 140 columns. Made-up files only.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { originLock } from '../hooks/reader/originlock.ts'
import { SHIPPING } from './fixtures.ts'
import { fakeIo, STATE } from './world.ts'

const FILE = STATE + '/origin-lock.json'
const since = new Date(2026, 9, 7, 9, 40).toISOString()   // the fake clock is 2026-10-07 12:00
const wordsOf = (lock?: object | string) =>
  originLock(fakeIo({ files: lock === undefined ? {} : { [FILE]: typeof lock === 'string' ? lock : JSON.stringify(lock) } }), FILE)

test("the reader: another Mac's host and since when, the network, or nothing", async () => {
  expect(await wordsOf({ host: 'mac-b', since, mine: false, renewed: 1 })).toBe('another Mac runs the builds: mac-b since 09:40')
  expect(await wordsOf({ host: 'mac-a', since, mine: true, renewed: 1 })).toBe('')
  expect(await wordsOf({ host: 'mac-a', since, mine: true, renewed: 1, offline: true }))
    .toBe('no network: the lock on origin is not renewed, so no new build starts')
  expect(await wordsOf({ host: '', since: '', mine: false, renewed: 0, offline: true }))
    .toBe('no network: the lock on origin cannot be taken, so no build starts')
  for (const none of [undefined, 'not json', '[]']) expect(await wordsOf(none)).toBe('')
})
