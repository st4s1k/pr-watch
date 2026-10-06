// devboard: /devboard opens a pane with everything the pr-watch development flow runs: both runners and their items
// in flight, the tests job, the week's usage and its gate, the queue and the bugs, what shipped, what waits on the
// side, and the sessions and the log behind buttons. Every number comes from `progress.py --peek --json`, read every
// 5 s while the pane is open; every 30 s while it is closed, for one line under the prompt and the toasts.
// components/ lays the board out, ui/ holds the pieces it is made of. The engine follows `$` only within one file,
// so every hook that reads, draws or acts on a press is here; input.ts holds the pane's clicks, keys and gate box.
// Motion (the light along a running stage and the item being built, spinners, a busy session's dot) is repainted
// with $.ui.blit at about 8 frames a second, only while something moves and the pane is open, and never with
// /config's reduced motion on; the pane itself redraws only on a new read.
// Only in an interactive session opened in ~/Workspace/pr-watch or ~/Workspace/pr-watch-tools; anywhere else
// (service repos, pr-watch's worktrees, the runner's claude -p builds, PR Watch's review sessions) it does nothing.
import { atom, read as readState, update } from 'claude-code'
import type { Elements, EngineInterface, On } from 'claude-code'
import type { RunnerSession } from './model.ts'
import { Board, type BoardActions } from './components/Board.tsx'
import { PAD, Pane } from './components/Pane.tsx'
import { afterRead, gateSettled } from './gate.ts'
import { registerInput } from './input.ts'
import { asNode } from './layout.ts'
import { LISTS } from './lists.ts'
import { drawCells, encode } from './paint.ts'
import { paletteFor } from './palette.ts'
import { endQuestion, errorPrompt, handedOver, type ErrorRecord } from './prompts.ts'
import { board, letGo, look, moveList, PANE, select, statusText, toggle, view } from './state.ts'
import { fresh, type Note } from './toasts.ts'
import { drawWith, type Drawing } from './ui/context.ts'

const PLACES = ['/Workspace/pr-watch', '/Workspace/pr-watch-tools']
const OPEN_EVERY_MS = 5000
const CLOSED_EVERY_MS = 30000
const FRAME_MS = 125
const KEEP = 'Keep it running'
const END = 'End it'

// What a toast has already said in this session (a stop, a failed test, a release, a failed tests job run, a Stuck
// row): each once. It lives in $.state, so a reload of the module does not say it again; the releases that shipped
// before the session are noted without a toast. The notifications the toasts made are kept until dismissed.
const told = atom({ plugin: 'devboard', key: 'told' } as const, [] as string[])
const kept = atom({ plugin: 'devboard', key: 'notes' } as const, [] as Note[])

let inflight: Promise<void> | null = null       // the read that runs now: one at a time

const message = (err: unknown) => (err instanceof Error ? err.message : String(err))

// Top-level, so validate can follow $ into them
async function read($: EngineInterface) {
  try {
    const rows = await $.config.list()
    const theme = rows.find((r) => r.key === 'theme')
    if (theme) look.theme = String(theme.value)
    const motion = rows.find((r) => /reduc\w*motion/i.test(r.key))
    look.reducedMotion = !!(motion && motion.value === true)
  } catch (err) {
    // the theme stays as it was
  }
  const settledAtStart = gateSettled()
  try {
    const r = await $.process.run(['/usr/bin/python3', board.tools + '/progress.py', '--peek', '--json'], { cwd: board.tools, timeoutMs: 60000 })
    if (r.exitCode !== 0) throw new Error('exit ' + r.exitCode + ': ' + (r.stderr.trim().split('\n').pop() || ''))
    board.data = afterRead(JSON.parse(r.stdout), settledAtStart)
    board.problem = ''
  } catch (err) {
    board.problem = 'could not read progress.py: ' + message(err)
  }
  $.ui.status(statusText())
  $.ui.invalidate('ui.render')
}

function refresh($: EngineInterface) {
  if (!inflight) inflight = read($).finally(() => { inflight = null })
  return inflight
}

// Pause and Resume (run-queue.sh pause | resume): Pause stops the runners' Claude sessions now, kept, and starts none
// until Resume; Resume lets them go on once the health check is green. The board shows it at once, the next read after
async function pauseOrResume($: EngineInterface) {
  const verb = board.data?.pause?.by === 'you' ? 'resume' : 'pause'
  try {
    const r = await $.process.run(['/bin/bash', board.tools + '/run-queue.sh', verb], { cwd: board.tools, timeoutMs: 20000 })
    if (r.exitCode !== 0) throw new Error(r.stderr.trim() || 'exit ' + r.exitCode)
    const since = new Date(await $.clock.now()).toTimeString().slice(0, 5)
    if (board.data) board.data = { ...board.data, pause: verb === 'pause' ? { by: 'you', since, waiting_for: [] } : null }
    $.ui.invalidate('ui.render')
  } catch (err) {
    $.ui.toast('Could not ' + verb + ': ' + message(err))
  }
  await refresh($)
}

// End asks first, then reads again: only a pid that is still one of the runner's sessions is ended
async function endSession($: EngineInterface, s: RunnerSession) {
  let answer
  try {
    answer = await $.ui.ask(endQuestion(s), { options: [KEEP, END], header: 'End session' })
  } catch (err) {
    return                                     // dismissed
  }
  if (answer !== END) return
  await refresh($)
  if (!board.data?.sessions?.runner.some((r) => r.pid === s.pid && r.label === s.label)) {
    $.ui.toast('The ' + s.label + ' session (pid ' + s.pid + ') had already ended.')
    return
  }
  try {
    const r = await $.process.run(['/bin/kill', s.pid], { timeoutMs: 10000 })
    $.ui.toast(r.exitCode === 0 ? 'Ended the ' + s.label + ' session (pid ' + s.pid + ').' : 'Could not end it: ' + r.stderr.trim())
  } catch (err) {
    $.ui.toast('Could not end it: ' + message(err))
  }
  await refresh($)
}

// PR Watch's new error records (runner/errorwatch.py: new or failing again, open, not while the health check is red,
// one message per 10 min, one session of those the board is open in) go to this session as a prompt of their own, a
// turn once it is idle; then acknowledged in PR Watch, so its Errors panel shows what the board did not catch. A
// hand-over that fails makes them new again.
async function handErrors($: EngineInterface) {
  const errorwatch = board.tools + '/runner/errorwatch.py'
  let found: ErrorRecord[] = []
  try {
    const r = await $.process.run(['/usr/bin/python3', errorwatch, '--take'], { cwd: board.tools, timeoutMs: 30000 })
    found = r.exitCode === 0 ? JSON.parse(r.stdout || '[]') : []
  } catch (err) {
    return
  }
  if (!found.length) return
  const ids = found.map((x) => x.id)
  try {
    await $.prompt.submit({ text: errorPrompt(found) })
    const acked = await $.process.run(['/usr/bin/python3', errorwatch, '--ack', ...ids], { cwd: board.tools, timeoutMs: 30000 })
    $.ui.toast(handedOver(found.length, Number(acked.stdout) > 0))
  } catch (err) {
    await $.process.run(['/usr/bin/python3', errorwatch, '--untake', ...ids], { cwd: board.tools, timeoutMs: 30000 })
    $.ui.toast('Dev board: could not hand the new PR Watch errors over: ' + message(err))
  }
}

// The toasts: on the 30 s timer, from the last read; each event once per session, kept as a notification
async function tell($: EngineInterface) {
  if (!board.data) return
  const said = await readState($, told)
  board.notes = await readState($, kept)
  const { all, shown, first } = fresh(board.data, said)
  if (!all.length) return
  const at = await $.clock.now()
  for (const n of shown) $.ui.toast(n.text)
  if (shown.length) {
    await update($, kept, (old) => [...old, ...shown.map((n) => ({ key: n.key, text: n.text, at }))])
    board.notes = await readState($, kept)
    $.ui.invalidate('ui.render')
  }
  await update($, told, (old) => [...old, ...(first ? ['baseline'] : []), ...all.map((n) => n.key)])
}

async function dismiss($: EngineInterface, key: string) {
  await update($, kept, (old) => old.filter((n) => key !== '*' && n.key !== key))
  board.notes = await readState($, kept)
  $.ui.invalidate('ui.render')
}

// One frame: only what moves is repainted, never the pane
async function tick($: EngineInterface) {
  if (!board.isOpen || look.surface !== 'terminal' || !look.moving.length || look.reducedMotion) return
  look.frame += 1
  const palette = paletteFor(look.theme)
  for (const m of look.moving) {
    if (m.draw.kind === 'dot' && look.frame % 4) continue           // a busy dot changes twice a second
    try {
      await $.ui.blit({ requestId: PANE, key: m.key, columns: m.columns, rows: 1, cells: encode(drawCells(m.draw, m.columns, palette, look.frame)) })
    } catch (err) {
      look.moving = look.moving.filter((x) => x.key !== m.key)      // not mounted any more: the next drawing says again
    }
  }
}

// What the board's buttons do. A button lets a selected list go, but ▲ ▼ select their own list and move it
function actions($: EngineInterface): BoardActions {
  return {
    close: () => {
      board.isOpen = false                    // our own close does not come back through the ui.close hook
      view.selected = null
      return $.ui.close({ id: PANE })
    },
    pause: () => {
      if (letGo()) $.ui.invalidate('ui.render')
      return pauseOrResume($)
    },
    toggle: (fold) => {
      letGo()
      toggle(fold)
      $.ui.invalidate('ui.render')
    },
    dismiss: (key) => dismiss($, key),
    end: (s) => {
      if (letGo()) $.ui.invalidate('ui.render')
      return endSession($, s)
    },
    scroll: async (list, dir) => {
      select(list, await $.clock.now())
      moveList(list, dir * LISTS[list].rows)
      $.ui.invalidate('ui.render')
    },
  }
}

export function register(on: On) {
  on('session.start', async ($, e, next) => {
    const home = await $.env.get('HOME')
    const cwd = (e.cwd || '').replace(/\/+$/, '')
    if (!e.isInteractive || !home || !PLACES.some((p) => cwd === home + p)) return next(e)
    board.tools = home + '/Workspace/pr-watch-tools'
    // One set of timers per loaded module; a reload stops them and the new module starts its own
    $.clock.every(OPEN_EVERY_MS, async () => {
      if (board.isOpen) await refresh($)
    })
    $.clock.every(CLOSED_EVERY_MS, async () => {
      if (!board.isOpen) await refresh($)       // open, the pane's own reads keep the data fresh
      await tell($)
      if (board.isOpen) await handErrors($)
    })
    $.clock.every(FRAME_MS, () => tick($))
    $.clock.after(1000, () => refresh($))       // the status line from the start, without holding the session up
    // Last: register throws on a taken name, and a throw skips the rest of this hook
    try {
      await $.command.register({ name: 'devboard', description: 'Open the dev board: the item in flight, usage, queue, releases, sessions', immediate: true })
    } catch (err) {
      $.ui.log('devboard: /devboard not added: ' + message(err))
    }
    return next(e)
  })

  on('command.run', { command: 'devboard' }, async ($) => {
    if (!board.tools) return { text: 'devboard runs only in ~/Workspace/pr-watch and ~/Workspace/pr-watch-tools.' }
    board.isOpen = true
    refresh($)                                 // not awaited: a slow first read must not hold the command past its budget
    const placed = await $.ui.open({ id: PANE, title: 'Dev board', closeOnEscape: true, rows: 40 })
    if (placed && placed.isPlaced === false) $.ui.toast('The dev board waits: ' + placed.reason)
    return {}                                  // a { text } would go into the transcript, and Claude reads it
  })

  registerInput(on)

  on('ui.render', { component: 'Pane' }, async ($, e, next) => {
    if (e.requestId !== PANE) return next(e)
    board.isOpen = true                        // drawn means open, also after a reload reset the variable
    look.surface = e.surface
    const cols = Math.max(40, e.props?.bodyColumns || e.viewport?.columns || 80)
    view.paneOffset = e.props?.scroll?.offset || 0
    view.bodyRows = e.props?.scroll?.bodyRows || view.bodyRows
    const context: Drawing = { el: $.ui.resolve(e) as Elements['terminal'], terminal: e.surface === 'terminal',
      palette: paletteFor(look.theme), frame: look.reducedMotion ? 0 : look.frame, moving: [] }
    const width = cols - 2 * PAD.x
    const laid = drawWith(context, () => <Board data={board.data} width={width} problem={board.problem} on={actions($)}
      view={{ folds: view.folds, tops: view.tops, selected: view.selected, notes: board.notes }} />)
    view.laid = asNode(laid)
    view.laidCols = width
    look.moving = context.moving
    return drawWith(context, () => <Pane board={laid} width={cols} />)
  })
}
