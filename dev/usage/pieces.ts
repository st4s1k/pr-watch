// Auto (daily)'s line in pieces (the maintainer, 2026-10-20: "the slope should change from the present not the past as
// well", "but it redraws the line in the past as well"). Each recalculation, the day's start (the reset's hour) or the
// learned work day changing mid-day, starts a new piece from where the line stands then; the line before it never moves.
// The pieces of the week are kept in state/gate-pieces.json for the gate's next look and the dev board's charts:
//
//     {"week_reset": ISO, "start": ISO, "pieces": [{"at": ISO, "y0": % of the week, "per_sec": % a second, "day": the work day, %}]}
//
// Pure: load() reads that file's text and text() writes it; usage.ts reads and writes the file (tmp + replace: the gate
// and the board's run may write at once). Moments in microseconds (py.ts).
import { autoLine, dayStart, kept, type Line, lineFrom, ownAt, type Walk } from './budget.ts'
import { HOUR, isDict, isoformat, parseIso, pyMax, seconds } from './py.ts'

const SAME_RESET = HOUR                              // the same weekly reset, give or take its seconds

// A piece: its start (at) and the zone it is written in (null: this Mac's), the line's use there (y0), its slope
// (perSec), the work day it was made with, and the piece as the file has it (its other keys kept, in their order)
export type Piece = { at: number; zone: number | null; y0: number; perSec: number; day: number; raw: Record<string, unknown> }

export const piece = (at: number, zone: number | null, y0: number, perSec: number, day: number): Piece =>
  ({ at, zone, y0, perSec, day, raw: { at: null, y0, per_sec: perSec, day } })

// This week's pieces from the file's text (null: no file), [] when it has none, is not readable or is of another week
// or another start of its line (a refill: the builds' use starts again from it, so the pieces before it are not this
// line's)
export function load(text: string | null, reset: number, start: number): Piece[] {
  try {
    const data = JSON.parse(text ?? '')
    const [week, from] = [parseIso(data.week_reset, false), parseIso(data.start, false)]
    if (!week || !from || week.zone === null || from.zone === null) return []
    if (Math.abs(week.us - reset) >= SAME_RESET || Math.abs(from.us - start) >= SAME_RESET) return []
    if (!Array.isArray(data.pieces)) return []
    const pieces: Piece[] = []
    for (const p of data.pieces) {
      const at = isDict(p) ? parseIso(p.at, false) : null
      if (!isDict(p) || !at) return []
      pieces.push({ at: at.us, zone: at.zone, y0: Number(p.y0), perSec: Number(p.per_sec), day: Number(p.day), raw: p })
    }
    return pieces
  } catch {
    return []
  }
}

// Whether two lists of pieces are the same
export const same = (a: Piece[], b: Piece[]) => a.length === b.length && a.every((p, i) => {
  const q = b[i]!
  const rest = (r: Piece) => JSON.stringify({ ...r.raw, at: null, y0: r.y0, per_sec: r.perSec, day: r.day })
  return p.at === q.at && rest(p) === rest(q)
})

// The file's text for the pieces
export const text = (reset: number, start: number, pieces: Piece[]) => JSON.stringify({ week_reset: isoformat(reset),
  start: isoformat(start), pieces: pieces.map((p) => ({ ...p.raw, at: isoformat(p.at, p.zone ?? 'local') })) })

// The piece for the day that starts at `at`: from the builds' own use, the slope budget.ts autoLine gives
export function dayPiece(at: number, walk: Walk, weekWalk: Walk, reset: number, day: number, end?: number): Piece {
  const line = autoLine(day, walk, weekWalk, at, reset, end)
  return piece(at, null, line.y0, line.perSec, day)
}

// The piece's line at `at`
export const valueAt = (p: Piece, at: number) => lineFrom(p.at, p.y0, p.perSec, at)

// The next day's start after the day that holds `at`: 23 to 25 h on
const nextDay = (at: number, reset: number) => dayStart(dayStart(at, reset) + 36 * HOUR, reset)

// `saved` (load()) with what is new at `now`: a piece at each day's start missed since its last piece, then, when the
// learned work day `day` is not the last piece's, a piece at `now` from the line's value there, its slope what the week
// has left less the share kept over the time to the reset. `walk`: the builds' own course, `weekWalk`: the week's
export function update(saved: Piece[], walk: Walk, weekWalk: Walk, now: number, reset: number, day: number, end?: number): Piece[] {
  const pieces = [...saved]
  if (!pieces.length) pieces.push(dayPiece(dayStart(now, reset), walk, weekWalk, reset, day, end))
  for (;;) {
    const next = nextDay(pieces[pieces.length - 1]!.at, reset)
    if (next > now) break
    pieces.push(dayPiece(next, walk, weekWalk, reset, day, end))
  }
  const last = pieces[pieces.length - 1]!
  if (Math.abs(last.day - day) > 1e-9 && last.at < now) {
    const room = pyMax(0.0, 100 - ownAt(weekWalk, now) - kept({ mode: 'auto-daily' }, now, reset, day, end))
    const left = seconds(reset - now)
    pieces.push(piece(now, 0, valueAt(last, now), left > 0 ? room / left : 0.0, day))
  }
  return pieces
}

// A function from a moment to the line there: the last piece that began by then, a Line to the next piece or the next
// day's start; before the first piece, flat at its start
export function lineFor(pieces: Piece[], reset: number): (moment: number) => Line {
  return (moment) => {
    let i = -1
    pieces.forEach((p, n) => { if (p.at <= moment) i = n })
    if (i < 0) {
      const first = pieces[0]!
      return { at0: moment, y0: first.y0, perSec: 0.0, end: first.at, zone: 0 }
    }
    const p = pieces[i]!
    return { at0: p.at, y0: p.y0, perSec: p.perSec, end: pieces[i + 1]?.at ?? nextDay(p.at, reset), zone: p.zone }
  }
}
