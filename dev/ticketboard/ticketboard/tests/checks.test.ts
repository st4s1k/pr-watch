// The checks WORK.md declares (reader/checks.ts, checks.ts): how a check is written, what the acceptance card shows,
// and the code that changed told to the session
import { expect, test } from 'claude-code/testing'
import { checkNews, codesChanged } from '../hooks/checks.ts'
import { allRows, board } from '../hooks/lines.ts'
import { checksOf } from '../hooks/reader/checks.ts'
import { BOARD, FIXTURE, fits, said, picked, settle, start, stubs, told } from './kit.ts'

const A = 'https://registry.example/schemas/invoice/issued/0.1.60'
const B = 'https://registry.example/schemas/invoice/issued/0.1.60/revision'
const CHECK = { what: 'AC 1', want: '200', urls: [A, B] }

test('a check is a line "Check: <what> waits on <code> from <urls>", the URLs on it or on the lines right under it', () => {
  expect(checksOf(`Check: AC 5 waits on 404 from ${A}, ${B}`)).toEqual([{ what: 'AC 5', want: '404', urls: [A, B] }])
  expect(checksOf(`- [ ] Check: **AC 5** waits on 404 from \`${A}\`\n  \`${B}\`,\n- [ ] then update the status comment`))
    .toEqual([{ what: 'AC 5', want: '404', urls: [A, B] }])
  expect(checksOf(`Check: AC 2–3 waits on 200 from\n  - ${A}\n  - ${B}\n- [ ] see ${A} for why`))      // a line with words ends it
    .toEqual([{ what: 'AC 2–3', want: '200', urls: [A, B] }])
  expect(checksOf('Check: AC 5 waits on 404 from nothing yet\nCheck AC 5 waits for 404 from ' + A)).toEqual([])
  expect(checksOf(null)).toEqual([])
})

test('the acceptance card shows each check: what it gates, the code it waits on, how many URLs answer it', () => {
  const line = (codes: Record<string, string>) => said(allRows(board(BOARD, 95, [], '', { checks: codes })).find((r) => r.key === 'acc-check-0'))
  expect(BOARD.checks).toEqual([CHECK])
  expect(line({})).toMatch(/^○ AC 1 +check: waits on 200 · not read yet$/)
  expect(line({ [A]: '404', [B]: '200' })).toMatch(/^○ AC 1 +check: waits on 200 · 1 of 2 answer 200$/)
  expect(line({ [A]: '200', [B]: '200' })).toMatch(/^✓ AC 1 +check: waits on 200 · 2 of 2 answer 200$/)
  fits(BOARD, [], { checks: { [A]: '404' } })
  const only = { ...BOARD, acceptance: { total: 0, met: 0, groups: [] } }                  // no ACs, a check: the card shows
  expect(allRows(board(only, 95, [])).some((r) => r.key === 'acc-check-0')).toBe(true)
})

test('a code that changed is told with what the check gates; no answer is no change; all there: met', () => {
  expect(checkNews([CHECK], {}, { [A]: '404', [B]: '200' })).toEqual([])                             // the first read learns
  expect(checkNews([CHECK], { [A]: '404', [B]: '200' }, { [A]: '404', [B]: '200' })).toEqual([])
  expect(checkNews([CHECK], { [A]: '404', [B]: '200' }, { [A]: '200', [B]: '200' }))
    .toEqual([`WORK.md's check for AC 1: ${A} answered 404, now 200. 2 of 2 answer 200: the check is met.`])
  expect(checkNews([CHECK], { [A]: '404', [B]: '404' }, { [A]: '200', [B]: '200' }))
    .toEqual([`WORK.md's check for AC 1: ${A} answered 404, now 200; ${B} answered 404, now 200. 2 of 2 answer 200: the check is met.`])
  expect(checkNews([CHECK], { [A]: '404', [B]: '200' }, { [A]: '500', [B]: '200' }))
    .toEqual([`WORK.md's check for AC 1: ${A} answered 404, now 500. 1 of 2 answer 200.`])
})

test('the URLs are read every 2 minutes, kept for the session; a change goes to Claude; no answer tells nothing', { timeoutMs: 20000 }, async ($, on) => {
  const saved = picked()
  const { calls, clock, world } = stubs(on, { store: saved })
  const minutes = async (n: number) => { for (let i = 0; i < n; i++) await clock.advance(60000) }   // the clock's limit
  await start($)
  await settle(clock, () => [...saved.keys()].some((k) => k.startsWith('checks:')), 5000)
  const key = [...saved.keys()].find((k) => k.startsWith('checks:'))!
  expect(saved.get(key)).toEqual({ [A]: '404', [B]: '200' })
  const curls = () => calls.runs.filter((r) => r[0] === 'curl').length
  const asked = curls()
  await minutes(1)
  expect(curls()).toBe(asked)                                                    // not again within 2 minutes
  world.fake = FIXTURE.with({ http_codes: { [B]: '200' } })                      // A does not answer: no change
  await minutes(2)
  await settle(clock, () => curls() > asked)
  expect([calls.prompts, saved.get(key)]).toEqual([[], { [A]: '404', [B]: '200' }])
  world.fake = FIXTURE.with({ http_codes: { [A]: '200', [B]: '200' } })
  await minutes(4)                                                               // the wait is 4 minutes by now
  await settle(clock, () => calls.prompts.length > 0)
  expect(calls.prompts).toEqual([`WORK.md's check for AC 1: ${A} answered 404, now 200. 2 of 2 answer 200: the check is met.`])
  expect(saved.get(key)).toEqual({ [A]: '200', [B]: '200' })                    // the next read compares with these: told once
})

test('a changed code counts as a change, an unanswered or first one does not', () => {
  expect(codesChanged({ [A]: '404' }, { [A]: '200' })).toBe(true)
  expect(codesChanged({ [A]: '404' }, { [A]: '404', [B]: '200' })).toBe(false)   // a first code only learns
  expect(codesChanged({ [A]: '404' }, { [A]: '' })).toBe(false)                  // no answer
  expect(codesChanged({}, {})).toBe(false)
})

test('the URL checks wait 2, 4, 8 minutes while the codes stay, and a changed code sets them back to 2', { timeoutMs: 60000 }, async ($, on) => {
  const saved = picked()
  const { calls, clock, world } = stubs(on, { store: saved })
  const minutes = async (n: number) => { for (let i = 0; i < n; i++) await clock.advance(60000) }
  const curls = () => calls.runs.filter((r) => r[0] === 'curl').length
  await start($)
  await settle(clock, () => curls() > 0, 5000)
  await settle(clock, () => false, 500)
  const reads: number[] = [curls()]
  for (const wait of [2, 4, 8]) {                                                // one minute short: no read; then it comes
    await minutes(wait - 1)
    expect(curls()).toBe(reads.at(-1))
    await minutes(1)
    await settle(clock, () => curls() > reads.at(-1)!, 3000)
    expect(curls()).toBeGreaterThan(reads.at(-1)!)
    await settle(clock, () => false, 500)
    reads.push(curls())
  }
  world.fake = FIXTURE.with({ http_codes: { [A]: '200', [B]: '200' } })
  await minutes(14)                                                              // the 15 minute wait: it has not come
  expect(curls()).toBe(reads.at(-1))
  await minutes(1)
  await settle(clock, () => calls.prompts.length > 0, 3000)                      // it came, found the change, told it
  await settle(clock, () => false, 500)
  const found = curls()
  await minutes(1)
  expect(curls()).toBe(found)
  await minutes(1)                                                               // 2 minutes after the change
  await settle(clock, () => curls() > found, 3000)
  expect(curls()).toBeGreaterThan(found)
})
