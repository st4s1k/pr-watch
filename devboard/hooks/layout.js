// Where a node of the board sits, in rows and columns from the board's top left corner, as register.js draws it:
// a line and a gap are one row, a paint its rows (a thick bar two), a card adds its border's two rows and indents two
// columns (border and padding), a col stacks, a row puts its children side by side with its gap. Pure functions, no $.
import { clampTop } from './lists.js'

export function height(n) {
  const kids = (n.children || []).map(height)
  if (n.k === 'card') return 2 + kids.reduce((a, b) => a + b, 0)
  if (n.k === 'col') return kids.reduce((a, b) => a + b, 0)
  if (n.k === 'row') return Math.max(0, ...kids)
  return n.rows || 1                                     // a line, a gap; a paint as many rows as it draws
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

// What a wheel tick or a scroll key does to the lists (Next up, Bugs, Released): only the list selected (a click in
// it) takes them. The wheel over it moves it a row a step, whatever the tick's size, no faster than one every STEP_MS
// (`now`, `last`: the time now and of the last move); the arrow keys (no pointer, `by` ±1) a row, the page keys
// (more) a page. At its top or bottom it keeps them, so the pane does not scroll. { key, to }: the list and its new
// first row; null: the pane scrolls as usual (nothing selected, the wheel elsewhere, a list short enough to show
// whole). `pointer` is the pane body's cell, `offset` the pane's own scroll when it was drawn, `pad` the padding
// around the board, `lists` {key: {n, rows}}, `tops` each list's first row.
export function wheel(board, pointer, offset, pad, lists, tops, by, now = 0, last = -Infinity, selected = null) {
  const list = selected && lists[selected]
  if (!list || list.n <= list.rows) return null
  const top = clampTop(tops[selected] || 0, list.n, list.rows)
  const to = (step) => ({ key: selected, to: clampTop(top + step, list.n, list.rows) })
  if (!pointer) return to(Math.abs(by) > 1 ? Math.sign(by) * list.rows : Math.sign(by))
  const box = place(board, selected)
  const row = offset + pointer.row - pad.y
  const col = pointer.column - pad.x
  if (!box || row < box.top || row >= box.top + box.height || col < box.left || col >= box.left + box.width) return null
  return now - last < STEP_MS || !by ? to(0) : to(Math.sign(by))
}

// The row the window goes to for a scroll key while no list holds the keys: up and down a row, PageUp and PageDown a
// window less a row, Home and End the ends; null when it stays (another key, or already there)
export function boardRow(key, offset, bodyRows, total) {
  const last = Math.max(0, total - bodyRows)
  const step = { up: -1, down: 1, pageup: -(bodyRows - 1), pagedown: bodyRows - 1 }[key]
  const to = key === 'home' ? 0 : key === 'end' ? last : step != null ? Math.max(0, Math.min(last, offset + step)) : null
  return to === null || to === offset ? null : to
}
