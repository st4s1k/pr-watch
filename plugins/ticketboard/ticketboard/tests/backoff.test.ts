// The board's pace (backoff.ts): the wait doubles for each read that finds nothing changed, 30 s up to 15 min; a change or
// a press goes back to 30 s; two quiet hours pause. Pure, no stubs.
import { expect, test } from 'claude-code/testing'
import { BASE_MS, cacheSeconds, fresh, hhmm, MAX_MS, nextWait, observed, parsePause, pausedLine, pressed, QUIET_MS, quiet, signature, sooner } from '../hooks/backoff.ts'
import BOARD from './fixture/board.js'

test('each read that finds nothing changed doubles the wait: 30 s, 1 min, 2 min, up to 15 min', () => {
  const waits = [BASE_MS]
  for (let i = 0; i < 8; i++) waits.push(nextWait(waits.at(-1)!, false))
  expect(waits.map((w) => w / 1000)).toEqual([30, 60, 120, 240, 480, 900, 900, 900, 900])
  expect(MAX_MS).toBe(15 * 60 * 1000)
})

test('a change goes back to 30 s, for both readers, and is noted', () => {
  let p = fresh(1000)
  p = observed(p, 'jira', false, 2000)
  p = observed(p, 'jira', false, 3000)
  p = observed(p, 'github', false, 3000)
  expect(p).toEqual({ github: 60000, jira: 120000, changedAt: 1000 })
  expect(observed(p, 'github', true, 9000)).toEqual({ github: BASE_MS, jira: BASE_MS, changedAt: 9000 })
})

test('a press goes back to 30 s and is no change: the quiet time goes on', () => {
  const p = observed(observed(fresh(1000), 'github', false, 2000), 'jira', false, 2000)
  expect(pressed(p)).toEqual({ github: BASE_MS, jira: BASE_MS, changedAt: 1000 })
})

test('two hours with no change pause; one second less does not', () => {
  expect(quiet(1000 + QUIET_MS - 1, 1000)).toBe(false)
  expect(quiet(1000 + QUIET_MS, 1000)).toBe(true)
  expect(QUIET_MS).toBe(2 * 60 * 60 * 1000)
})

test('gh answers live 30 s, and just under a longer wait, so only the scheduled read asks GitHub', () => {
  expect([BASE_MS, 60000, 120000, MAX_MS].map(cacheSeconds)).toEqual([30, 58, 118, 898])
})

test('a due time is pulled in when the wait got shorter, never pushed out', () => {
  expect(sooner(1_000_000, 0, BASE_MS)).toBe(BASE_MS)
  expect(sooner(10_000, 0, BASE_MS)).toBe(10_000)
})

test('the paused line names the time of the last change as HH:MM', () => {
  const at = new Date(2026, 10, 8, 7, 5).getTime()
  expect(hhmm(at)).toBe('07:05')
  expect(pausedLine(at)).toBe('Paused: nothing changed since 07:05')
})

test('the stored pause is read whole or as not paused', () => {
  expect(parsePause({ on: true, since: 5 })).toEqual({ on: true, since: 5 })
  for (const junk of [undefined, null, 'yes', 7, { on: 'true' }, {}]) expect(parsePause(junk).on).toBe(false)
  expect(parsePause({ on: true }).since).toBe(0)
})

test('the signature ignores the time of the read and the other sessions, and sees a real change', () => {
  const same = signature({ ...BOARD, now: '23:59', sessions: [] } as never)
  expect(signature(BOARD as never)).toBe(same)
  expect(signature({ ...BOARD, status: 'something else' } as never)).not.toBe(same)
  expect(signature({ ...BOARD, bar: { ...BOARD.bar, now: BOARD.bar.now + 1 } } as never)).not.toBe(same)
  expect(signature(null)).toBe('')
})
