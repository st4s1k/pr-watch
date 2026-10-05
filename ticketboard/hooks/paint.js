// ticketboard's paint: the Raster cells of the story bar and the spinners. Pure functions, no $.
// A Raster takes RGB, so the colours come from Claude Code's own theme tables (2.1.289, the same values devboard
// uses), picked by the session's theme; the terminal's default background stays under every cell.

export const DEFAULT = 0x01000000                      // the terminal's own colour

const rgb = (r, g, b) => ({ r, g, b })
export const PALETTES = {
  dark: {
    green: rgb(78, 186, 101), greenLo: rgb(44, 120, 64), blue: rgb(147, 165, 255), blueLo: rgb(87, 105, 247),
    amber: rgb(255, 193, 7), amberLo: rgb(170, 120, 20), red: rgb(255, 107, 128), redLo: rgb(170, 60, 80),
    track: rgb(70, 70, 70),
  },
  light: {
    green: rgb(44, 122, 57), greenLo: rgb(78, 166, 92), blue: rgb(87, 105, 247), blueLo: rgb(137, 155, 255),
    amber: rgb(150, 108, 30), amberLo: rgb(200, 160, 80), red: rgb(171, 43, 63), redLo: rgb(210, 110, 125),
    track: rgb(200, 200, 200),
  },
}

// Any light theme gets the light palette; dark, auto and the rest the dark one
export const paletteFor = (theme) => (/light/.test(String(theme || '')) ? PALETTES.light : PALETTES.dark)

const pack = (c) => (c.r << 16) | (c.g << 8) | c.b
const mix = (a, b, f) => rgb(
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

// How many cells each part of the bar takes: its share of `total`, rounded, never more than `columns`
export function barParts(parts, total, columns) {
  let used = 0
  return parts.map((p) => {
    const n = Math.min(columns - used, Math.round((p.steps / Math.max(1, total)) * columns))
    used += n
    return { tone: p.tone, n }
  }).filter((p) => p.n > 0)
}

// Bars drawn as devboard draws them: one row of ▄ (the lower half block), a solid line half a cell tall, a bit thicker
// than ━. The pr-watch session, 2026-10-06: two rows (▄ over ▀) first, then one, since in the maintainer's terminal
// the two rows showed a seam: "I think the lines are too thick, look like double lines"
export const BAR_ROWS = 1
export const thick = (cells, rows = BAR_ROWS) =>
  (rows === 2 ? [0, 1] : [0]).flatMap((row) => cells.map(([, color]) => [rows === 2 ? (row ? '▀' : '▄') : '▄', color]))

// The story bar: each part a gradient in its colour, then the track
export function barCells(parts, total, columns, p) {
  const cells = []
  for (const part of barParts(parts, total, columns)) {
    const hi = p[part.tone] || p.green
    const lo = p[part.tone + 'Lo'] || p.greenLo
    for (let i = 0; i < part.n; i++) cells.push(['━', mix(lo, hi, part.n > 1 ? i / (part.n - 1) : 1)])
  }
  while (cells.length < columns) cells.push(['━', p.track])
  return cells
}

const SPIN = '⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏'
export const spinCells = (p, frame, tone = 'blue') => [[SPIN[frame % SPIN.length], p[tone] || p.blue]]
