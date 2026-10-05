// devboard's paint: the Raster cells of its bars, spinners and dots. Pure functions, no $.
// A Raster takes RGB, so the colours come from Claude Code's own theme tables (2.1.289: dark and light, read from
// its binary), picked by the session's theme; the terminal's default background stays under every cell.
// A cell is [character, colour]; encode() packs a row of them as a Raster's base64.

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
      case 'gap': return [' ', null]
      case 'done': return ['━', mix(p.successLo, p.success, c.len > 1 ? c.i / (c.len - 1) : 1)]
      case 'failed': return ['━', p.error]
      case 'fill': return ['━', mix(mix(p.blueLo, p.blue, c.len > 1 ? c.i / (c.len - 1) : 1), p.shine, shineAt(c.i, c.len, frame))]
      case 'now': return ['┃', p.tick]
      default: return ['━', p.track]
    }
  })
}

// The week: used in a green gradient (amber or red when ahead), a track, the calendar tick and the gate's dashed tick
export function usageCells(u, columns, p) {
  const ahead = /ahead/.test(u.pace || '') ? parseInt(u.pace, 10) : 0
  const top = ahead >= u.gate_points ? p.error : ahead > 0 ? p.warning : p.success
  const low = mix(top, p.track, 0.45)
  const used = (u.week / 100) * columns
  const full = Math.floor(used)
  const cells = []
  for (let i = 0; i < columns; i++) {
    if (i < full) cells.push(['━', mix(low, top, full > 1 ? i / (full - 1) : 1)])
    else if (i === full && used - full >= 0.25) cells.push(['╸', top])
    else if (i === 0 && u.week > 0) cells.push(['╸', top])
    else cells.push(['━', p.track])
  }
  const at = (pct) => Math.min(columns - 1, Math.max(0, Math.round((pct / 100) * columns)))
  if (u.calendar != null) {
    const gate = u.calendar + u.gate_points
    if (gate <= 100) cells[at(gate)] = ['┇', p.warning]
    cells[at(u.calendar)] = ['┃', p.tick]
  }
  return cells
}

// A thin bar: the 5-hour window
export function miniCells(fraction, columns, p) {
  const used = Math.max(0, Math.min(1, fraction)) * columns
  return Array.from({ length: columns }, (_, i) => (i < Math.floor(used) || (i === 0 && fraction > 0)
    ? ['─', p.blue] : ['─', p.track]))
}

const SPIN = '⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏'
export const spinCells = (p, frame) => [[SPIN[frame % SPIN.length], p.blue]]

// A busy session's dot: bright, then softer, once a second at 8 frames a second
export const dotCells = (p, frame, color = 'success') => [['●', Math.floor(frame / 4) % 2 ? mix(p[color], p.track, 0.5) : p[color]]]
