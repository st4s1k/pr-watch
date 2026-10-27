// The board as last laid out, kept while what it is drawn from stays the same: a redraw that only scrolled the pane
// cuts a new window from it (components/Pane.tsx, ui/scrolled.ts) and does not draw <Board> again (the maintainer,
// 2026-10-12: "why is scrolling jagged": 13 ms a scroll step laid out again, 5.4 ms with it kept). Any change in what
// it is drawn from lays it out again, the 4 a second redraws of a pulsing border too (their motion frame). Pure, no $.
import type { RenderElement } from 'claude-code'
import type { BoardData } from './model.ts'
import type { OpenList } from './dropdown.ts'
import { drawnRows } from './fit.ts'
import { asNode } from './layout.ts'
import { board, look, view } from './state.ts'
import { drawn as shown, type Drawing, type Moving } from './ui/context.ts'

// One laying out: the board, the open dropdown's list as its face drew it, and what moves and pulses in it
export type Laid = { board: RenderElement; list: OpenList | null; moving: Moving[]; pulsing: boolean }

// What the board is drawn from: the read (the same object until the next read or a press puts a new one) and the rest
// as one JSON string
type Key = { data: BoardData | null; rest: string }

let kept: { key: Key; laid: Laid } | null = null

// The key now, for a board `width` wide drawn with `d`: the read and why it failed, the width, what its buttons opened,
// the cards folded, each list's first row, the list selected, the picks, the pause here and the cut line under the pointer, the Usage
// card's chart and the day open or under the pointer, the open dropdown, the notifications kept, the version just updated to, the surface, the theme and the
// motion frame
const keyNow = (width: number, d: Drawing): Key => ({
  data: board.data,
  rest: JSON.stringify([board.problem, width, view.toggles, view.folds, view.tops, view.selected, view.picks, view.previews, view.hovers, view.asks, view.line, view.chart, view.day, view.dayHover,
    d.dropdowns?.open ?? null, board.notes, board.updated?.version ?? null, look.surface, d.terminal, d.pictures ?? false, d.blocks ?? false,
    d.moves, look.theme, d.frame]),
})

// The board `width` wide: the one kept when the key is the same, else laid out again with `d` (`layOut` draws it) and
// kept, with where a wheel tick lands and the rows each list showed (state.ts's view). What moves is what it draws: a
// folded card makes its parts, never draws them
export function laidFor(width: number, d: Drawing, layOut: () => RenderElement): Laid {
  const key = keyNow(width, d)
  if (kept && kept.key.data === key.data && kept.key.rest === key.rest) return kept.laid
  const drawn = layOut()
  const tree = asNode(drawn)
  const laid = { board: drawn, list: d.dropdowns?.list ?? null, moving: shown(d.moving, tree), pulsing: d.pulsing }
  kept = { key, laid }
  view.laid = tree
  view.laidCols = width
  view.rows = drawnRows(view.laid)
  return laid
}

// The board opens: laid out afresh
export function forgetLaid() {
  kept = null
}
