// A session that never opened the board shows no ticketboard status line and makes no scheduled reads (the maintainer,
// 2026-11-08 12:24: "this message should be visible only in the session with a ticketboard open. Its per ticket board
// backoff and pause, yet it shows the same message on every claude session"). Opened: the pane shown (/ticketboard, the
// open tool) or a story picked and kept for the session. The pause belongs to one board: $.store paused:<session id>.
import { expect, test } from 'claude-code/testing'
import { ghAsked, opened, settle, start, stubs, command } from './kit.ts'

const S = 1000
type Clock = Awaited<ReturnType<typeof stubs>>['clock']
async function pass(clock: Clock, ms: number, step = S) {
  for (let t = 0; t < ms; t += step) {
    await clock.advance(step - 10)
    await clock.advance(10)
  }
}
const LONG = { timeoutMs: 120000 }
const shownText = (status: (string | undefined)[]) => status.filter(Boolean)

test('a session where no board was opened shows no status line, not even the pause, and reads nothing on timers', LONG, async ($, on) => {
  const { calls, clock, world } = stubs(on)
  world.fetched = []
  await start($)
  await pass(clock, 10 * S)                                   // the first reads, for the session's name
  const before = ghAsked(calls) + (world.fetched || []).length
  await pass(clock, 2 * 3600 * S + 120 * S, 20 * S)           // two hours on, as the old auto-pause would have waited
  expect(shownText(calls.status)).toEqual([])
  expect(ghAsked(calls) + (world.fetched || []).length).toBe(before)
})

test('opening the board in that session shows the story line and starts the reads', LONG, async ($, on) => {
  const { calls, clock } = stubs(on)
  await start($)
  await pass(clock, 3600 * S, 20 * S)                         // an hour unopened, then opened: no pause at once
  await command($)
  await settle(clock, () => shownText(calls.status).length > 0, 3000)
  expect(shownText(calls.status).at(-1)).toMatch(/^ABC-100/)
  expect(shownText(calls.status).at(-1)).not.toMatch(/^Paused/)
  const asked = ghAsked(calls)
  await pass(clock, 40 * S)
  expect(ghAsked(calls)).toBeGreaterThan(asked)
})

test('a story picked for the session earlier opens the board by itself after a resume', LONG, async ($, on) => {
  const store = new Map<string, unknown>([['comments:s-own', ['jira:ABC-102:0']], ['pick:s-own', 'ABC-100']])
  const { calls, clock } = stubs(on, { store })
  await start($)
  await clock.advance(3000)
  await settle(clock, () => /new on Jira$/.test(shownText(calls.status).at(-1) || ''), 5000)
  expect(shownText(calls.status).at(-1)).toMatch(/^ABC-100/)
})

test('the pause is the board\'s own: kept under paused:<session id>, and another board\'s pause does not pause this one', async ($, on) => {
  const store = new Map<string, unknown>([['comments:s-own', ['jira:ABC-102:0']], ['paused:s-other', { on: true, since: 1000, by: 'hand' }], ['paused', { on: true, since: 1000, by: 'hand' }]])
  const { clock } = stubs(on, { store })
  const ui = await opened($)
  await pass(clock, 12 * S)
  expect((await ui.find({ key: 'pause' }))?.props.label).toBe('Pause')
  await ui.press({ key: 'pause' })
  expect(store.get('paused:s-own')).toMatchObject({ on: true })
  expect(store.get('paused:s-other')).toMatchObject({ on: true, since: 1000, by: 'hand' })
})
