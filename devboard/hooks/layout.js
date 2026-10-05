// Where a node of the board sits, in rows and columns from the board's top left corner, as register.js draws it:
// a line, a paint and a gap are one row, a card adds its border's two rows and indents two columns (border and
// padding), a col stacks, a row puts its children side by side with its gap. Pure functions, no $.
import { clampTop } from './lists.js'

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

// A wheel tick in the pane: the queue's new first row when the pointer is over the Next up card and the list can
// move that way, else null (the pane scrolls as usual). `pointer` is the pane body's cell, `offset` the pane's own
// scroll when it was drawn, `pad` the padding around the board.
export function queueScroll(board, pointer, offset, pad, top, by, total) {
  const box = place(board, 'next')
  if (!box || !pointer) return null
  const row = offset + pointer.row - pad.y
  const col = pointer.column - pad.x
  if (row < box.top || row >= box.top + box.height || col < box.left || col >= box.left + box.width) return null
  const to = clampTop(top + by, total)
  return to === clampTop(top, total) ? null : to
}
