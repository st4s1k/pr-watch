// The board's switches, each a run of run-queue.sh. Pause and Resume (pause | resume [lane]): the RUNNERS card's for
// every runner; each In flight card's for its own runner only (the maintainer, 2026-10-09: "I wish I could choose which
// runners to leave going overnight", "pause not stop"). A Pause ends the Claude sessions now, kept, and starts none
// until Resume; at Resume each goes on in the same session once the health check is green. Stop and Start on the
// RUNNERS card too (stop-all now|after, and start; runner/ts/stop.ts). A runner's line in NOW has its In flight card's
// Pause (components/Now.tsx). The maintainer, 2026-10-07: "a [ Stop ] button,
// which would also be a graceful shutdown of all devboard operations and sessions, different from pause ... Stop/Start
// would be a bit more agressive, terminal, still graceful", then "ok" to Stop asking "Stop now" · "After the current
// items" · "Cancel". A press of any lets a selected list go (register.tsx); this hook then asks and runs it. The board
// shows it at once; the next read shows what happens.
import type { EngineInterface, On } from 'claude-code'
import type { BoardData, Stop } from './model.ts'
import { PAUSE_LANES, RUNNER_PAUSES, type PauseLane } from './reader/watchlanes.ts'
import { board, changedByPress, PANE, paths, statusText } from './state.ts'

export const NOW = 'Stop now'
export const AFTER = 'After the current items'
const CANCEL = 'Cancel'
export const STOP_QUESTION = 'Stop everything the development flow runs? Stop now: every runner session ends, but a push or ' +
  'release under way finishes first. After the current items: everything that runs finishes its item first. ' +
  'Your own sessions stay.'

const message = (err: unknown) => (err instanceof Error ? err.message : String(err))

// The variable the board's calls set (PRW_BY=board), so queue.log says a press from a command (control.ts's whoIs)
export const BY_BOARD = { PRW_BY: 'board' }

// run-queue.sh with `args`: '' when it went, else why not
export async function runQueue($: EngineInterface, args: string[]) {
  try {
    const r = await $.process.run(['/bin/bash', board.tools + paths.queue, ...args],
      { cwd: board.tools, timeoutMs: 20000, env: BY_BOARD })
    return r.exitCode === 0 ? '' : r.stderr.trim() || 'exit ' + r.exitCode
  } catch (err) {
    return message(err)
  }
}

function show($: EngineInterface, data: BoardData | null) {
  if (data) board.data = data
  changedByPress()
  $.ui.status(statusText())
  $.ui.invalidate('ui.render')
}

// That runner paused by you on its own (its In flight card's Pause), else every runner by the RUNNERS card's
export const pausedByYou = (d: BoardData | null, lane: PauseLane | '') => (lane ? !!d?.lane_pauses?.[lane] : d?.pause?.by === 'you')

// The board as a Pause or Resume leaves it, before the next read: paused since <since>, or not ('')
export function afterPause(d: BoardData, lane: PauseLane | '', since: string): BoardData {
  if (!lane) return { ...d, pause: since ? { by: 'you', since, waiting_for: [] } : null }
  const { [lane]: _, ...others } = d.lane_pauses || {}
  return { ...d, lane_pauses: since ? { ...others, [lane]: since } : others }
}

async function pauseOrResume($: EngineInterface, lane: PauseLane | '') {
  const verb = pausedByYou(board.data, lane) ? 'resume' : 'pause'
  const failed = await runQueue($, [verb, ...(lane ? [lane] : [])])
  if (failed) return $.ui.toast('Could not ' + verb + ': ' + failed)
  const since = verb === 'pause' ? new Date(await $.clock.now()).toTimeString().slice(0, 5) : ''
  show($, board.data && afterPause(board.data, lane, since))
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
  const stopped: Stop = { how, since: new Date(await $.clock.now()).toTimeString().slice(0, 5), waits: '', ended: '' }
  show($, board.data && { ...board.data, stop: stopped })
}

// The Tests job card's Start: run-queue.sh start-tests; the next read shows it running
async function startTests($: EngineInterface) {
  const failed = await runQueue($, ['start-tests'])
  if (failed) $.ui.toast('Could not start the tests job: ' + failed)
}

// The SETTINGS card's API credit switch: run-queue.sh api-credit on|off; shown at once, the next read shows the file
async function apiCredit($: EngineInterface) {
  const on = !board.data?.api_credit
  const failed = await runQueue($, ['api-credit', on ? 'on' : 'off'])
  if (failed) return $.ui.toast('Could not switch the API credit: ' + failed)
  show($, board.data && { ...board.data, api_credit: on })
}

// Its cloud switch, the same: run-queue.sh cloud on|off
async function cloudMaster($: EngineInterface) {
  const on = !board.data?.cloud_on
  const failed = await runQueue($, ['cloud', on ? 'on' : 'off'])
  if (failed) return $.ui.toast('Could not switch cloud: ' + failed)
  show($, board.data && { ...board.data, cloud_on: on })
}

async function start($: EngineInterface) {
  const failed = await runQueue($, ['start'])
  if (failed) return $.ui.toast('Could not start: ' + failed)
  show($, board.data && { ...board.data, stop: null })
}

// A runner's own Start (its row in NOW): run-queue.sh start-<lane>; the next read shows it running
async function startOne($: EngineInterface, lane: string) {
  const failed = await runQueue($, ['start-' + lane])
  if (failed) $.ui.toast('Could not start the ' + lane + ' runner: ' + failed)
}

export function registerSwitches(on: On) {
  // the RUNNERS card's 'pause', each In flight card's 'pause-<lane>' and its runner's line in NOW the same, 'now-pause-<lane>'
  // (a key is drawn once: components/Now.tsx)
  for (const lane of ['', ...PAUSE_LANES] as const) {
    const element = lane ? new RegExp('^(now-)?pause-' + lane + '$') : 'pause'
    on('ui.press', { plugin: 'devboard', element }, async ($, e, next) => {
      const done = await next(e)
      if (e.requestId === PANE) await pauseOrResume($, lane)
      return done
    })
  }
  on('ui.press', { plugin: 'devboard', element: 'stop' }, async ($, e, next) => {
    const done = await next(e)
    if (e.requestId === PANE) await stop($)
    return done
  })
  on('ui.press', { plugin: 'devboard', element: 'start-tests' }, async ($, e, next) => {
    const done = await next(e)
    if (e.requestId === PANE) await startTests($)
    return done
  })
  on('ui.press', { plugin: 'devboard', element: 'api-credit' }, async ($, e, next) => {
    const done = await next(e)
    if (e.requestId === PANE) await apiCredit($)
    return done
  })
  on('ui.press', { plugin: 'devboard', element: 'cloud-master' }, async ($, e, next) => {
    const done = await next(e)
    if (e.requestId === PANE) await cloudMaster($)
    return done
  })
  for (const lane of RUNNER_PAUSES) {                // 'now-start-<lane>' (a key is drawn once: components/Now.tsx)
    on('ui.press', { plugin: 'devboard', element: 'now-start-' + lane }, async ($, e, next) => {
      const done = await next(e)
      if (e.requestId === PANE) await startOne($, lane)
      return done
    })
  }
  on('ui.press', { plugin: 'devboard', element: 'start' }, async ($, e, next) => {
    const done = await next(e)
    if (e.requestId === PANE) await start($)
    return done
  })
}
