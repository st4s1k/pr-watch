// Where a node of the board sits, in rows and columns from the board's top left corner, as register.js draws it:
// a line, a paint and a gap are one row, a card adds its border's two rows and indents two columns (border and
// padding), a col stacks, a row puts its children side by side with its gap. Pure functions, no $.
import { QUEUE_ROWS, clampTop } from './lists.js'

export function height(n) {
  const kids = (n.children || []).map(height)
  if (n.k === 'card') return 2 + kids.reduce((a, b) => a + b, 0)
  if (n.k === 'col') return kids.reduce((a, b) => a + b, 0)
  if (n.k === 'row') return Math.max(0, ...kids)
  return 1
}

export function place(n, key, top = 0, left = 0) {
  if (n.key === key) return { top, left, height: height(n), width: n.width || 0 }
  let y = n.k === 'card' ? top + 1 : top
  let x = n.k === 'card' ? left + 2 : left
  for (const c of n.children || []) {
    const found = place(c, key, y, x)
    if (found) return found
    if (n.k === 'row') x += (c.width || 0) + (n.gap || 0)
    else y += height(c)
  }
  return null
}

export const STEP_MS = 90                           // a list moves at most a row this often: a wheel step is a row

// A wheel tick in the pane: over a list that scrolls (Next up, Bugs), { key, to } with its new first row, a row a step
// whatever the tick's size, and no faster than one every STEP_MS (`now`, `last`: the time now and of the last move);
// at its top or bottom `to` stays where it is and the tick is still the list's, so the pane does not scroll. Null
// anywhere else, or over a list short enough to show whole: the pane scrolls as usual. `pointer` is the pane body's
// cell, `offset` the pane's own scroll when it was drawn, `pad` the padding around the board, `lists` {key: length}.
export function wheel(board, pointer, offset, pad, lists, tops, by, now = 0, last = -Infinity) {
  if (!pointer) return null
  const row = offset + pointer.row - pad.y
  const col = pointer.column - pad.x
  for (const key of Object.keys(lists)) {
    const box = place(board, key)
    if (!box || row < box.top || row >= box.top + box.height || col < box.left || col >= box.left + box.width) continue
    if (lists[key] <= QUEUE_ROWS) return null
    const top = clampTop(tops[key] || 0, lists[key])
    return { key, to: now - last < STEP_MS || !by ? top : clampTop(top + Math.sign(by), lists[key]) }
  }
  return null
}
