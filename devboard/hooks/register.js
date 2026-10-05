// devboard: /devboard opens a pane with everything the pr-watch development flow runs (the runner and its watchdog,
// the week's usage, the build and the suite with their bars, what shipped, what comes next, sessions and the log
// behind buttons), read again every 5 s while it is open; one line under the prompt, read every 30 s while it is
// closed. Every number comes from `progress.py --peek --json`: words.js lays the rows out, this file draws them.
// Only in an interactive session opened in ~/Workspace/pr-watch or ~/Workspace/pr-watch-tools; anywhere else
// (service repos, pr-watch's worktrees, the runner's claude -p builds, PR Watch's review sessions) it does nothing.
// Module variables reset on every reload (each save under --plugin-dir); session.start sets them again.
import { board, endQuestion, statusLine } from './words.js'

const PANE = 'devboard'
const PLACES = ['/Workspace/pr-watch', '/Workspace/pr-watch-tools']
const OPEN_EVERY_MS = 5000
const CLOSED_EVERY_MS = 30000
const SPIN_EVERY_MS = 100
const SPIN = '⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏'
const DEFAULT_COLOR = 0x01000000                // a Raster takes RGB or the terminal's own colour: never a fixed RGB
const KEEP = 'Keep it running'
const END = 'End it'

let tools = ''          // ~/Workspace/pr-watch-tools, set once the session is one of PLACES
let isOpen = false
let data = null         // progress.py's last answer
let problem = ''        // why the last read failed, if it did
let inflight = null     // the read that runs now: one at a time
let folds = { sessions: false, log: false }
let spinners = []       // the spinner Rasters the last drawing holds, repainted by blit between drawings
let surface = ''
let frame = 0

// One spinner cell: a braille character in the terminal's own colour, as a Raster's base64 cells
function spinCells(n) {
  const bytes = new Uint8Array(Uint32Array.of(SPIN.charCodeAt(n % SPIN.length), DEFAULT_COLOR, DEFAULT_COLOR).buffer)
  if (typeof bytes.toBase64 === 'function') return bytes.toBase64()
  let text = ''
  for (const b of bytes) text += String.fromCharCode(b)
  return btoa(text)
}

// Top-level, so validate can follow $ into them
async function read($) {
  try {
    const r = await $.process.run(['/usr/bin/python3', tools + '/progress.py', '--peek', '--json'],
      { cwd: tools, timeoutMs: 60000 })
    if (r.exitCode !== 0) throw new Error('exit ' + r.exitCode + ': ' + (r.stderr.trim().split('\n').pop() || ''))
    data = JSON.parse(r.stdout)
    problem = ''
  } catch (err) {
    problem = 'could not read progress.py: ' + err.message
  }
  $.ui.status(problem || statusLine(data))
  $.ui.invalidate('ui.render')
}

function refresh($) {
  if (!inflight) inflight = read($).finally(() => { inflight = null })
  return inflight
}

async function spin($) {
  if (!isOpen || surface !== 'terminal' || !spinners.length) return
  frame += 1
  for (const key of spinners) {
    try {
      await $.ui.blit({ requestId: PANE, key, columns: 1, rows: 1, cells: spinCells(frame) })
    } catch (err) {
      spinners = spinners.filter((k) => k !== key)      // not mounted any more: the next drawing says again
    }
  }
}

// End asks first, then reads again: only a pid that is still one of the runner's sessions is ended
async function endSession($, s) {
  let answer
  try {
    answer = await $.ui.ask(endQuestion(s), { options: [KEEP, END], header: 'End session' })
  } catch (err) {
    return                                     // dismissed
  }
  if (answer !== END) return
  await refresh($)
  const still = data && data.sessions && data.sessions.runner.some((r) => r.pid === s.pid && r.label === s.label)
  if (!still) {
    $.ui.toast('The ' + s.label + ' session (pid ' + s.pid + ') had already ended.')
    return
  }
  try {
    const r = await $.process.run(['/bin/kill', s.pid], { timeoutMs: 10000 })
    $.ui.toast(r.exitCode === 0 ? 'Ended the ' + s.label + ' session (pid ' + s.pid + ').'
      : 'Could not end it: ' + r.stderr.trim())
  } catch (err) {
    $.ui.toast('Could not end it: ' + err.message)
  }
  await refresh($)
}

export function register(on) {
  on('session.start', async ($, e, next) => {
    const home = await $.env.get('HOME')
    const cwd = (e.cwd || '').replace(/\/+$/, '')
    if (!e.isInteractive || !home || !PLACES.some((p) => cwd === home + p)) return next(e)
    tools = home + '/Workspace/pr-watch-tools'
    // One set of timers per loaded module; a reload stops them and the new module starts its own
    $.clock.every(OPEN_EVERY_MS, async () => {
      if (isOpen) await refresh($)
    })
    $.clock.every(CLOSED_EVERY_MS, async () => {
      if (!isOpen) await refresh($)
    })
    $.clock.every(SPIN_EVERY_MS, () => spin($))  // repaints only the spinner cells, never the pane
    $.clock.after(1000, () => refresh($))       // the status line from the start, without holding the session up
    // Last: register throws on a taken name, and a throw skips the rest of this hook
    try {
      await $.command.register({ name: 'devboard', description: 'Open the dev board: runner, build, suite, releases, queue, usage', immediate: true })
    } catch (err) {
      $.ui.log('devboard: /devboard not added: ' + err.message)
    }
    return next(e)
  })

  on('command.run', { command: 'devboard' }, async ($) => {
    if (!tools) return { text: 'devboard runs only in ~/Workspace/pr-watch and ~/Workspace/pr-watch-tools.' }
    isOpen = true
    await refresh($)
    const placed = await $.ui.open({ id: PANE, title: 'Dev board', closeOnEscape: true, rows: 30 })
    if (placed && placed.isPlaced === false) $.ui.toast('The dev board waits: ' + placed.reason)
    return {}                                  // a { text } would go into the transcript, and Claude reads it
  })

  on('ui.close', async ($, e, next) => {
    if (e.id === PANE) isOpen = false
    return next(e)
  })

  on('ui.render', { component: 'Pane' }, async ($, e, next) => {
    if (e.requestId !== PANE) return next(e)
    isOpen = true                              // drawn means open, also after a reload reset the variable
    surface = e.surface
    const { Box, Text, Button, Raster } = $.ui.resolve(e)
    const cols = Math.max(40, (e.props && e.props.bodyColumns) || (e.viewport && e.viewport.columns) || 80)
    const press = {
      close: () => {
        isOpen = false                         // our own close does not come back through our ui.close hook
        return $.ui.close({ id: PANE })
      },
      show: () => {
        folds = { ...folds, sessions: !folds.sessions }
        $.ui.invalidate('ui.render')
      },
      log: () => {
        folds = { ...folds, log: !folds.log }
        $.ui.invalidate('ui.render')
      },
    }
    const shown = []
    const seg = (s, i) => {
      if (s.spin) {
        const key = 'spin-' + s.spin
        if (surface !== 'terminal') return Text({ key: 'p' + i, ...(s.c ? { color: s.c } : {}), children: ['●'] })
        shown.push(key)
        return Raster({ key, columns: 1, rows: 1, cells: spinCells(frame) })
      }
      return Text({
        key: 'p' + i,
        wrap: 'truncate-end',
        ...(s.c ? { color: s.c } : {}),
        ...(s.b ? { bold: true } : {}),
        ...(s.d ? { dimColor: true } : {}),
        children: [s.t],
      })
    }
    const children = board(data, cols, folds, problem).map((r) => {
      if (!r.segs.length && !r.buttons) return Box({ key: r.key, height: 1 })
      const buttons = (r.buttons || []).map((b) => Button({
        key: b.key,
        label: b.label,
        onPress: b.end ? () => endSession($, b.end) : press[b.key],
      }))
      return Box({
        key: r.key,
        flexDirection: 'row',
        columnGap: buttons.length ? 1 : 0,
        children: [
          Box({ key: 'text', flexDirection: 'row', flexGrow: 1, flexShrink: 1, children: r.segs.map(seg) }),
          ...buttons,
        ],
      })
    })
    spinners = shown
    return Box({ flexDirection: 'column', children })
  })
}
