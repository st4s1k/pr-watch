// devboard: /devboard opens a pane with everything the pr-watch development flow runs: both runners and their items
// in flight, the tests job, the week's usage and its gate, the queue and the bugs, what shipped, what waits on the
// side, PR Watch's error records the runner triaged, and the sessions and the log behind buttons. Every number comes from `progress.py --peek --json`, read every
// 5 s while the pane is open; every 30 s while it is closed, for one line under the prompt and the toasts.
// components/ lays the board out, ui/ holds the pieces it is made of. The engine follows `$` only within one file,
// so every hook that reads, draws or acts on a press is here; input.ts holds the pane's clicks, keys and gate box.
// Motion (the light along a running stage and the item being built, spinners, a busy session's dot) is repainted
// with $.ui.blit at about 8 frames a second, only while something moves and the pane is open, and never with
// /config's reduced motion on; the pane itself redraws on a new read, and 4 times a second while an In flight card's
// border pulses (a border is no Raster: it moves only when the pane is drawn again).
// Only in an interactive session opened in ~/Workspace/pr-watch or ~/Workspace/pr-watch-tools; anywhere else
// (service repos, pr-watch's worktrees, the runner's claude -p builds, PR Watch's review sessions) it does nothing.
import { atom, read as readState, update } from 'claude-code'
import type { Elements, EngineInterface, On } from 'claude-code'
import type { RunnerSession } from './model.ts'
import { Board, type BoardActions } from './components/Board.tsx'
import { PAD, Pane } from './components/Pane.tsx'
import { afterRead, gateSettled } from './gate.ts'
import { registerInput } from './input.ts'
import { press, settingsAfterRead, settingsSettled } from './settings.ts'
import { registerSettings } from './settingsio.ts'
import { afterVersionRead, registerVersion } from './version.ts'
import { registerSessionName } from './sessionname.ts'
import { registerStopStart } from './stopstart.ts'
import { registerSuitePane } from './suitepane.tsx'
import { asNode } from './layout.ts'
import { LISTS } from './lists.ts'
import { drawCells, encode } from './paint.ts'
import { paletteFor } from './palette.ts'
import { endQuestion } from './prompts.ts'
import { board, letGo, look, moveList, PANE, paths, select, statusText, SUITE, toggle, view } from './state.ts'
import { fresh, type Note } from './toasts.ts'
import { drawWith, type Drawing } from './ui/context.ts'

const PLACES = ['/Workspace/pr-watch', '/Workspace/pr-watch-tools']
const OPEN_EVERY_MS = 5000
const CLOSED_EVERY_MS = 30000
const FRAME_MS = 125
const PULSE_EVERY = 2                          // frames between two drawings of a pulsing border: 4 a second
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
    look.models = [...(rows.find((r) => r.key === 'model')?.options || [])]   // Claude Code's own list, never typed in
  } catch (err) {
    // the theme stays as it was
  }
  const settledAtStart = gateSettled()
  const settingsAtStart = settingsSettled()
  try {
    const r = await $.process.run(['/usr/bin/python3', board.tools + paths.progress, '--peek', '--json'], { cwd: board.tools, timeoutMs: 60000 })
    if (r.exitCode !== 0) throw new Error('exit ' + r.exitCode + ': ' + (r.stderr.trim().split('\n').pop() || ''))
    board.data = settingsAfterRead(afterRead(JSON.parse(r.stdout), settledAtStart), settingsAtStart)
    board.problem = ''
    board.updated = afterVersionRead(board.updated)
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
    const r = await $.process.run(['/bin/bash', board.tools + paths.queue, verb], { cwd: board.tools, timeoutMs: 20000 })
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

// × and Clear done on the Errors card (runner/errorwatch.py --clear <id> | --clear-done): gone at once, then read again
async function clearErrors($: EngineInterface, id: string) {
  const gone = (e: { id: string; done: boolean }) => e.done && (id === '*' || e.id === id)
  if (board.data) board.data = { ...board.data, errors: (board.data.errors || []).filter((e) => !gone(e)) }
  $.ui.invalidate('ui.render')
  try {
    const r = await $.process.run(['/usr/bin/python3', board.tools + paths.errorwatch, ...(id === '*' ? ['--clear-done'] : ['--clear', id])],
      { cwd: board.tools, timeoutMs: 20000 })
    if (r.exitCode !== 0) throw new Error(r.stderr.trim() || 'exit ' + r.exitCode)
  } catch (err) {
    $.ui.toast('Could not clear the error' + (id === '*' ? 's' : '') + ': ' + message(err))
  }
  await refresh($)
}

// Log on a failed Tests job card: its suite log in a pane of its own (suitepane.tsx draws it), open at once, the log
// read into it (board/suitelog.py)
async function openSuiteLog($: EngineInterface, tag: string) {
  board.suite = null
  board.suiteTag = tag
  const placed = await $.ui.open({ id: SUITE, title: 'Suite log · ' + tag, focus: true, closeOnEscape: true, rows: 40 })
  if (placed && placed.isPlaced === false) $.ui.toast('The suite log waits: ' + placed.reason)
  try {
    const r = await $.process.run(['/usr/bin/python3', board.tools + paths.suitelog, tag], { cwd: board.tools, timeoutMs: 30000 })
    if (r.exitCode !== 0) throw new Error(r.stderr.trim().split('\n').pop() || 'exit ' + r.exitCode)
    board.suite = JSON.parse(r.stdout)
  } catch (err) {
    board.suite = { tag, path: '', failed: [], log: [], cut: 0, missing: 'Could not read the suite log: ' + message(err) }
  }
  $.ui.invalidate('ui.render')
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

// One frame: only what moves is repainted, and the pane while a border pulses
async function tick($: EngineInterface) {
  if (!board.isOpen || look.surface !== 'terminal' || look.reducedMotion || (!look.moving.length && !look.pulsing)) return
  look.frame += 1
  if (look.pulsing && look.frame % PULSE_EVERY === 0) $.ui.invalidate('ui.render')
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
    pause: () => {
      if (letGo()) $.ui.invalidate('ui.render')
      return pauseOrResume($)
    },
    stop: () => { if (letGo()) $.ui.invalidate('ui.render') },    // stopstart.ts asks how, then stops
    start: () => { if (letGo()) $.ui.invalidate('ui.render') },   // stopstart.ts starts
    toggle: (fold) => {
      letGo()
      toggle(fold)
      $.ui.invalidate('ui.render')
    },
    dismiss: (key) => dismiss($, key),
    clearError: (id) => {
      letGo()
      return clearErrors($, id)
    },
    end: (s) => {
      if (letGo()) $.ui.invalidate('ui.render')
      return endSession($, s)
    },
    setting: (lane, part, value) => {        // shown at once; settingsio.ts writes it
      letGo()
      board.data = press(board.data, lane, part, value)
      $.ui.invalidate('ui.render')
    },
    suiteLog: (tag) => {
      if (letGo()) $.ui.invalidate('ui.render')
      return openSuiteLog($, tag)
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
  registerSuitePane(on)
  registerSettings(on)
  registerVersion(on)
  registerSessionName(on)
  registerStopStart(on)

  on('ui.render', { component: 'Pane' }, async ($, e, next) => {
    if (e.requestId !== PANE) return next(e)
    board.isOpen = true                        // drawn means open, also after a reload reset the variable
    look.surface = e.surface
    const cols = Math.max(40, e.props?.bodyColumns || e.viewport?.columns || 80)
    view.paneOffset = e.props?.scroll?.offset || 0
    view.bodyRows = e.props?.scroll?.bodyRows || view.bodyRows
    const context: Drawing = { el: $.ui.resolve(e) as Elements['terminal'], terminal: e.surface === 'terminal',
      palette: paletteFor(look.theme), frame: look.reducedMotion ? 0 : look.frame, moves: e.surface === 'terminal' && !look.reducedMotion,
      moving: [], pulsing: false }
    const width = cols - 2 * PAD.x
    const laid = drawWith(context, () => <Board data={board.data} width={width} problem={board.problem} on={actions($)}
      view={{ folds: view.folds, tops: view.tops, selected: view.selected, notes: board.notes, models: look.models, updated: board.updated?.version }} />)
    view.laid = asNode(laid)
    view.laidCols = width
    look.moving = context.moving
    look.pulsing = context.pulsing
    return drawWith(context, () => <Pane board={laid} width={cols} />)
  })
}
