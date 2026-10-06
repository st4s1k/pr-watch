// devboard: /devboard opens a pane with everything the pr-watch development flow runs: the runner and its watchdog,
// the item in flight with its journey (build, check, push, release), the bug runner's own, the tests job (the full
// suite on each release, beside the builds), the week's usage, what comes next (the Queue and the Bugs), what
// shipped, what waits on the side, and the sessions and the log behind buttons. Read again every 5 s while it is
// open; one line under the prompt, read every 30 s while it is closed. Every number comes from
// `progress.py --peek --json`: words.js and lists.js lay it out, paint.js paints the bars, this file draws.
// Motion (the light along the running stage and the item being built, spinners, a busy session's dot) is repainted
// with $.ui.blit at about 8 frames a second, only while something runs and the pane is open, and never with
// /config's reduced motion on; the pane itself redraws only on a new read.
// Clicks: plain boxes and text hear none, so every card and every line of the board has a hit layer laid over it
// (hit.js, a Client that draws nothing), and the board's background one under it; a click on a list (Next up, Bugs,
// Released) selects it, a click anywhere else lets it go. Buttons and the gate's box are drawn over the hit layers,
// where the line keeps their room, so they take their own clicks.
// Only in an interactive session opened in ~/Workspace/pr-watch or ~/Workspace/pr-watch-tools; anywhere else
// (service repos, pr-watch's worktrees, the runner's claude -p builds, PR Watch's review sessions) it does nothing.
// Module variables reset on every reload (each save under --plugin-dir); session.start sets them again.
import { atom, read as readState, update } from 'claude-code'
import { board, endQuestion, errorPrompt, notes, statusLine } from './words.js'
import { LISTS, clampTop } from './lists.js'
import { boardRow, height, place, wheel } from './layout.js'
import { BAR, dotCells, encode, journeyCells, miniCells, paletteFor, shimmerCells, spinCells, thick, usageCells, usageText } from './paint.js'
import { MAX, MIN } from './gatebox.js'
import { buttonsWidth, segsWidth, width } from './text.js'

const PANE = 'devboard'
const PLACES = ['/Workspace/pr-watch', '/Workspace/pr-watch-tools']
const OPEN_EVERY_MS = 5000
const CLOSED_EVERY_MS = 30000
const FRAME_MS = 125
const KEEP = 'Keep it running'
const END = 'End it'

let tools = ''          // ~/Workspace/pr-watch-tools, set once the session is one of PLACES
let isOpen = false
let data = null         // progress.py's last answer
let problem = ''        // why the last read failed, if it did
let inflight = null     // the read that runs now: one at a time
let folds = { sessions: false, log: false, notify: false, watch: false, watchBugs: false }
const PAD_X = 2, PAD_Y = 1                   // the pane's padding around the board
let tops = { next: 0, bugs: 0, released: 0 }   // each list's first row shown: its ▲ ▼ move it, and once selected the wheel and keys
const hex = (c) => '#' + [c.r, c.g, c.b].map((x) => Math.round(x).toString(16).padStart(2, '0')).join('')   // a palette colour as Ink takes it
let selected = null                // the list a click selected (Next up, Bugs, Released): it takes the wheel and the arrow keys
let selectedAt = 0                 // when: the focus move of that same click must not let it go again
let bodyRows = 40                  // the pane's window, as last drawn: the arrow and page keys move the board by it
let gate = { want: null, seq: 0, written: 0, writing: null, timer: null }   // the gate as its box set it, and its writes
let lastWheel = -Infinity          // when the wheel last moved a list: a row at most every STEP_MS
let reducedMotion = false          // /config's reduced motion: nothing moves
let laid = null         // the board as last drawn, and the pane's scroll then: where a wheel tick lands
let paneOffset = 0
const GLYPH = BAR === 'thin' ? '━' : '▄'   // a bar's glyph in text, as the Raster draws it
let theme = 'dark'      // /config's theme: the Raster colours follow it
let moving = []         // what the last drawing animates: { key, draw, columns }
let surface = ''
let frame = 0
// What a toast has already said in this session (a stop, a failed test, a release, a failed tests job run, a Stuck
// row): each once. It lives in $.state, so a reload of the module does not say it again; the releases that shipped
// before the session are noted without a toast.
const told = atom({ plugin: 'devboard', key: 'told' }, [])
// The notifications the toasts made, kept until dismissed ({ key, text, at }); noteList mirrors it for the render
const kept = atom({ plugin: 'devboard', key: 'notes' }, [])
let noteList = []
async function dismiss($, key) {
  await update($, kept, (old) => old.filter((n) => key !== '*' && n.key !== key))
  noteList = await readState($, kept)
  $.ui.invalidate('ui.render')
}

// The cells of one painted node at a frame, row after row: a bar as thick as its rows (paint.js thick())
function cells(draw, columns, n) {
  const p = paletteFor(theme)
  const bar = (c) => thick(c, (draw.rows || 1) > 1 ? 'two' : BAR).flat()   // BAR: paint.js, the style in use
  if (draw.kind === 'journey') return bar(journeyCells(draw.shape, p, n))
  if (draw.kind === 'usage') return bar(usageCells(draw.usage, columns, p))
  if (draw.kind === 'mini') return bar(miniCells(draw.fraction, columns, p))
  if (draw.kind === 'spin') return spinCells(p, n)
  if (draw.kind === 'shimmer') return shimmerCells(draw.text, p, n)
  return dotCells(p, n, draw.color || 'success')
}

// The Desktop app has no Raster: the same bars in text, in the theme's own colours
const ROLE = { done: 'success', fill: 'permission', failed: 'error', track: undefined, now: undefined, gap: undefined }
function asText(draw, columns) {
  if (draw.kind === 'shimmer') return [{ t: draw.text, c: 'permission', b: true }]
  if (draw.kind === 'journey') {
    return draw.shape.map((c) => ({ t: c.role === 'gap' ? ' ' : c.role === 'now' ? '┃' : GLYPH, c: ROLE[c.role], d: c.role === 'track' }))
  }
  if (draw.kind === 'usage') return usageText(draw.usage, columns)
  const fraction = draw.fraction
  const used = Math.round(fraction * columns)
  return [{ t: GLYPH.repeat(used), c: 'permission' }, { t: GLYPH.repeat(columns - used), d: true }]
}

// Pause and Resume (run-queue.sh pause | resume): Pause stops the runners' Claude sessions now, kept, and starts none
// until Resume; Resume lets them go on once the health check is green. The board shows it at once, the next read after.
async function pauseOrResume($) {
  const verb = data && data.pause && data.pause.by === 'you' ? 'resume' : 'pause'
  try {
    const r = await $.process.run(['/bin/bash', tools + '/run-queue.sh', verb], { cwd: tools, timeoutMs: 20000 })
    if (r.exitCode !== 0) throw new Error(r.stderr.trim() || 'exit ' + r.exitCode)
    const at = await $.clock.now()
    if (data) data = { ...data, pause: verb === 'pause' ? { by: 'you', since: new Date(at).toTimeString().slice(0, 5), waiting_for: [] } : null }
    $.ui.invalidate('ui.render')
  } catch (err) {
    $.ui.toast('Could not ' + verb + ': ' + err.message)
  }
  await refresh($)
}

// Top-level, so validate can follow $ into them
async function read($) {
  try {
    const rows = await $.config.list()
    const row = rows.find((r) => r.key === 'theme')
    if (row) theme = String(row.value)
    const motion = rows.find((r) => /reduc\w*motion/i.test(r.key))
    reducedMotion = !!(motion && motion.value === true)
  } catch (err) {
    // the theme stays as it was
  }
  const settledAtStart = gate.want != null && gate.written === gate.seq && !gate.writing
  try {
    const r = await $.process.run(['/usr/bin/python3', tools + '/progress.py', '--peek', '--json'],
      { cwd: tools, timeoutMs: 60000 })
    if (r.exitCode !== 0) throw new Error('exit ' + r.exitCode + ': ' + (r.stderr.trim().split('\n').pop() || ''))
    data = JSON.parse(r.stdout)
    problem = ''
    // A read that began before the gate's last write landed says the old gate: the box's value stays the truth
    if (gate.want != null && !(settledAtStart && gate.written === gate.seq && !gate.writing)) data = withGate(data, gate.want)
    else gate.want = null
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

// PR Watch's new error records (runner/errorwatch.py: new or failing again, open, not while the health check is red,
// one message per 10 min, one session of those the board is open in) go to this session as a prompt of their own, a
// turn once it is idle; then acknowledged in PR Watch, so its Errors panel shows what the board did not catch. A
// hand-over that fails makes them new again.
async function handErrors($) {
  let found = []
  try {
    const r = await $.process.run(['/usr/bin/python3', tools + '/runner/errorwatch.py', '--take'], { cwd: tools, timeoutMs: 30000 })
    found = r.exitCode === 0 ? JSON.parse(r.stdout || '[]') : []
  } catch (err) {
    return
  }
  if (!found.length) return
  const ids = found.map((x) => x.id)
  try {
    await $.prompt.submit({ text: errorPrompt(found) })
    const acked = await $.process.run(['/usr/bin/python3', tools + '/runner/errorwatch.py', '--ack', ...ids], { cwd: tools, timeoutMs: 30000 })
    $.ui.toast('Dev board: ' + found.length + ' new PR Watch error' + (found.length > 1 ? 's' : '') + ' handed to this session' +
      (Number(acked.stdout) > 0 ? ', acknowledged in PR Watch.' : '.'))
  } catch (err) {
    await $.process.run(['/usr/bin/python3', tools + '/runner/errorwatch.py', '--untake', ...ids], { cwd: tools, timeoutMs: 30000 })
    $.ui.toast('Dev board: could not hand the new PR Watch errors over: ' + err.message)
  }
}

// The toasts: on the 30 s timer, from the last read; each event once per session
async function tell($) {
  if (!data) return
  const said = await readState($, told)
  noteList = await readState($, kept)
  const fresh = notes(data).filter((n) => !said.includes(n.key))
  if (!fresh.length) return
  const first = !said.includes('baseline')
  const at = await $.clock.now()
  const shown = fresh.filter((n) => !(first && n.quiet))
  for (const n of shown) $.ui.toast(n.text)
  if (shown.length) {
    await update($, kept, (old) => [...old, ...shown.map((n) => ({ key: n.key, text: n.text, at }))])
    noteList = await readState($, kept)
    $.ui.invalidate('ui.render')
  }
  await update($, told, (old) => [...old, ...(first ? ['baseline'] : []), ...fresh.map((n) => n.key)])
}

// One frame: only what moves is repainted, never the pane
async function tick($) {
  if (!isOpen || surface !== 'terminal' || !moving.length || reducedMotion) return
  frame += 1
  for (const m of moving) {
    if (m.draw.kind === 'dot' && frame % 4) continue           // a busy dot changes twice a second
    try {
      await $.ui.blit({ requestId: PANE, key: m.key, columns: m.columns, rows: m.draw.rows || 1, cells: encode(cells(m.draw, m.columns, frame)) })
    } catch (err) {
      moving = moving.filter((x) => x.key !== m.key)           // not mounted any more: the next drawing says again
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

// The gate's box (gatebox.js) posts its whole state, { points, on }, at each press. The board shows it at once; gate.json
// is written GATE_MS after the last of a run of presses, one write at a time, the latest last, whole (a temp file,
// then a rename): { points } on, { points, on: false } off; usage.py reads it before every build. A read of
// progress.py that began before the last write landed never puts the older gate back (read())
const GATE_MS = 300
const withGate = (d, g) => (d && d.usage ? { ...d, usage: { ...d.usage, gate_points: g.points, gate_on: g.on, gate_open_from_used: 100 - g.points } } : d)

function setGate($, want) {
  gate.want = want
  gate.seq += 1
  data = withGate(data, want)
  $.ui.status(problem || statusLine(data))
  $.ui.invalidate('ui.render')
  if (gate.timer) gate.timer.cancel()
  gate.timer = $.clock.after(GATE_MS, () => { gate.timer = null; writeGate($) })
}

async function writeGate($) {
  if (gate.writing) return gate.writing                // the write after it takes the latest
  gate.writing = (async () => {
    while (gate.written < gate.seq) {
      const seq = gate.seq
      const want = gate.want
      const path = tools + '/gate.json'
      try {
        await $.fs.write(path + '.tmp', JSON.stringify(want.on ? { points: want.points } : { points: want.points, on: false }))
        const r = await $.process.run(['/bin/mv', '-f', path + '.tmp', path], { timeoutMs: 10000 })
        if (r.exitCode !== 0) throw new Error(r.stderr.trim() || 'exit ' + r.exitCode)
        gate.written = seq
      } catch (err) {
        $.ui.toast('Could not save the gate: ' + err.message)
        gate.want = null                               // the next read shows the gate as it is
        gate.written = gate.seq
      }
    }
  })().finally(() => { gate.writing = null })
  return gate.writing
}

const lengths = () => Object.fromEntries(Object.entries(LISTS).map(([key, l]) => [key, { n: l.items(data).length, rows: l.rows }]))

function moveList($, key, by) {
  const { n, rows } = lengths()[key]
  tops = { ...tops, [key]: clampTop(clampTop(tops[key] || 0, n, rows) + by, n, rows) }
  $.ui.invalidate('ui.render')
}

// The arrow, page, Home and End keys move the board while a hit layer has the keyboard (a click gave it) and no list
// is selected: the window is brought to a row marker (an empty box at each row of the board, register.js draws them)
function scrollBoard($, key) {
  const to = boardRow(key, paneOffset, bodyRows, laid ? height(laid) + 2 * PAD_Y : 0)
  if (to !== null) $.ui.scroll({ in: PANE, to: { key: 'row-' + to }, block: 'start' }).catch(() => {})
}

// A click in a list selects it (one at a time); a click elsewhere, Escape or another button lets it go
async function select($, key) {
  selectedAt = await $.clock.now()
  if (selected === key) return
  selected = key
  $.ui.invalidate('ui.render')
}
function letGo($) {
  if (!selected) return false
  selected = null
  $.ui.invalidate('ui.render')
  return true
}
const LIST_OF = Object.fromEntries(Object.entries(LISTS).flatMap(([key, l]) => [[l.up, [key, -1]], [l.down, [key, 1]]]))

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
      if (!isOpen) await refresh($)                 // open, the pane's own reads keep `data` fresh
      await tell($)
      if (isOpen) await handErrors($)
    })
    $.clock.every(FRAME_MS, () => tick($))
    $.clock.after(1000, () => refresh($))       // the status line from the start, without holding the session up
    // Last: register throws on a taken name, and a throw skips the rest of this hook
    try {
      await $.command.register({ name: 'devboard', description: 'Open the dev board: the item in flight, usage, queue, releases, sessions', immediate: true })
    } catch (err) {
      $.ui.log('devboard: /devboard not added: ' + err.message)
    }
    return next(e)
  })

  on('command.run', { command: 'devboard' }, async ($) => {
    if (!tools) return { text: 'devboard runs only in ~/Workspace/pr-watch and ~/Workspace/pr-watch-tools.' }
    isOpen = true
    refresh($)                                 // not awaited: a slow first read must not hold the command past its budget
    const placed = await $.ui.open({ id: PANE, title: 'Dev board', closeOnEscape: true, rows: 40 })
    if (placed && placed.isPlaced === false) $.ui.toast('The dev board waits: ' + placed.reason)
    return {}                                  // a { text } would go into the transcript, and Claude reads it
  })


  // A click elsewhere in the pane (the focus ring moves) lets the selected list go
  on('ui.focus', async ($, e, next) => {
    if (e.requestId === PANE && selected && e.origin && e.origin.kind === 'person' && (await $.clock.now()) - selectedAt > 400) letGo($)
    return next(e)
  })

  // The pane's Clients post here: a hit layer (hit.js: a click on a list selects it, on anything else lets it go; its
  // keys move the selected list, else the board) and the gate's box (gatebox.js: its points and switch)
  on('ui.message', async ($, e, next) => {
    if (e.requestId !== PANE) return next(e)
    const d = e.data || {}
    if (/^hit-/.test(e.element)) {
      const key = e.element.slice(4)
      if (d.down) {
        if (LISTS[key]) await select($, key)
        else letGo($)
      } else if (d.key) {
        const dir = { up: -1, down: 1 }[d.key]
        const page = { pageup: -1, pagedown: 1 }[d.key]
        if (selected && (dir || page)) moveList($, selected, dir || page * LISTS[selected].rows)
        else scrollBoard($, d.key)
      }
      return {}
    }
    if (e.element !== 'gate-box') return next(e)
    letGo($)
    const points = Math.round(Number(d.points))
    if (!Number.isFinite(points) || points < MIN || points > MAX) return next(e)
    const want = { points, on: d.on !== false }
    const now = data && data.usage ? { points: data.usage.gate_points, on: data.usage.gate_on !== false } : null
    if (!now || now.points !== want.points || now.on !== want.on) setGate($, want)
    return { props: want }
  })

  // Escape while the pane has the keyboard lets a selected list go first; the next Escape closes the pane. (A close
  // hook answers { deny } or next: an empty answer is skipped, and the pane closes)
  on('ui.close', async ($, e, next) => {
    if (e.id === PANE && e.origin && e.origin.kind === 'person' && letGo($)) return { deny: 'the selected list let go first' }
    if (e.id === PANE) isOpen = false
    return next(e)
  })

  // Once a list is selected, the wheel over it moves it a row (no faster than one every STEP_MS) and the arrow and page
  // keys move it, not the pane; at its top or bottom they stay the list's. Otherwise the pane scrolls as usual
  on('ui.scroll', async ($, e, next) => {
    if (e.requestId !== PANE || !laid || !selected) return next(e)
    const now = await $.clock.now()
    const to = wheel(laid, e.pointer, paneOffset, { x: PAD_X, y: PAD_Y }, lengths(), tops, e.by, now, lastWheel, selected)
    if (to === null) return next(e)
    const { n, rows } = lengths()[to.key]
    if (to.to !== clampTop(tops[to.key] || 0, n, rows)) {
      tops = { ...tops, [to.key]: to.to }
      lastWheel = now
      $.ui.invalidate('ui.render')
    }
    return {}
  })

  on('ui.render', { component: 'Pane' }, async ($, e, next) => {
    if (e.requestId !== PANE) return next(e)
    isOpen = true                              // drawn means open, also after a reload reset the variable
    surface = e.surface
    const { Box, Text, Button, Raster, Client } = $.ui.resolve(e)
    const cols = Math.max(40, (e.props && e.props.bodyColumns) || (e.viewport && e.viewport.columns) || 80)
    paneOffset = (e.props && e.props.scroll && e.props.scroll.offset) || 0
    bodyRows = (e.props && e.props.scroll && e.props.scroll.bodyRows) || bodyRows
    const terminal = surface === 'terminal'
    const animated = []
    const press = {
      close: () => {
        isOpen = false                         // our own close does not come back through our ui.close hook
        selected = null
        return $.ui.close({ id: PANE })
      },
      show: () => {
        letGo($)
        folds = { ...folds, sessions: !folds.sessions }
        $.ui.invalidate('ui.render')
      },
      'n-fold': () => {
        letGo($)
        folds = { ...folds, notify: !folds.notify }
        $.ui.invalidate('ui.render')
      },
      'n-all': () => dismiss($, '*'),
      watch: () => {
        letGo($)
        folds = { ...folds, watch: !folds.watch }
        $.ui.invalidate('ui.render')
      },
      'watch-bugs': () => {
        letGo($)
        folds = { ...folds, watchBugs: !folds.watchBugs }
        $.ui.invalidate('ui.render')
      },
      pause: () => (letGo($), pauseOrResume($)),
      ...Object.fromEntries(Object.entries(LIST_OF).map(([button, [key, dir]]) =>   // where a surface draws no Client
        [button, async () => { await select($, key); moveList($, key, dir * LISTS[key].rows) }])),
      log: () => {
        letGo($)
        folds = { ...folds, log: !folds.log }
        $.ui.invalidate('ui.render')
      },
    }
    const text = (s, key) => Text({
      key,
      wrap: 'truncate-end',
      ...(s.c ? { color: s.c } : {}),
      ...(s.bg ? { backgroundColor: s.bg } : {}),
      ...(s.b ? { bold: true } : {}),
      ...(s.d ? { dimColor: true } : {}),
      children: [s.t],
    })
    const paint = (key, draw, columns) => {
      if (!terminal) return null
      if (draw.kind === 'spin' || draw.kind === 'dot' || draw.live) animated.push({ key, draw, columns })
      return Raster({ key, columns, rows: draw.rows || 1, cells: encode(cells(draw, columns, reducedMotion ? 0 : frame)) })
    }
    const layers = !!Client                    // a surface that draws Clients: hit layers, buttons and the gate box on top
    const gateClient = (s) => Client({ key: s.key, module: './gatebox.js', props: s.props, width: s.columns })
    const seg = (s, i) => {
      if (s.client) {                          // the gate's box: drawn over the hit layer (top()); here its room
        return layers ? text({ t: ' '.repeat(s.columns) }, 'p' + i) : text({ t: String(s.props.points).padStart(3) + '  ' }, 'p' + i)
      }
      if (!s.paint) return text(s, 'p' + i)
      if (s.draw) {
        return paint(s.key, s.draw, s.columns) ||
          Box({ key: s.key, flexDirection: 'row', children: asText(s.draw, s.columns).map((x, j) => text(x, 'p' + j)) })
      }
      return paint(s.key, { kind: s.paint, color: s.color }, 1) ||
        text({ t: s.paint === 'spin' ? '◐' : '●', c: s.color === 'blue' ? 'permission' : s.color }, 'p' + i)
    }
    // A hit layer over (or, for a container's background, under) what is drawn: it fills its parent
    const hit = (key) => Box({ key: 'hl-' + key, position: 'absolute', top: 0, left: 0, right: 0, bottom: 0,
      children: [Client({ key: 'hit-' + key, module: './hit.js', width: '100%', height: '100%' })] })
    // What takes its own clicks inside a card or a top-level line, drawn over its hit layer where the line keeps room:
    // each Button, and the gate's box. Found in `n` (not in a card inside it), placed by layout.js
    const top = (n) => {
      const out = []
      const walk = (x, inner) => {
        if (inner && x.k === 'card') return
        if (x.k === 'line') {
          const at = place(n, x.key)
          if (!at) return
          let left = at.left + x.w - buttonsWidth(x.buttons) + 1
          for (const b of x.buttons || []) {
            out.push(Box({ key: 'tb-' + b.key, position: 'absolute', top: at.top, left, children: [Button({
              key: b.key, label: b.label, onPress: b.end ? () => (letGo($), endSession($, b.end)) : b.dismiss ? () => dismiss($, b.dismiss) : press[b.key] })] }))
            left += width(b.label) + 5
          }
          let col = at.left
          for (const s of x.segs) {
            if (s.client) out.push(Box({ key: 'tg-' + s.key, position: 'absolute', top: at.top, left: col, children: [gateClient(s)] }))
            col += segsWidth([s])
          }
        }
        for (const c of x.children || []) walk(c, true)
      }
      walk(n, false)
      return out
    }
    const layered = (n, drawn, grow) => Box({ key: 'w-' + n.key, flexDirection: 'column', width: n.width || n.w,
      ...(grow ? { flexGrow: 1 } : {}), children: [drawn, hit(n.key), ...top(n)] })
    const draw = (n, inCard = false) => {
      const kids = () => n.children.map((c) => draw(c, inCard))
      switch (n.k) {
        case 'col':
          return Box({ key: n.key, flexDirection: 'column', ...(n.width ? { width: n.width } : {}),
            children: [...(layers && !inCard ? [hit('bg-' + n.key)] : []), ...kids()] })
        case 'row':
          return Box({ key: n.key, flexDirection: 'row', columnGap: n.gap || 0,
            children: [...(layers && !inCard ? [hit('bg-' + n.key)] : []), ...kids()] })
        case 'card': {
          const p = paletteFor(theme)
          const box = Box({
            key: n.key, flexDirection: 'column', width: n.width, borderStyle: 'round', paddingX: 1,
            ...(n.grow || (layers && !inCard) ? { flexGrow: 1 } : {}),
            ...(n.selected ? { borderColor: hex(p.blue) } : n.edge === 'dim' ? { borderDimColor: true } : { borderColor: n.edge }),   // selected: the board's blue edge, nothing else
            ...(n.bg ? { backgroundColor: n.bg } : {}),
            children: n.children.map((c) => draw(c, true)),
          })
          return layers && !inCard ? layered(n, box, n.grow) : box
        }
        case 'gap':
          return Box({ key: n.key, height: 1 })
        case 'paint':
          return paint(n.key, n.draw, n.columns) ||
            Box({ key: n.key, flexDirection: 'row', children: asText(n.draw, n.columns).map((s, i) => text(s, 'p' + i)) })
        default: {
          const buttons = (n.buttons || []).map((b) => (layers
            ? Box({ key: b.key, width: width(b.label) + 4 })   // its room: the Button is drawn over the hit layer (top())
            : Button({ key: b.key, label: b.label, onPress: b.end ? () => (letGo($), endSession($, b.end)) : b.dismiss ? () => dismiss($, b.dismiss) : press[b.key] })))
          const line = Box({
            key: n.key,
            flexDirection: 'row',
            columnGap: buttons.length ? 1 : 0,
            children: [Box({ key: 't', flexDirection: 'row', flexGrow: 1, flexShrink: 1, children: n.segs.map(seg) }), ...buttons],
          })
          return layers && !inCard ? layered(n, line, false) : line
        }
      }
    }
    laid = board(data, cols - 2 * PAD_X, { ...folds, tops, selected, notes: noteList }, problem)
    const rows = height(laid) + 2 * PAD_Y
    const tree = Box({                          // room around the board: two columns each side, a line above and below
      key: 'root', flexDirection: 'column', width: cols,
      children: [
        ...(layers ? [hit('bg-root')] : []),   // the background: under the board, it hears the margins
        ...Array.from({ length: rows }, (_, i) => Box({ key: 'row-' + i, position: 'absolute', top: i, left: 0, width: 0, height: 1 })),
        Box({ key: 'pad', flexDirection: 'column', marginX: PAD_X, marginY: PAD_Y, children: [draw(laid)] }),
      ],
    })
    moving = animated
    return tree
  })
}
