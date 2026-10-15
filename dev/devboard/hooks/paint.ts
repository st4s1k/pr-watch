// devboard's paint: the Raster cells of its bars, spinners, dots and shining titles, and the same in text where a
// surface has no Raster. Pure, no $. The terminal's default background stays under every cell.
// A bar is one row of box drawing (━ and its marks ┃ ┇ ┊). Block glyphs (▄, ▄ over ▀) were tried in 0.6.4 and 0.6.5:
// in the maintainer's terminal they showed a seam between cells and rows ("look like double lines"). Ghostty draws
// them with no seam, so there (terminal.ts) the same bars are block glyphs: blockRow below.
import { journeyCells, type JourneyCell } from './journey.ts'
import { base64 } from './base64.ts'
import { endsHalf, usageCells, usageText } from './usagebar.ts'
import type { Usage } from './model.ts'
import type { TextSeg } from './text.ts'
import { mix, type Cell, type Palette, type Rgb } from './palette.ts'

// What a Raster draws: a journey or a week (`live`: a light moves along it), the 5-hour window, a spinner, a busy
// session's dot, a title being built
export type Draw =
  | { kind: 'journey'; shape: JourneyCell[]; live: boolean }
  | { kind: 'usage'; usage: Usage; thin?: boolean }
  | { kind: 'mini'; fraction: number }
  | { kind: 'spin' }
  | { kind: 'dot'; color: 'success' }
  | { kind: 'shimmer'; text: string; live: true }

const DEFAULT = 0x01000000                             // the terminal's own colour
const packed = (c: Rgb) => (c.r << 16) | (c.g << 8) | c.b

const WIDE = 0x25a1                                    // □ for a code point a Raster refuses: one past U+FFFF (an emoji)

// A row of cells as a Raster's base64: [code point, colour, background] per cell
export function encode(cells: Cell[]) {
  const words = new Uint32Array(cells.length * 3)
  cells.forEach(([ch, color], i) => {
    const code = ch.codePointAt(0) || 32
    words[i * 3] = code > 0xffff ? WIDE : code
    words[i * 3 + 1] = color == null ? DEFAULT : packed(color)
    words[i * 3 + 2] = DEFAULT
  })
  return base64(new Uint8Array(words.buffer))
}

// A small bar: the 5-hour window; with block bars its fill ends at half a cell, as the week's does
function miniCells(fraction: number, columns: number, p: Palette, blocks: boolean): Cell[] {
  const used = Math.max(0, Math.min(1, fraction)) * columns
  return Array.from({ length: columns }, (_, i): Cell => (i < Math.floor(used) || (i === 0 && fraction > 0)
    ? ['─', p.blue, 'body'] : blocks && endsHalf(used, i) ? ['╴', p.blue, 'body'] : ['─', p.track, 'body']))
}

// A title in the running blue with a soft light that moves along it, a letter a frame, then a pause: the item a
// runner builds now, in its list. At frame 0 (and with reduced motion, which never moves on) plain blue
export function shimmerCells(text: string, p: Palette, frame = 0): Cell[] {
  const chars = [...text]
  const at = frame ? (frame % (chars.length + 24)) - 4 : -99
  return chars.map((ch, i) => [ch, mix(p.blue, p.shine, Math.max(0, 1 - Math.abs(i - at) / 4) * 0.85)])
}

const SPIN = '⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏'
const spinCells = (p: Palette, frame: number): Cell[] => [[SPIN[frame % SPIN.length] || '⠋', p.blue]]

// A busy session's dot: bright, then softer, once a second at 8 frames a second
const dotCells = (p: Palette, frame: number, color: 'success'): Cell[] =>
  [['●', Math.floor(frame / 4) % 2 ? mix(p[color], p.track, 0.5) : p[color]]]

const barRow = (cells: Cell[]): Cell[] => cells.map(([ch, color, kind]) => (kind === 'gap' ? [' ', null] : [ch, color]))

// Block bars (Ghostty): a row of lower half blocks, the fill's end half a cell, every mark a thin full-height line in
// its own colour (the calendar in the text colour, the gate's in amber). No glyph ends at 1/8 of a half cell.
// `posts`: each mark a whole cell in its colour, so the bar runs on at it with no gap and the mark stands over it (the
// Usage card's week bar, `thin`; the maintainer, 2026-10-14, on the Bar view's: "the segment bars are weird thin, but
// with big space")
const BLOCK: Record<string, string> = { '━': '▄', '─': '▄', '╸': '▖', '╴': '▖', '┃': '▏', '┇': '▏' }
const blockRow = (cells: Cell[], posts = false): Cell[] =>
  cells.map(([ch, color, kind]) => (kind === 'gap' ? [' ', null] : [posts && kind === 'mark' ? '█' : BLOCK[ch] || ch, color]))
const bar = (cells: Cell[], blocks: boolean, posts = false) => (blocks ? blockRow(cells, posts) : barRow(cells))

// The cells of one drawing at a frame; `blocks`: the terminal draws block bars (terminal.ts)
export function drawCells(draw: Draw, columns: number, p: Palette, frame: number, blocks = false): Cell[] {
  switch (draw.kind) {
    case 'journey': return bar(journeyCells(draw.shape, p, frame), blocks)
    case 'usage': return bar(usageCells(draw.usage, columns, p, draw.thin), blocks, draw.thin)
    case 'mini': return bar(miniCells(draw.fraction, columns, p, blocks), blocks)
    case 'spin': return spinCells(p, frame)
    case 'shimmer': return shimmerCells(draw.text, p, frame)
    case 'dot': return dotCells(p, frame, draw.color)
  }
}

// The same drawing in text, in the theme's own colours, for a surface with no Raster (the Desktop app)
const ROLE: Record<string, TextSeg['c']> = { done: 'success', fill: 'permission', failed: 'error' }
export function drawText(draw: Draw, columns: number): TextSeg[] {
  switch (draw.kind) {
    case 'shimmer': return [{ t: draw.text, c: 'permission', b: true }]
    case 'journey': return draw.shape.map((c) => ({ t: c.role === 'gap' ? ' ' : '━', c: ROLE[c.role], d: c.role === 'track' }))
    case 'usage': return usageText(draw.usage, columns)
    case 'spin': return [{ t: '◐', c: 'permission' }]
    case 'dot': return [{ t: '●', c: draw.color }]
    case 'mini': {
      const used = Math.round(draw.fraction * columns)
      return [{ t: '━'.repeat(used), c: 'permission' }, { t: '━'.repeat(columns - used), d: true }]
    }
  }
}

// What moves: spinners and dots always, a bar or a title while live
export const moves = (draw: Draw) => draw.kind === 'spin' || draw.kind === 'dot' || ('live' in draw && draw.live)
