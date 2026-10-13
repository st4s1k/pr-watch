// A click on a card's heading line folds the card to that line, another opens it (the maintainer, 2026-10-09: "I don't
// want show/hide I want to be able to click the header of any card and collapse it"). The heading is the card's top
// border and its first row, the one with the ▾ or ▸ (rows/text.ts); a button on it takes its own click first. The
// click reaches scroll.ts, with every hit layer's; it folds or opens the card and keeps which cards are folded in
// $.store, for every session and past a reload. Here: what a click does, and the folds read back at session start.
import type { On } from 'claude-code'
import { hiddenRows } from './lines.ts'
import { folds, type BoardNode } from './rows/text.ts'
import { board } from './state.ts'

export const FOLD_KEY = 'fold'

// What a click on the layer `hit-<key>` at row `y` does: the card folded (false) or opened (true), or null when it is
// not on a heading that folds. `y` counts from the layer's top, which starts under the rows scrolled away above the
// pane's window (`offset` its first row; ui/HitLayer.tsx). Pure.
export function headClick(nodes: BoardNode[], layer: string, y: number, offset: number): { key: string; open: boolean } | null {
  const i = nodes.findIndex((n) => n.k === 'card' && 'hit-' + n.key === layer)
  const n = nodes[i]
  if (!n || n.k !== 'card' || y + hiddenRows(nodes, i, offset) > 1) return null
  const open = folds(n.rows[0])
  return open === null ? null : { key: n.key, open: !open }
}

export function registerFold(on: On) {
  on('session.start', { isInteractive: true }, async ($, e, next) => {
    try {
      const saved = await $.store.get(FOLD_KEY)
      if (saved && typeof saved === 'object') board.fold = saved as Record<string, boolean>
    } catch {
      // none kept yet
    }
    return next(e)
  })
}
