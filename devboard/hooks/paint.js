// devboard's paint: the Raster cells of its bars, spinners and dots. Pure functions, no $.
// A Raster takes RGB, so the colours come from Claude Code's own theme tables (2.1.289: dark and light, read from
// its binary), picked by the session's theme; the terminal's default background stays under every cell.
// A cell is [character, colour]; encode() packs a row of them as a Raster's base64. A bar's cells carry a third
// field, what the cell is (body, dash, mark, gap), so thick() draws it as one row of ▄ with its marks on it.

export const DEFAULT = 0x01000000                      // the terminal's own colour

const rgb = (r, g, b) => ({ r, g, b })
export const PALETTES = {
  dark: {                                              // theme "dark": success, claudeBlue, permissionShimmer, …
    success: rgb(78, 186, 101), successLo: rgb(44, 120, 64), blue: rgb(147, 165, 255), blueLo: rgb(87, 105, 247),
    shine: rgb(207, 215, 255), warning: rgb(255, 193, 7), error: rgb(255, 107, 128), track: rgb(80, 80, 80),
    tick: rgb(255, 255, 255), faint: rgb(153, 153, 153),
  },
  light: {                                             // theme "light"
    success: rgb(44, 122, 57), successLo: rgb(78, 166, 92), blue: rgb(87, 105, 247), blueLo: rgb(137, 155, 255),
    shine: rgb(51, 72, 220), warning: rgb(150, 108, 30), error: rgb(171, 43, 63), track: rgb(175, 175, 175),
    tick: rgb(0, 0, 0), faint: rgb(102, 102, 102),
  },
}

// The palette for a /config theme value: any light theme gets the light one; dark, auto and the rest the dark one
export const paletteFor = (theme) => (/light/.test(String(theme || '')) ? PALETTES.light : PALETTES.dark)

const pack = (c) => (c.r << 16) | (c.g << 8) | c.b
export const mix = (a, b, f) => rgb(
  Math.round(a.r + (b.r - a.r) * f), Math.round(a.g + (b.g - a.g) * f), Math.round(a.b + (b.b - a.b) * f))

export function encode(cells) {
  const words = new Uint32Array(cells.length * 3)
  cells.forEach(([ch, color], i) => {
    words[i * 3] = ch.codePointAt(0)
    words[i * 3 + 1] = color == null ? DEFAULT : pack(color)
    words[i * 3 + 2] = DEFAULT
  })
  const bytes = new Uint8Array(words.buffer)
  if (typeof bytes.toBase64 === 'function') return bytes.toBase64()
  let text = ''
  for (const b of bytes) text += String.fromCharCode(b)
  return btoa(text)
}

// The journey's shape: one segment per stage, as long as its weight, one space between; done full, the running
// one filled to its fraction with a "now" tick after the fill, waiting ones a track
export function journeyShape(stages, columns) {
  const n = stages.length
  const room = Math.max(n * 2, columns - (n - 1))
  const total = stages.reduce((s, x) => s + Math.max(1, x.weight || 1), 0)
  const lens = stages.map((x) => Math.max(2, Math.round((Math.max(1, x.weight || 1) / total) * room)))
  let extra = lens.reduce((s, x) => s + x, 0) - room
  while (extra !== 0) {                                // rounding: take from or give to the longest segment
    const i = lens.indexOf(Math.max(...lens))
    lens[i] -= Math.sign(extra)
    extra -= Math.sign(extra)
  }
  const cells = []
  stages.forEach((x, s) => {
    if (s) cells.push({ role: 'gap' })
    const filled = x.state === 'running' ? Math.max(1, Math.min(lens[s] - 1, Math.round((x.fraction || 0) * lens[s]))) : 0
    for (let i = 0; i < lens[s]; i++) {
      if (x.state === 'done') cells.push({ role: 'done', stage: s, i, len: lens[s] })
      else if (x.state === 'failed') cells.push({ role: 'failed', stage: s })
      else if (x.state === 'running' && i < filled) cells.push({ role: 'fill', stage: s, i, len: filled })
      else if (x.state === 'running' && i === filled) cells.push({ role: 'now', stage: s })
      else cells.push({ role: 'track', stage: s })
    }
  })
  return cells
}

// Where the "now" tick is, in columns from the bar's left edge; null when nothing runs
export const nowAt = (shape) => {
  const i = shape.findIndex((c) => c.role === 'now')
  return i < 0 ? null : i
}

// A light that moves along the running fill: frame by frame one cell further, then round again
function shineAt(i, len, frame) {
  const at = (frame % (len + 8)) - 4
  return Math.max(0, 1 - Math.abs(i - at) / 3.5)
}

export function journeyCells(shape, p, frame = 0) {
  return shape.map((c) => {
    switch (c.role) {
      case 'gap': return [' ', null, 'gap']
      case 'done': return ['━', mix(p.successLo, p.success, c.len > 1 ? c.i / (c.len - 1) : 1), 'body']
      case 'failed': return ['━', p.error, 'body']
      case 'fill': return ['━', mix(mix(p.blueLo, p.blue, c.len > 1 ? c.i / (c.len - 1) : 1), p.shine, shineAt(c.i, c.len, frame)), 'body']
      case 'now': return ['┃', p.tick, 'mark']
      default: return ['━', p.track, 'body']
    }
  })
}

// How thick the bars are: one row of ▄ (the lower half block), half a cell tall, a bit thicker than ━, the marks
// (┃ ┇ ┊) on it in that row. The maintainer: "could you make the progress bars thicker?", then of two rows of half
// blocks (0.6.4): "I think the lines are too thick, look like double lines" (a seam between the rows in the terminal).
// 'two' (▄ over ▀) stays for a look in the preview (bars=two). Then one row of ▄ (0.6.5) showed a seam between
// every cell in the maintainer's terminal ("now there's that ... I wonder if we should go back to the thin lines, if
// there are no alternatives"): only the box-drawing ━ draws as one unbroken line there, so 'thin' is back (0.6.6)
export const BAR = 'thin'
export const BAR_ROWS = BAR === 'two' ? 2 : 1

// A bar's cells (journeyCells, usageCells, miniCells) as rows of [character, colour]: the body thick, the off stretch
// dashed, the marks across it, the gaps empty
export function thick(cells, style = BAR) {
  if (style === 'thin') return [cells.map(([ch, color, kind]) => (kind === 'gap' ? [' ', null] : [ch, color]))]   // ━ as drawn
  const two = style === 'two'
  const glyph = (c, i, row) => {
    const [ch, color, kind] = c
    if (kind === 'mark') return [ch, color]
    if (kind === 'gap') return [' ', null]
    if (kind === 'dash' && i % 2) return [' ', null]
    return [two && row ? '▀' : '▄', color]
  }
  const rows = two ? [0, 1] : [0]
  return rows.map((row) => cells.map((c, i) => glyph(c, i, row)))
}

// The week, cell by cell: used; the track; the calendar tick; the gate's dashed tick (builds pause at calendar +
// points); from 100 - points to the end the off stretch, where the gate is off, with a mark at its start. What was
// used is drawn over the off stretch
// What the gate does this week: on (gate.json "on", true unless false), where builds would pause (calendar + points)
// and where the gate is off (100 - points); a pause point at or past the off point never pauses (usage.py: a pause
// needs used > calendar + points and used + a build < 100 - points)
export function gateOf(u) {
  const on = u.gate_on !== false
  const off = u.gate_points != null ? 100 - u.gate_points : null
  const pause = u.calendar != null && u.gate_points != null ? u.calendar + u.gate_points : null
  return { on, off, pause, pauses: on && pause != null && off != null && pause < off && pause <= 100 }
}

export function usageShape(u, columns) {
  const used = (u.week / 100) * columns
  const full = Math.floor(used)
  const at = (pct) => Math.min(columns - 1, Math.max(0, Math.round((pct / 100) * columns)))
  const gate = gateOf(u)
  const offFrom = gate.on ? gate.off : null
  const roles = []
  for (let i = 0; i < columns; i++) {
    if (i < full) roles.push({ role: 'used', i, full })
    else if ((i === full && used - full >= 0.25) || (i === 0 && u.week > 0)) roles.push({ role: 'tip' })
    else if (offFrom != null && i >= at(offFrom)) roles.push({ role: 'off' })
    else roles.push({ role: 'track' })
  }
  if (offFrom != null && at(offFrom) >= Math.ceil(used)) roles[at(offFrom)] = { role: 'offmark' }
  if (u.calendar != null) {
    if (gate.pauses) roles[at(gate.pause)] = { role: 'gatemark' }
    roles[at(u.calendar)] = { role: 'calendar' }
  }
  return roles
}

// The week as Raster cells: used in a green gradient (amber or red when ahead), the track, the off stretch fainter
// and dashed, its mark, the calendar tick and the gate's dashed tick
export function usageCells(u, columns, p) {
  const ahead = /ahead/.test(u.pace || '') ? parseInt(u.pace, 10) : 0
  const top = ahead >= u.gate_points ? p.error : ahead > 0 ? p.warning : p.success
  const low = mix(top, p.track, 0.45)
  return usageShape(u, columns).map((c) => {
    switch (c.role) {
      case 'used': return ['━', mix(low, top, c.full > 1 ? c.i / (c.full - 1) : 1), 'body']
      case 'tip': return ['╸', top, 'body']
      case 'off': return ['╌', mix(p.faint, p.track, 0.35), 'dash']
      case 'offmark': return ['┊', p.faint, 'mark']
      case 'gatemark': return ['┇', p.warning, 'mark']
      case 'calendar': return ['┃', p.tick, 'mark']
      default: return ['━', p.track, 'body']
    }
  })
}

// The same week in text, for a surface with no Raster: one row, the bar's thick glyph
export function usageText(u, columns) {
  const ahead = /ahead/.test(u.pace || '') ? parseInt(u.pace, 10) : 0
  const tone = ahead >= u.gate_points ? 'error' : ahead > 0 ? 'warning' : 'success'
  const g = BAR === 'thin' ? '━' : '▄'
  const look = { used: [g, { c: tone }], tip: [g, { c: tone }], off: ['╌', { d: true }], offmark: ['┊', { c: 'inactive' }],
    gatemark: ['┇', { c: 'warning' }], calendar: ['┃', { b: true }], track: [g, { d: true }] }
  const segs = []
  for (const c of usageShape(u, columns)) {
    const [t, style] = look[c.role]
    const last = segs[segs.length - 1]
    if (last && last.role === c.role) last.t += t
    else segs.push({ role: c.role, t, ...style })
  }
  return segs.map(({ role, ...x }) => x)
}

// A small bar: the 5-hour window
export function miniCells(fraction, columns, p) {
  const used = Math.max(0, Math.min(1, fraction)) * columns
  return Array.from({ length: columns }, (_, i) => (i < Math.floor(used) || (i === 0 && fraction > 0)
    ? ['─', p.blue, 'body'] : ['─', p.track, 'body']))
}

// A title in the running blue with a soft light that moves along it, a letter a frame, then a pause: the item a
// runner builds now, in its list. At frame 0 (and with reduced motion, which never moves on) plain blue
export function shimmerCells(text, p, frame = 0) {
  const chars = [...text]
  const len = chars.length
  const at = frame ? (frame % (len + 24)) - 4 : -99
  return chars.map((ch, i) => [ch, mix(p.blue, p.shine, Math.max(0, 1 - Math.abs(i - at) / 4) * 0.85)])
}

const SPIN = '⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏'
export const spinCells = (p, frame) => [[SPIN[frame % SPIN.length], p.blue]]

// A busy session's dot: bright, then softer, once a second at 8 frames a second
export const dotCells = (p, frame, color = 'success') => [['●', Math.floor(frame / 4) % 2 ? mix(p[color], p.track, 0.5) : p[color]]]
