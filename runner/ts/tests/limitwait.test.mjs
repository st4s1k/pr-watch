// The wait after the account's usage limit (runner/ts/limitwait.ts): until one minute after the reset its message
// names ("resets" or "will reset at"), in its zone or the Mac's; a reset past midnight, across a change of the clocks,
// or as the older time stamp; 30 min when it names no time, a day only, a zone nobody knows, or a reset more than 5 h
// away. Run by node's own test
// runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { limitWait, NO_RESET, resetOf } from '../limitwait.ts'

const LIMIT = "You've hit your session limit · resets 8:50pm (Europe/Chisinau)"
const AT_2026 = new Date('2026-10-08T17:26:00Z')   // 20:26 in Chisinau (EEST, +3)
const hm = (at) => at.toTimeString().slice(0, 5)   // the Mac's clock

test('"resets 8:50pm (Europe/Chisinau)" at 20:26 waits until 20:51', () => {
  assert.deepEqual(limitWait(LIMIT, AT_2026), { seconds: 25 * 60, again: 'again at 20:51 (the limit resets 20:50)' })
  assert.equal(limitWait(LIMIT, new Date('2026-10-08T17:26:40Z')).seconds, 24 * 60 + 20)   // whole seconds
})

test('a reset past midnight is the next day', () => {
  const late = new Date('2026-10-08T20:40:00Z')    // 23:40 in Chisinau
  assert.deepEqual(limitWait("You've hit your limit · resets 12:30am (Europe/Chisinau)", late),
    { seconds: 51 * 60, again: 'again at 00:31 (the limit resets 00:30)' })
})

test('a reset after the clocks went back or forward counts the hour', () => {
  const before = new Date('2026-10-24T23:00:00Z')  // 02:00 in Chisinau, before its clocks go back on 25 October
  assert.deepEqual(limitWait("You've hit your limit · resets 4:30am (Europe/Chisinau)", before),
    { seconds: 3 * 3600 + 31 * 60, again: 'again at 04:31 (the limit resets 04:30)' })
  const spring = new Date('2027-03-27T23:30:00Z')  // 01:30 in Chisinau, before its clocks go forward on 28 March
  assert.deepEqual(limitWait("You've hit your limit · resets 4:30am (Europe/Chisinau)", spring),
    { seconds: 2 * 3600 + 60, again: 'again at 04:31 (the limit resets 04:30)' })
})

test('no time in the message waits 30 min', () => {
  for (const line of ['', 'API Error: Rate limit', "You've hit your weekly limit · resets Oct 9", 'Claude usage limit reached']) {
    assert.deepEqual(limitWait(line, AT_2026), NO_RESET, line)
  }
  assert.equal(NO_RESET.seconds, 1800)
  assert.equal(NO_RESET.again, 'again in 30 min')
})

test('a reset more than 5 h away, a zone nobody knows or a time that is no time: 30 min', () => {
  assert.deepEqual(limitWait("You've hit your limit · resets 8:20pm (Europe/Chisinau)", AT_2026), NO_RESET)   // tomorrow
  assert.deepEqual(limitWait("You've hit your limit · resets 2am (Europe/Chisinau)", AT_2026), NO_RESET)   // 5 h 34 min
  assert.equal(limitWait("You've hit your limit · resets 1:26am (Europe/Chisinau)", AT_2026).seconds, 5 * 3600 + 60)   // 5 h
  assert.deepEqual(limitWait("You've hit your limit · resets 8:50pm (Mars/Olympus)", AT_2026), NO_RESET)
  assert.deepEqual(limitWait("You've hit your limit · resets 13pm", AT_2026), NO_RESET)
  assert.deepEqual(limitWait("You've hit your limit · resets 8:75pm", AT_2026), NO_RESET)
})

test('"will reset at 3pm" reads the same', () => {
  assert.deepEqual(limitWait('Claude usage limit reached. Your limit will reset at 9pm (Europe/Chisinau).', AT_2026),
    { seconds: 35 * 60, again: 'again at 21:01 (the limit resets 21:00)' })
})

test("no zone: the Mac's clock; a 24 h time; an hour alone", () => {
  const now = new Date(2026, 9, 8, 20, 26)
  assert.deepEqual(limitWait("You've hit your limit · resets 8:50pm", now),
    { seconds: 25 * 60, again: 'again at 20:51 (the limit resets 20:50)' })
  assert.equal(limitWait("You've hit your limit · resets 20:50", now).seconds, 25 * 60)
  assert.deepEqual(limitWait("You've hit your limit · resets 10pm", now),
    { seconds: 95 * 60, again: 'again at 22:01 (the limit resets 22:00)' })
})

test('the older "usage limit reached|<time stamp>" waits until a minute after that time', () => {
  const now = new Date(1759845600 * 1000 - 3600 * 1000)
  assert.deepEqual(limitWait('Claude AI usage limit reached|1759845600', now),
    { seconds: 3660, again: `again at ${hm(new Date(1759845660 * 1000))} (the limit resets ${hm(new Date(1759845600 * 1000))})` })
  assert.deepEqual(limitWait('Claude AI usage limit reached|1759845600', new Date(1759845600 * 1000 + 1000)), NO_RESET)   // past
})

test('the reset and its zone, as read from the line', () => {
  assert.deepEqual(resetOf(LIMIT, AT_2026), { at: new Date('2026-10-08T17:50:00Z'), zone: 'Europe/Chisinau' })
  assert.deepEqual(resetOf("You've hit your limit · RESETS 12PM (Europe/Chisinau)", AT_2026),
    { at: new Date('2026-10-09T09:00:00Z'), zone: 'Europe/Chisinau' })
  assert.equal(resetOf('no reset here', AT_2026), null)
})
