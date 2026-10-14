// devboard's text tools: widths, cuts, spans, and the segments a line is made of, fitted to its width. Pure, no $.
import type { RenderElement } from 'claude-code'
import type { Draw } from './paint.ts'
import type { Tone } from './model.ts'

// A run of text: its words, a theme colour, a tint behind it, bold, faint, and where ⌘Click takes it (links.ts)
export type TextSeg = { t: string; c?: Tone | `#${string}`; bg?: Tone; b?: boolean; d?: boolean; href?: string }   // c: a tone, or a palette colour (hex)
// Something painted in a line (a spinner, a dot, a small bar, a shining title), `columns` wide
export type PaintSeg = { key: string; draw: Draw; columns: number }
// An element of its own in a line (the gate's box), `columns` wide
export type ElementSeg = { element: RenderElement; columns: number }
export type Seg = TextSeg | PaintSeg | ElementSeg

export const width = (s: string) => [...s].length         // every character the board uses is one column wide

export function cut(s: string, n: number) {
  if (n <= 0) return ''
  const chars = [...s]
  return chars.length <= n ? s : chars.slice(0, n - 1).join('') + '…'
}

export const pad = (s: string, n: number) => s + ' '.repeat(Math.max(0, n - width(s)))
export const padStart = (s: string, n: number) => ' '.repeat(Math.max(0, n - width(s))) + s
export const isText = (s: Seg): s is TextSeg => 't' in s
const segWidth = (s: Seg) => (isText(s) ? width(s.t) : s.columns)
export const segsWidth = (segs: Seg[]) => segs.reduce((n, s) => n + segWidth(s), 0)
export const buttonsWidth = (labels: string[]) => labels.reduce((n, label) => n + width(label) + 5, 0)   // "[ Show ]", a gap

// Cuts segments to n columns: the text that does not fit ends with …, the rest go
function fitSegs(segs: Seg[], n: number) {
  const out: Seg[] = []
  let left = n
  for (const s of segs) {
    const w = segWidth(s)
    if (w <= left) {
      out.push(s)
      left -= w
      continue
    }
    if (isText(s) && left > 0) out.push({ ...s, t: cut(s.t, left) })
    break
  }
  return out
}

// Segments in `w` columns with `end` right after them, kept whole: the segments cut first ("Last done The In flight
// bar is one unbr… · 13:57")
export const fitBefore = (segs: Seg[], end: Seg[], w: number) => [...fitSegs(segs, Math.max(0, w - segsWidth(end))), ...end]

// A line's segments in `w` columns: cut to fit, the buttons' room kept, a right part pushed to the edge
export function fitLine(segs: Seg[], w: number, right?: Seg[], buttons: string[] = []) {
  const room = w - buttonsWidth(buttons)
  if (!right) return fitSegs(segs, room)
  const rightW = segsWidth(right)
  const left = fitSegs(segs, Math.max(0, room - rightW - 2))
  const gap = Math.max(1, room - segsWidth(left) - rightW)
  return fitSegs([...left, { t: ' '.repeat(gap) }, ...right], room)
}

// Parts joined with a grey " · " (or `sep`) on one line of `w`: the last parts dropped until it fits, the first kept
// (its line cuts it with …, never wraps)
export function fitParts(parts: Seg[][], w: number, sep = ' · '): Seg[] {
  const kept = parts.filter((p) => p.length)
  const joined = (n: number) => kept.slice(0, n).flatMap((p, i) => (i ? [{ t: sep, c: 'inactive' as const }, ...p] : p))
  for (let n = kept.length; n > 1; n--) if (segsWidth(joined(n)) <= w) return joined(n)
  return kept[0] || []
}

// Parts joined with " · " on up to `max` lines of `w`: whole parts per line, the last line cut with …
// (a part longer than a line breaks between its words)
export function pack(parts: string[], w: number, max = 2) {
  const tokens = parts.flatMap((part, i) => (width(part) <= w ? [{ t: part, sep: ' · ' }]
    : part.split(' ').map((word, j) => ({ t: word, sep: j ? ' ' : ' · ' }))).map((x, j) => (i || j ? x : { ...x, sep: '' })))
  const lines = ['']
  for (const { t, sep } of tokens) {
    const at = lines.length - 1
    const joined = lines[at] ? lines[at] + sep + t : t
    if (width(joined) <= w || !lines[at] || lines.length >= max) lines[at] = joined
    else lines.push(t)
  }
  return lines.map((l) => cut(l, w))
}

// A text on as many lines of `w` as it needs, whole: broken between its words, a word longer than a line broken in it
export function wrap(s: string, w: number) {
  if (w < 1) return [s]
  const lines: string[] = []
  let line = ''
  for (const word of s.split(/\s+/).filter(Boolean)) {
    const joined = line ? line + ' ' + word : word
    if (width(joined) <= w) {
      line = joined
      continue
    }
    if (line) lines.push(line)
    let rest = [...word]
    for (; rest.length > w; rest = rest.slice(w)) lines.push(rest.slice(0, w).join(''))
    line = rest.join('')
  }
  return [...lines, line]
}

export const KEEP = ' '                           // a space no line breaks at: wrapSegs draws it as a space

// Runs of text on as many lines of `w` as they need, each word in its own colour and weight: broken between words,
// never before a unit or a dot ("56 %", "18 h", "56 % ·" stay whole) nor at KEEP, a word longer than a line broken in it
export function wrapSegs(segs: TextSeg[], w: number): TextSeg[][] {
  const style = ({ t: _, ...rest }: TextSeg) => rest
  const words: TextSeg[][] = []
  let word: TextSeg[] = []
  const end = () => {
    if (!word.length) return
    const prev = words.at(-1)
    const t = word.map((s) => s.t).join('')
    if (prev && /^(%|·|h|min)[,.]?$/.test(t)) prev.push({ ...style(prev.at(-1)!), t: ' ' }, ...word)
    else words.push(word)
    word = []
  }
  for (const s of segs) {
    s.t.split(/( +)/).forEach((part) => (/^ +$/.test(part) ? end() : part && word.push({ ...style(s), t: part })))
  }
  end()
  const lines: TextSeg[][] = [[]]
  for (let x of words) {
    for (;;) {
      const line = lines.at(-1)!
      const room = w - segsWidth(line) - (line.length ? 1 : 0)
      if (segsWidth(x) <= room) {
        line.push(...(line.length ? [{ ...style(line.at(-1) as TextSeg), t: ' ' }] : []), ...x)
        break
      }
      if (line.length) {
        lines.push([])
        continue
      }
      line.push(...colsOf(x, 0, w))                     // a word longer than the line: as much as fits, the rest under it
      x = colsOf(x, w, Infinity)
      lines.push([])
    }
  }
  return lines.map((l) => merged(l).map((s) => ({ ...s, t: s.t.split(KEEP).join(' ') }))).filter((l, i) => l.length || i === 0)
}

// The runs' columns `from` up to `to`
function colsOf(segs: TextSeg[], from: number, to: number): TextSeg[] {
  let at = 0
  return segs.flatMap((s) => {
    const chars = [...s.t]
    const part = chars.slice(Math.max(0, from - at), Math.max(0, to - at)).join('')
    at += chars.length
    return part ? [{ ...s, t: part }] : []
  })
}

// Neighbouring runs of the same look as one
function merged(segs: TextSeg[]): TextSeg[] {
  const same = (a: TextSeg, b: TextSeg) => a.c === b.c && a.b === b.b && a.d === b.d && a.bg === b.bg && a.href === b.href
  return segs.reduce<TextSeg[]>((out, s) => {
    const last = out.at(-1)
    if (last && same(last, s)) out[out.length - 1] = { ...last, t: last.t + s.t }
    else out.push({ ...s })
    return out
  }, [])
}

// Spans as pr-watch says them: min, h, d, then w (never months)
export function span(minutes: number) {
  if (minutes < 60) return minutes + ' min'
  if (minutes < 1440) return Math.round(minutes / 60) + ' h'
  if (minutes < 10080) return Math.round(minutes / 1440) + ' d'
  return Math.round(minutes / 10080) + ' w'
}

export const plural = (n: number, word: string) => n + ' ' + word + (n === 1 ? '' : 's')
export const shortTest = (test: string) => test.split('.').pop() || test

const EIGHTHS = ['', '▏', '▎', '▍', '▌', '▋', '▊', '▉']

// A bar of `cells` columns in plain characters, for the status line: full blocks, one eighth block, then a track
export function plainBar(fraction: number, cells: number) {
  const eighths = Math.round(Math.max(0, Math.min(1, fraction)) * cells * 8)
  const fill = '█'.repeat(Math.floor(eighths / 8)) + EIGHTHS[eighths % 8]
  return fill + '─'.repeat(Math.max(0, cells - width(fill)))
}
