// The lock on origin in words (reader/originlock.ts; the lock's own side is Rust's: board-window/src/control/originlock.rs, tests/lockorigin.rs):
// state/origin-lock.json's text read into words: another Mac's host and since when, or the network; none while this Mac holds
// it or there is no file. The window reads the file itself (board-window/src/reader/originlock.rs). Made-up text only.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { lockOf, lockWords } from '../hooks/reader/originlock.ts'

const NOW = new Date(2026, 9, 7, 12, 0)
const since = new Date(2026, 9, 7, 9, 40).toISOString()   // the fake clock is 2026-10-07 12:00
const wordsOf = (lock?: object | string) => lockWords(lockOf(lock === undefined ? '' : typeof lock === 'string' ? lock : JSON.stringify(lock)), NOW)

test("the words: another Mac's host and since when, the network, or nothing", () => {
  expect(wordsOf({ host: 'mac-b', since, mine: false, renewed: 1 })).toBe('another Mac runs the builds: mac-b since 09:40')
  expect(wordsOf({ host: 'mac-a', since, mine: true, renewed: 1 })).toBe('')
  expect(wordsOf({ host: 'mac-a', since, mine: true, renewed: 1, offline: true }))
    .toBe('no network: the lock on origin is not renewed, so no new build starts')
  expect(wordsOf({ host: '', since: '', mine: false, renewed: 0, offline: true }))
    .toBe('no network: the lock on origin cannot be taken, so no build starts')
  for (const none of [undefined, 'not json', '[]']) expect(wordsOf(none)).toBe('')
})
