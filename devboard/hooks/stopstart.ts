// Stop and Start on the board's top line (run-queue.sh stop-all now|after, and start; runner/ts/stop.ts). The maintainer,
// 2026-10-07: "a [ Stop ] button, which would also be a graceful shutdown of all devboard operations and sessions,
// different from pause ... Stop/Start would be a bit more agressive, terminal, still graceful", then "ok" to Stop
// asking "Stop now" · "After the current items" · "Cancel". A press of either button lets a selected list go
// (register.tsx); this hook then asks and runs it. The board shows it at once; the next read shows what happens.
import type { EngineInterface, On } from 'claude-code'
import type { Stop } from './model.ts'
import { board, PANE, paths, statusText } from './state.ts'

export const NOW = 'Stop now'
export const AFTER = 'After the current items'
const CANCEL = 'Cancel'
export const STOP_QUESTION = 'Stop everything the development flow runs? Stop now: every runner session ends, but a push or ' +
  'release under way finishes first. After the current items: everything that runs finishes its item first. ' +
  'Your own sessions stay.'

const message = (err: unknown) => (err instanceof Error ? err.message : String(err))

// run-queue.sh with `args`: '' when it went, else why not
async function runQueue($: EngineInterface, args: string[]) {
  try {
    const r = await $.process.run(['/bin/bash', board.tools + paths.queue, ...args], { cwd: board.tools, timeoutMs: 20000 })
    return r.exitCode === 0 ? '' : r.stderr.trim() || 'exit ' + r.exitCode
  } catch (err) {
    return message(err)
  }
}

function show($: EngineInterface, stop: Stop | null) {
  if (board.data) board.data = { ...board.data, stop }
  $.ui.status(statusText())
  $.ui.invalidate('ui.render')
}

async function stop($: EngineInterface) {
  let answer
  try {
    answer = await $.ui.ask(STOP_QUESTION, { options: [NOW, AFTER, CANCEL], header: 'Stop' })
  } catch (err) {
    return                                     // dismissed
  }
  const how = answer === NOW ? 'now' : answer === AFTER ? 'after' : ''
  if (!how) return
  const failed = await runQueue($, ['stop-all', how])
  if (failed) return $.ui.toast('Could not stop: ' + failed)
  show($, { how, since: new Date(await $.clock.now()).toTimeString().slice(0, 5), waits: '', ended: '' })
}

async function start($: EngineInterface) {
  const failed = await runQueue($, ['start'])
  if (failed) return $.ui.toast('Could not start: ' + failed)
  show($, null)
}

export function registerStopStart(on: On) {
  on('ui.press', { plugin: 'devboard', element: 'stop' }, async ($, e, next) => {
    const done = await next(e)
    if (e.requestId === PANE) await stop($)
    return done
  })
  on('ui.press', { plugin: 'devboard', element: 'start' }, async ($, e, next) => {
    const done = await next(e)
    if (e.requestId === PANE) await start($)
    return done
  })
}
