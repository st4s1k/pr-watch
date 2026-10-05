// devboard: /devboard opens a pane with everything the pr-watch development flow runs: the runner and its watchdog,
// the item in flight with its journey (build, check, push, release), the bug runner's own, the tests job (the full
// suite on each release, beside the builds), the week's usage, what comes next (the Queue and the Bugs), what
// shipped, what waits on the side, and the sessions and the log behind buttons. Read again every 5 s while it is
// open; one line under the prompt, read every 30 s while it is closed. Every number comes from
// `progress.py --peek --json`: words.js and lists.js lay it out, paint.js paints the bars, this file draws.
// Motion (the light along the running stage and the item being built, spinners, a busy session's dot) is repainted
// with $.ui.blit at about 8 frames a second, only while something runs and the pane is open, and never with
// /config's reduced motion on; the pane itself redraws only on a new read.
// Only in an interactive session opened in ~/Workspace/pr-watch or ~/Workspace/pr-watch-tools; anywhere else
// (service repos, pr-watch's worktrees, the runner's claude -p builds, PR Watch's review sessions) it does nothing.
// Module variables reset on every reload (each save under --plugin-dir); session.start sets them again.
import { atom, read as readState, update } from 'claude-code'
import { board, endQuestion, notes, statusLine } from './words.js'
import { LISTS, clampTop } from './lists.js'
import { wheel } from './layout.js'
import { dotCells, encode, journeyCells, miniCells, PALETTES, paletteFor, shimmerCells, spinCells, usageCells, usageText } from './paint.js'
import { MAX, MIN } from './gatebox.js'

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
let folds = { sessions: false, log: false }
const PAD_X = 2, PAD_Y = 1                   // the pane's padding around the board
let tops = { next: 0, bugs: 0, released: 0 }   // each list's first row shown: its ▲ ▼ move it, and once selected the wheel and keys
let selected = null                // the list a click selected (Next up, Bugs, Released): it takes the wheel and the arrow keys
let selectedAt = 0                 // when: the focus move of that same click must not let it go again
let lastWheel = -Infinity          // when the wheel last moved a list: a row at most every STEP_MS
let reducedMotion = false          // /config's reduced motion: nothing moves
let laid = null         // the board as last drawn, and the pane's scroll then: where a wheel tick lands
let paneOffset = 0
let theme = 'dark'      // /config's theme: the Raster colours follow it
let moving = []         // what the last drawing animates: { key, draw, columns }
let surface = ''
let frame = 0
// What a toast has already said in this session (a stop, a failed test, a release, a failed tests job run, a Stuck
// row): each once. It lives in $.state, so a reload of the module does not say it again; the releases that shipped
// before the session are noted without a toast.
const told = atom({ plugin: 'devboard', key: 'told' }, [])

// The cells of one painted node at a frame
function cells(draw, columns, n) {
  const p = paletteFor(theme)
  if (draw.kind === 'journey') return journeyCells(draw.shape, p, n)
  if (draw.kind === 'usage') return usageCells(draw.usage, columns, p)
  if (draw.kind === 'mini') return miniCells(draw.fraction, columns, p)
  if (draw.kind === 'spin') return spinCells(p, n)
  if (draw.kind === 'shimmer') return shimmerCells(draw.text, p, n)
  return dotCells(p, n, draw.color || 'success')
}

// The Desktop app has no Raster: the same bars in text, in the theme's own colours
const ROLE = { done: 'success', fill: 'permission', failed: 'error', track: undefined, now: undefined, gap: undefined }
function asText(draw, columns) {
  if (draw.kind === 'shimmer') return [{ t: draw.text, c: 'permission', b: true }]
  if (draw.kind === 'journey') {
    return draw.shape.map((c) => ({ t: c.role === 'gap' ? ' ' : c.role === 'now' ? '┃' : '━', c: ROLE[c.role], d: c.role === 'track' }))
  }
  if (draw.kind === 'usage') return usageText(draw.usage, columns)
  const fraction = draw.fraction
  const used = Math.round(fraction * columns)
  return [{ t: '━'.repeat(used), c: 'permission' }, { t: '━'.repeat(columns - used), d: true }]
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

// The toasts: on the 30 s timer, from the last read; each event once per session
async function tell($) {
  if (!data) return
  const said = await readState($, told)
  const fresh = notes(data).filter((n) => !said.includes(n.key))
  if (!fresh.length) return
  const first = !said.includes('baseline')
  for (const n of fresh) if (!(first && n.quiet)) $.ui.toast(n.text)
  await update($, told, (old) => [...old, ...(first ? ['baseline'] : []), ...fresh.map((n) => n.key)])
}

// One frame: only what moves is repainted, never the pane
async function tick($) {
  if (!isOpen || surface !== 'terminal' || !moving.length || reducedMotion) return
  frame += 1
  for (const m of moving) {
    if (m.draw.kind === 'dot' && frame % 4) continue           // a busy dot changes twice a second
    try {
      await $.ui.blit({ requestId: PANE, key: m.key, columns: m.columns, rows: 1, cells: encode(cells(m.draw, m.columns, frame)) })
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

// The gate box's change (gatebox.js posts it): gate.json written whole (a temp file, then a rename), holding only the
// points; usage.py reads it before every build. The board follows at once, before the next read
async function saveGate($, points) {
  const path = tools + '/gate.json'
  try {
    await $.fs.write(path + '.tmp', JSON.stringify({ points }))
    const r = await $.process.run(['/bin/mv', '-f', path + '.tmp', path], { timeoutMs: 10000 })
    if (r.exitCode !== 0) throw new Error(r.stderr.trim() || 'exit ' + r.exitCode)
  } catch (err) {
    $.ui.toast('Could not save the gate: ' + err.message)
    return false
  }
  if (data && data.usage) data = { ...data, usage: { ...data.usage, gate_points: points, gate_open_from_used: 100 - points } }
  $.ui.status(problem || statusLine(data))
  $.ui.invalidate('ui.render')
  return true
}

const lengths = () => Object.fromEntries(Object.entries(LISTS).map(([key, l]) => [key, { n: l.items(data).length, rows: l.rows }]))

function moveList($, key, by) {
  const { n, rows } = lengths()[key]
  tops = { ...tops, [key]: clampTop(clampTop(tops[key] || 0, n, rows) + by, n, rows) }
  $.ui.invalidate('ui.render')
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
const TINT = { dark: '#2a2422', light: '#fbefe9' }   // a faint warm tint behind the selected list (the accent's hue)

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
    await refresh($)
    const placed = await $.ui.open({ id: PANE, title: 'Dev board', closeOnEscape: true, rows: 40 })
    if (placed && placed.isPlaced === false) $.ui.toast('The dev board waits: ' + placed.reason)
    return {}                                  // a { text } would go into the transcript, and Claude reads it
  })


  // A click elsewhere in the pane (the focus ring moves) lets the selected list go
  on('ui.focus', async ($, e, next) => {
    if (e.requestId === PANE && selected && e.origin && e.origin.kind === 'person' && (await $.clock.now()) - selectedAt > 400) letGo($)
    return next(e)
  })

  // The pane's Clients post here: a list card's (listbox.js: a click in it selects it, its ▲ ▼ and keys move it) and
  // the gate's box (gatebox.js: its new points)
  on('ui.message', async ($, e, next) => {
    const key = e.requestId === PANE && /^list-/.test(e.element) ? e.element.slice(5) : ''
    if (LISTS[key]) {
      await select($, key)
      const by = Math.round(Number((e.data || {}).move))
      if (by) moveList($, key, by)
      return {}
    }
    if (e.requestId !== PANE || e.element !== 'gate-box') return next(e)
    const points = Math.round(Number((e.data || {}).points))
    if (!Number.isFinite(points) || points < MIN || points > MAX) return next(e)
    return (await saveGate($, points)) ? { props: { points } } : next(e)
  })

  // Escape while the pane has the keyboard lets a selected list go first; the next Escape closes the pane
  on('ui.close', async ($, e, next) => {
    if (e.id === PANE && e.origin && e.origin.kind === 'person' && letGo($)) return {}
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
      return Raster({ key, columns, rows: 1, cells: encode(cells(draw, columns, reducedMotion ? 0 : frame)) })
    }
    const seg = (s, i) => {
      if (s.client) {                          // the gate's box: keys and clicks of its own (gatebox.js)
        return Client ? Client({ key: s.key, module: './gatebox.js', props: s.props, width: s.columns })
          : text({ t: String(s.props.points).padStart(3) + '  ' }, 'p' + i)
      }
      if (!s.paint) return text(s, 'p' + i)
      if (s.draw) {
        return paint(s.key, s.draw, s.columns) ||
          Box({ key: s.key, flexDirection: 'row', children: asText(s.draw, s.columns).map((x, j) => text(x, 'p' + j)) })
      }
      return paint(s.key, { kind: s.paint, color: s.color }, 1) ||
        text({ t: s.paint === 'spin' ? '◐' : '●', c: s.color === 'blue' ? 'permission' : s.color }, 'p' + i)
    }
    const draw = (n) => {
      switch (n.k) {
        case 'col':
          return Box({ key: n.key, flexDirection: 'column', ...(n.width ? { width: n.width } : {}), children: n.children.map(draw) })
        case 'row':
          return Box({ key: n.key, flexDirection: 'row', columnGap: n.gap || 0, children: n.children.map(draw) })
        case 'card': {
          // A list's inside is a Client (listbox.js): it hears the click that selects it, and its keys
          const p = paletteFor(theme)
          const inner = n.list && Client
            ? [Client({ key: 'list-' + n.key, module: './listbox.js', width: n.width - 4,
              props: { lines: JSON.parse(JSON.stringify(n.children)), rows: LISTS[n.key].rows, blue: p.blue, shine: p.shine,   // plain data
                still: reducedMotion } })]
            : n.children.map(draw)
          return Box({
            key: n.key, flexDirection: 'column', width: n.width, borderStyle: 'round', paddingX: 1,
            ...(n.grow ? { flexGrow: 1 } : {}),
            ...(n.selected ? { borderColor: 'claude' } : n.edge === 'dim' ? { borderDimColor: true } : { borderColor: n.edge }),
            ...(n.selected ? { backgroundColor: TINT[paletteFor(theme) === PALETTES.light ? 'light' : 'dark'] } : n.bg ? { backgroundColor: n.bg } : {}),
            children: inner,
          })
        }
        case 'gap':
          return Box({ key: n.key, height: 1 })
        case 'paint':
          return paint(n.key, n.draw, n.columns) ||
            Box({ key: n.key, flexDirection: 'row', children: asText(n.draw, n.columns).map((s, i) => text(s, 'p' + i)) })
        default: {
          const buttons = (n.buttons || []).map((b) => Button({
            key: b.key,
            label: b.label,
            onPress: b.end ? () => (letGo($), endSession($, b.end)) : press[b.key],
          }))
          return Box({
            key: n.key,
            flexDirection: 'row',
            columnGap: buttons.length ? 1 : 0,
            children: [Box({ key: 't', flexDirection: 'row', flexGrow: 1, flexShrink: 1, children: n.segs.map(seg) }), ...buttons],
          })
        }
      }
    }
    const tree = Box({                          // room around the board: two columns each side, a line above and below
      key: 'pad', flexDirection: 'column', paddingX: PAD_X, paddingY: PAD_Y,
      children: [draw(laid = board(data, cols - 2 * PAD_X, { ...folds, tops, selected }, problem))],
    })
    moving = animated
    return tree
  })
}
