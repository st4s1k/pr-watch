// /devboard opens the dev board's window and registers nothing else (the item, 2026-10-29, quiz "Only /devboard"): it
// runs `run-queue.sh board-window` (a stand-in records the call; no window opens), names the session first, and says so
// when the window does not open. Elsewhere than a pr-watch clone it does nothing.
import { expect, type Engine } from 'claude-code/testing'
import { test } from './test.ts'
import { CLONE, start, stubs, TOOLS, WS } from './kit.ts'

const devboard = ($: Engine) => $.command.run({ command: 'devboard', args: '' } as never)

test('/devboard runs run-queue.sh board-window and registers only devboard', async ($, on) => {
  const { calls } = stubs(on)
  await start($)
  expect(calls.registered).toEqual(['devboard'])
  await devboard($)
  expect(calls.runs.filter((argv) => argv[2] === 'board-window')).toEqual([['/bin/bash', TOOLS + '/run-queue.sh', 'board-window']])
})

test('the session start opens nothing and reads nothing', async ($, on) => {
  const { calls } = stubs(on)
  await start($)
  expect(calls.runs).toEqual([])
  expect(calls.toasts).toEqual([])
})

test('a window that does not open is said in a toast', async ($, on) => {
  const { calls } = stubs(on, { open: { exit: 1, stderr: 'cargo is missing\n' } })
  await start($)
  await devboard($)
  expect(calls.toasts).toEqual(['The dev board did not open: cargo is missing'])
})

test('outside a pr-watch clone, a session that is not interactive: no command, no window', async ($, on) => {
  const { calls } = stubs(on)
  await start($, WS + '/service-orders')
  await start($, CLONE, false)
  expect(calls.registered).toEqual([])
  expect(calls.runs).toEqual([])
})
