// What every card is made of: rows of segments, and the small helpers that build them. Pure, no $.
// A row is { key, segs, hover }; a seg is text { t, c, b, d }, a button { btn }, an input { input }, or a painted strip
// { paint, alt }: the drawing paints `paint` as a Raster in the terminal and its `alt` text elsewhere. c is a tone
// (green, blue, amber, red), turned into the theme's colour when drawn. A `hover` row lights up under the pointer.
import type { BarPart, Tone } from '../model.ts'

export type TextSeg = { t: string; c?: Tone; b?: boolean; d?: boolean }
export type Btn = { key: string; label: string; press: string; plain?: boolean; dim?: boolean; hotkey?: string }
export type BtnSeg = { btn: Btn }
export type Paint = { key: string; kind: 'spin'; columns: 1; tone: Tone } | { key: string; kind: 'bar'; columns: number; parts: BarPart[]; total: number }
export type PaintSeg = { paint: Paint; alt: TextSeg[] }
export type InputSeg = { input: { key: string; sessionId: string; placeholder: string; columns: number; submit?: string; focus?: false } }
export type Seg = TextSeg | BtnSeg | PaintSeg | InputSeg

export type Row = { key: string; segs: Seg[]; hover?: boolean }
export type CardNode = { k: 'card'; key: string; rows: Row[]; selected?: boolean }   // selected: it takes the wheel (scroll.ts)
export type RowNode = { k: 'row'; key: string; segs: Seg[] }
export type BoardNode = CardNode | RowNode

export const fit = (s: unknown, n: number): string => {
  const text = String(s || '')
  if (n <= 0) return ''
  return text.length <= n ? text : text.slice(0, Math.max(0, n - 1)) + '…'
}
export const pad = (s: unknown, n: number) => fit(s, n).padEnd(Math.max(0, n))

export const segWidth = (s: Seg): number => ('btn' in s ? s.btn.label.length + (s.btn.plain ? (s.btn.hotkey ? 3 : 0) : 4)
  : 'paint' in s ? s.paint.columns : 'input' in s ? s.input.columns : s.t.length)
export const widthOf = (segs: Seg[]) => segs.reduce((w, s) => w + segWidth(s), 0)
export const rowWidth = (r: { segs: Seg[] }) => widthOf(r.segs)

export const T = (t: string, more: Omit<TextSeg, 't'> = {}): TextSeg => ({ t, ...more })
export const tone = (c?: Tone | null): Omit<TextSeg, 't'> => (c && c !== 'dim' ? { c } : { d: true })
export const blank = (key: string): Row => ({ key, segs: [] })
export const label = (t: string, width: number) => T(pad(t, width), { b: true, d: true })
export const spin = (key: string, c: Tone = 'blue'): PaintSeg => ({ paint: { key, kind: 'spin', columns: 1, tone: c }, alt: [T('●', { c })] })
export const card = (key: string, rows: Row[]): CardNode => ({ k: 'card', key, rows })

// A row with its buttons and boxes left blank, as wide: they are drawn over its hit layer instead (ui/HitLayer.tsx)
export const blanked = (row: Row): Row => ({ ...row, segs: row.segs.map((s) => ('btn' in s || 'input' in s ? T(' '.repeat(segWidth(s))) : s)) })
// A card's heading starts with a dim ▾ (open) or ▸ (folded to the heading alone): a click anywhere on the heading
// line folds or opens the card (fold.ts), a button on it keeps its own click. A folded heading still says what the card
// holds. `heading` is the mark, then the title `width` wide; `folds` reads a heading: true open, false folded, null none.
export const mark = (open: boolean) => T(open ? '▾ ' : '▸ ', { d: true })
export const heading = (title: string, open: boolean, width = title.length): Seg[] => [mark(open), label(title, width)]
export function folds(row: Row | undefined): boolean | null {
  const m = row?.segs.find((s) => 'btn' in s || 'paint' in s || 'input' in s || s.t.trim())
  return m && 't' in m && m.d && (m.t === '▾ ' || m.t === '▸ ') ? m.t === '▾ ' : null
}
export const link = (key: string, text: string, url: string): BtnSeg => ({ btn: { key, label: text, press: 'url:' + url, plain: true } })

// Right-align `right` after `left` on a row `cols` wide
export function spread(left: Seg[], right: Seg[], cols: number): Seg[] {
  return [...left, T(' '.repeat(Math.max(1, cols - widthOf(left) - widthOf(right)))), ...right]
}

// Words into lines of at most `width` characters
export function wrap(text: string, width: number): string[] {
  const lines: string[] = []
  let line = ''
  for (const word of String(text || '').split(/\s+/).filter(Boolean)) {
    if (line && (line + ' ' + word).length > width) {
      lines.push(line)
      line = ''
    }
    line = line ? line + ' ' + word : fit(word, width)
  }
  if (line) lines.push(line)
  return lines
}

export const plural = (n: number, word: string) => n + ' ' + word + (n === 1 ? '' : 's')

// How long ago, in a few characters: 40s, 12m, 3h, 2d
export function ago(seconds?: number): string {
  const s = Math.max(0, Math.round(seconds || 0))
  return s < 60 ? s + 's' : s < 3600 ? Math.floor(s / 60) + 'm' : s < 86400 ? Math.floor(s / 3600) + 'h' : Math.floor(s / 86400) + 'd'
}

// The pane's frame: padding around its edge, and each card's border plus padding inside
export const EDGE_X = 2
export const EDGE_Y = 1
export const CARD_PAD = 1
export const cardWidth = (cols: number) => cols - 2 * EDGE_X
export const innerWidth = (cols: number) => cardWidth(cols) - 2 - 2 * CARD_PAD

// The keycap buttons under the cards, in line with the cards' text. While a read runs, a spinner after them, where the
// person who pressed Refresh looks: the top card's "refreshing" may be scrolled away
export function buttonRow(btns: Seg[], checking = false): RowNode {
  const segs: Seg[] = [T(' '.repeat(1 + CARD_PAD))]
  btns.forEach((x, i) => segs.push(...(i ? [T('     ')] : []), x))
  if (checking) segs.push(T(' '), spin('spin-buttons'))
  return { k: 'row', key: 'buttons', segs }
}
