// devboard's text tools: widths, cuts, bars, spans. Pure functions, no $.
// A segment is { t, c?, b?, d?, spin? }: its text, a theme colour key (success, warning, error, suggestion), bold,
// dim, or a spinner cell (one column, drawn by register.js). A row is { key, segs, right?, buttons? }.

export const width = (s) => [...s].length                  // every character the board uses is one column wide

export function cut(s, n) {
  if (n <= 0) return ''
  const chars = [...s]
  return chars.length <= n ? s : chars.slice(0, n - 1).join('') + '…'
}

export const pad = (s, n) => s + ' '.repeat(Math.max(0, n - width(s)))
export const padStart = (s, n) => ' '.repeat(Math.max(0, n - width(s))) + s
const painted = (s) => s.spin || s.paint || s.client       // a Raster in a line (a spinner, a dot, a small bar), or a Client
const segWidth = (s) => (painted(s) ? s.columns || 1 : width(s.t))
export const segsWidth = (segs) => segs.reduce((n, s) => n + segWidth(s), 0)
export const buttonsWidth = (buttons) => (buttons || []).reduce((n, b) => n + width(b.label) + 5, 0)   // "[ Show ]", a gap

// Cuts a row's segments to n columns: the segment that does not fit ends with …, the rest go
export function fitSegs(segs, n) {
  const out = []
  let left = n
  for (const s of segs) {
    const w = segWidth(s)
    if (w <= left) {
      out.push(s)
      left -= w
      continue
    }
    if (!painted(s) && left > 0) out.push({ ...s, t: cut(s.t, left) })
    break
  }
  return out
}

// One line of `w` columns: its segments cut to fit, the buttons keep their room, a right part pushed to the edge
export function line(key, w, segs, more = {}) {
  const room = w - buttonsWidth(more.buttons)
  if (!more.right) return { k: 'line', key, w, segs: fitSegs(segs, room), buttons: more.buttons }
  const rightW = segsWidth(more.right)
  const left = fitSegs(segs, Math.max(0, room - rightW - 2))
  const gap = Math.max(1, room - segsWidth(left) - rightW)
  return { k: 'line', key, w, segs: fitSegs([...left, { t: ' '.repeat(gap) }, ...more.right], room), buttons: more.buttons }
}

// Parts joined with " · " on up to `max` lines of `w`: whole parts per line, the last line cut with …
// (a part longer than a line breaks between its words)
export function pack(parts, w, max = 2) {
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

// Spans as pr-watch says them: s, min, h, d, then w (never months)
export function span(minutes) {
  if (minutes < 60) return minutes + ' min'
  if (minutes < 1440) return Math.round(minutes / 60) + ' h'
  if (minutes < 10080) return Math.round(minutes / 1440) + ' d'
  return Math.round(minutes / 10080) + ' w'
}

const EIGHTHS = ['', '▏', '▎', '▍', '▌', '▋', '▊', '▉']
export const CAP = 0.95                                    // a bar is never full before its step ends

// A bar of `cells` columns: full blocks and one eighth block in `color`, then a dim track. With `pace` (0..1), the
// track up to that point is shaded ░: what the calendar allows and is not used yet
export function bar(fraction, cells, color, pace) {
  const f = Math.max(0, Math.min(1, fraction))
  const eighths = Math.round(f * cells * 8)
  const full = Math.floor(eighths / 8)
  const chars = [...('█'.repeat(full) + EIGHTHS[eighths % 8])].map((ch) => ({ ch, fill: true }))
  const shaded = pace == null ? 0 : Math.round(Math.max(0, Math.min(1, pace)) * cells)
  while (chars.length < cells) chars.push({ ch: chars.length < shaded ? '░' : '─', fill: false })
  const segs = []
  for (const x of chars) {
    const style = x.fill ? { c: color } : { d: true }
    const last = segs[segs.length - 1]
    if (last && last.c === style.c && last.d === style.d) last.t += x.ch
    else segs.push({ t: x.ch, ...style })
  }
  return segs
}

// The same bar in plain characters, for the status line (it takes no colour)
export function plainBar(fraction, cells) {
  return bar(fraction, cells).map((s) => s.t).join('')
}

// How far a running step is: its time over the expected time, capped; null when nothing is expected
export function progress(seconds, expectedSeconds) {
  if (!expectedSeconds) return null
  return Math.min(CAP, seconds / expectedSeconds)
}
