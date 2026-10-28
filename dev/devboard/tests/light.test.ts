// The board stays light: loading it again and again (20 starts) leaves one frame timer and one read timer, and a read
// that finds nothing new draws nothing (the maintainer, 2026-10-28: under 5 % CPU when nothing changes).
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { SHIPPING, STOPPED, STOPPED_BY_YOU } from './fixtures.ts'
import { opened, pane, start, stubs } from './kit.tsx'

const STARTS = 20

async function startMany($: Parameters<typeof start>[0]) {
  for (let i = 0; i < STARTS; i += 1) await start($)
}

test('after 20 starts one frame timer', async ($, on) => {
  const { calls, clock } = stubs(on, [SHIPPING])
  await startMany($)
  await $.command.run({ command: 'devboard', args: '' } as never)
  await $.ui.mount({ ...pane(140), surface: 'terminal' } as never)
  await clock.advance(1000)
  expect(calls.blits.filter((k) => k === 'journey').length).toBe(8)
})

test('after 20 starts one read every 5 s', async ($, on) => {
  const { calls, clock } = stubs(on, [SHIPPING])
  await startMany($)
  await $.command.run({ command: 'devboard', args: '' } as never)
  await $.ui.mount({ ...pane(140), surface: 'terminal' } as never)
  await clock.advance(1000)
  const before = calls.reads
  await clock.advance(5000)
  expect(calls.reads - before).toBe(1)
  await clock.advance(30000)
  expect(calls.reads - before).toBe(7)
})

test('a read with no change draws nothing; a changed answer draws once', async ($, on) => {
  let drawn = 0
  on('ui.invalidate', ($, e, next) => {
    drawn += 1
    return next(e)
  })
  const { clock } = stubs(on, [STOPPED, STOPPED, STOPPED, STOPPED, STOPPED_BY_YOU])
  await opened($, 140)
  await clock.advance(1000)
  const first = drawn
  await clock.advance(10000)                    // reads 3 and 4: the same answer
  expect(drawn).toBe(first)
  await clock.advance(5000)                     // the fifth read: a new answer
  expect(drawn).toBe(first + 1)
})

test('a failed read draws, and the good read after it draws again, though it reads the same as before', async ($, on) => {
  let drawn = 0
  on('ui.invalidate', ($, e, next) => {
    drawn += 1
    return next(e)
  })
  const { clock } = stubs(on, (calls) => {
    if (calls.reads === 3) throw new Error('cannot read')
    return STOPPED
  })
  await opened($, 140)
  await clock.advance(1000)
  const first = drawn
  await clock.advance(5000)                     // read 3 fails
  expect(drawn).toBe(first + 1)
  await clock.advance(5000)                     // read 4: the error goes
  expect(drawn).toBe(first + 2)
  await clock.advance(5000)                     // read 5: nothing new
  expect(drawn).toBe(first + 2)
})
