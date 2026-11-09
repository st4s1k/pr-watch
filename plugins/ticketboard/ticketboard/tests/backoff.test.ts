// The board's pace (backoff.ts): Jira and GitHub wait 30 s, 1, 2, 4, 8 min, then 15 min for good; the URL checks 2, 4, 8,
// then 15 min; a change found by any read or a press sets all three back to their lowest; nothing stops by itself.
// Pure, no stubs.
import { expect, test } from 'claude-code/testing'
import { BASE_MS, cacheSeconds, fresh, hhmm, MAX_MS, nextWait, observed, parsePause, pausedLine, signature, sooner, URL_BASE_MS } from '../hooks/backoff.ts'
import BOARD from './fixture/board.js'

test('each read that finds nothing changed doubles the wait: 30 s, 1, 2, 4, 8 min, then 15 min for good', () => {
  const waits = [BASE_MS]
  for (let i = 0; i < 8; i++) waits.push(nextWait(waits.at(-1)!, false))
  expect(waits.map((w) => w / 1000)).toEqual([30, 60, 120, 240, 480, 900, 900, 900, 900])
  expect(MAX_MS).toBe(15 * 60 * 1000)
})

test('the URL checks wait 2, 4, 8, then 15 min for good', () => {
  const waits = [URL_BASE_MS]
  for (let i = 0; i < 5; i++) waits.push(nextWait(waits.at(-1)!, false, URL_BASE_MS))
  expect(waits.map((w) => w / 60000)).toEqual([2, 4, 8, 15, 15, 15])
})

test('a quiet read lengthens only its own reader\'s wait', () => {
  let p = fresh()
  p = observed(p, 'jira', false)
  p = observed(p, 'jira', false)
  p = observed(p, 'github', false)
  p = observed(p, 'urls', false)
  expect(p).toEqual({ github: 60000, jira: 120000, urls: 240000 })
})

test('a change found by any read sets all three back to their lowest', () => {
  const quiet = () => {
    let p = fresh()
    for (let i = 0; i < 7; i++) for (const who of ['github', 'jira', 'urls'] as const) p = observed(p, who, false)
    return p
  }
  expect(quiet()).toEqual({ github: MAX_MS, jira: MAX_MS, urls: MAX_MS })
  for (const who of ['github', 'jira', 'urls'] as const) expect(observed(quiet(), who, true)).toEqual({ github: BASE_MS, jira: BASE_MS, urls: URL_BASE_MS })
})

test('there is no stop: after a day of quiet the wait is still 15 min, and a change after ten hours goes back to the lowest', () => {
  let p = fresh()
  for (let t = 0; t < 24 * 3600 * 1000; ) { p = observed(p, 'jira', false); t += p.jira }
  expect(p.jira).toBe(MAX_MS)
  expect(observed(p, 'jira', true).jira).toBe(BASE_MS)
})

test('gh answers live 30 s, and just under a longer wait, so only the scheduled read asks GitHub', () => {
  expect([BASE_MS, 60000, 120000, MAX_MS].map(cacheSeconds)).toEqual([30, 58, 118, 898])
})

test('a due time is pulled in when the wait got shorter, never pushed out', () => {
  expect(sooner(1_000_000, 0, BASE_MS)).toBe(BASE_MS)
  expect(sooner(10_000, 0, BASE_MS)).toBe(10_000)
})

test('the paused line names the time of the hand pause as HH:MM', () => {
  const at = new Date(2026, 10, 8, 7, 5).getTime()
  expect(hhmm(at)).toBe('07:05')
  expect(pausedLine(at)).toBe('Paused by you at 07:05')
})

test('the stored pause counts only with by: hand; an old auto-pause record without it is dropped', () => {
  expect(parsePause({ on: true, since: 5, by: 'hand' })).toEqual({ on: true, since: 5 })
  expect(parsePause({ on: true, since: 5 }).on).toBe(false)                  // 0.42.0 to 0.44.0's auto-pause
  for (const junk of [undefined, null, 'yes', 7, { on: 'true', by: 'hand' }, {}, { by: 'hand' }]) expect(parsePause(junk).on).toBe(false)
  expect(parsePause({ on: true, by: 'hand' }).since).toBe(0)
})

test('the signature ignores the time of the read and the other sessions, and sees a real change', () => {
  const same = signature({ ...BOARD, now: '23:59', sessions: [] } as never)
  expect(signature(BOARD as never)).toBe(same)
  expect(signature({ ...BOARD, status: 'something else' } as never)).not.toBe(same)
  expect(signature({ ...BOARD, bar: { ...BOARD.bar, now: BOARD.bar.now + 1 } } as never)).not.toBe(same)
  expect(signature(null)).toBe('')
})
