// ticketboard's paint: the Raster cells of the story bar and the spinners. Pure functions, no $.
// A Raster takes RGB, so the colours come from Claude Code's own theme tables (2.1.289, the same values devboard
// uses), picked by the session's theme; the terminal's default background stays under every cell.
import type { BarPart, Tone } from './model.ts'

export type Rgb = { r: number; g: number; b: number }
export type Palette = Record<'green' | 'greenLo' | 'blue' | 'blueLo' | 'amber' | 'amberLo' | 'red' | 'redLo' | 'track', Rgb>
export type Cell = [string, Rgb | null]

export const DEFAULT = 0x01000000                      // the terminal's own colour

const rgb = (r: number, g: number, b: number): Rgb => ({ r, g, b })
export const PALETTES: Record<'dark' | 'light', Palette> = {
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
export const paletteFor = (theme: unknown): Palette => (/light/.test(String(theme || '')) ? PALETTES.light : PALETTES.dark)

const pack = (c: Rgb) => (c.r << 16) | (c.g << 8) | c.b
const mix = (a: Rgb, b: Rgb, f: number) => rgb(
  Math.round(a.r + (b.r - a.r) * f), Math.round(a.g + (b.g - a.g) * f), Math.round(a.b + (b.b - a.b) * f))

export function encode(cells: Cell[]): string {
  const words = new Uint32Array(cells.length * 3)
  cells.forEach(([ch, color], i) => {
    words[i * 3] = ch.codePointAt(0) ?? 32
    words[i * 3 + 1] = color == null ? DEFAULT : pack(color)
    words[i * 3 + 2] = DEFAULT
  })
  const bytes = new Uint8Array(words.buffer) as Uint8Array & { toBase64?: () => string }
  if (typeof bytes.toBase64 === 'function') return bytes.toBase64()
  let text = ''
  for (const b of bytes) text += String.fromCharCode(b)
  return btoa(text)
}

// How many cells each part of the bar takes: its share of `total`, rounded, never more than `columns`
export function barParts(parts: BarPart[], total: number, columns: number): { tone: Tone; n: number }[] {
  let used = 0
  return parts.map((p) => {
    const n = Math.min(columns - used, Math.round((p.steps / Math.max(1, total)) * columns))
    used += n
    return { tone: p.tone, n }
  }).filter((p) => p.n > 0)
}

// Bars are the thin ━, as devboard's are. Tried and dropped on 2026-10-06 (with the pr-watch session): two rows of half
// blocks (▄ over ▀) and one row of ▄ or ▆. In the maintainer's terminal every block character shows a seam between
// cells, so they read as double or tiled lines; only box drawing (━) draws one unbroken line there.

// The story bar: each part a gradient in its colour, then the track
export function barCells(parts: BarPart[], total: number, columns: number, p: Palette): Cell[] {
  const cells: Cell[] = []
  for (const part of barParts(parts, total, columns)) {
    const hi = part.tone === 'dim' ? p.green : p[part.tone]
    const lo = part.tone === 'dim' ? p.greenLo : p[(part.tone + 'Lo') as keyof Palette]
    for (let i = 0; i < part.n; i++) cells.push(['━', mix(lo, hi, part.n > 1 ? i / (part.n - 1) : 1)])
  }
  while (cells.length < columns) cells.push(['━', p.track])
  return cells
}

const SPIN = '⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏'
export const spinCells = (p: Palette, frame: number, tone: Tone = 'blue'): Cell[] => [[SPIN[frame % SPIN.length]!, tone === 'dim' ? p.blue : p[tone]]]
