// Where each element of the board sits, as the terminal lays it out: rows and columns from the tree's top left
// corner. A Text, a Button and a Client in a line are a row; a Raster its rows; a bordered Box adds its border's two
// rows and indents by its border and padding; a column stacks; a row puts its children side by side with its gap,
// the one that grows taking what is left. Heights are natural (before a card grows to end level with its
// neighbour), as the wheel and the row markers count them. Absolute boxes (hit layers, what lies over them) take no
// room. Pure, no $.
import type { RenderElement } from 'claude-code'
import { clampTop, type Lengths, type ListKey } from './lists.ts'
import { width as textWidth } from './text.ts'

type Props = Record<string, unknown>
export type Node = { type: string; props?: Props; children?: (Node | string)[] }
export type Placed = { node: Node; top: number; left: number; width: number; height: number }

export const asNode = (e: RenderElement | Node) => e as Node
const num = (v: unknown, or = 0) => (typeof v === 'number' ? v : or)
const keyOf = (n: Node) => n.props?.key
export const inFlow = (n: Node) => (n.children || []).filter((c): c is Node => typeof c !== 'string' && c.props?.position !== 'absolute')
export const frame = (n: Node) => (n.props?.borderStyle ? { y: 1, x: 1 + num(n.props.paddingX) } : { y: 0, x: 0 })
export const isRow = (n: Node) => n.props?.flexDirection === 'row'

export function height(n: Node): number {
  if (n.type === 'Raster') return num(n.props?.rows, 1)
  if (n.type !== 'Box') return 1
  if (typeof n.props?.height === 'number') return n.props.height
  const kids = inFlow(n).map(height)
  return (isRow(n) ? Math.max(0, ...kids) : kids.reduce((a, b) => a + b, 0)) + 2 * frame(n).y
}

// What a Select draws while shut, as the terminal draws it: "effort: default (xhigh) ▾" (its label, the chosen
// option's label, else its value; seen on Claude Code 2.1.292)
export function selectFace(n: Node) {
  const options = (n.props?.options || []) as { value: string; label?: string }[]
  const on = options.find((o) => o.value === n.props?.value) || options[0]
  return (n.props?.label ? n.props.label + ': ' : '') + (on ? on.label ?? on.value : '') + ' ▾'
}

// The words an element holds, those inside it too (a Text's Link)
export const textOf = (n: Node): string => (n.children || []).map((c) => (typeof c === 'string' ? c : textOf(c))).join('')

// How wide an element is when nothing stretches it
export function natural(n: Node): number {
  if (typeof n.props?.width === 'number') return n.props.width
  if (n.type === 'Text') return textWidth(textOf(n))
  if (n.type === 'Raster') return num(n.props?.columns)
  if (n.type === 'Button') return textWidth(String(n.props?.label || '')) + 4
  if (n.type === 'Select') return textWidth(selectFace(n))
  if (n.type !== 'Box') return 0
  const kids = inFlow(n).map(natural)
  const gaps = isRow(n) ? num(n.props?.columnGap) * Math.max(0, kids.length - 1) : 0
  return (isRow(n) ? kids.reduce((a, b) => a + b, 0) + gaps : Math.max(0, ...kids)) + 2 * frame(n).x
}

// The widths of a row's children in `room`: each its own, the one that grows what is left
function rowWidths(kids: Node[], room: number, gap: number) {
  const fixed = kids.map((k) => (num(k.props?.flexGrow) ? null : natural(k)))
  const rest = room - fixed.reduce((a: number, b) => a + (b ?? 0), 0) - gap * Math.max(0, kids.length - 1)
  return fixed.map((w) => w ?? Math.max(0, rest))
}

// Every element in flow with where it sits, `width` being the room the tree has
export function placeAll(n: Node, width: number, top = 0, left = 0, out: Placed[] = []): Placed[] {
  out.push({ node: n, top, left, width, height: height(n) })
  if (n.type !== 'Box') return out
  const f = frame(n)
  const inner = width - 2 * f.x
  const kids = inFlow(n)
  let y = top + f.y
  let x = left + f.x
  if (isRow(n)) {
    const gap = num(n.props?.columnGap)
    rowWidths(kids, inner, gap).forEach((w, i) => {
      placeAll(kids[i] as Node, w, y, x, out)
      x += w + gap
    })
  } else {
    for (const k of kids) {
      placeAll(k, num(k.props?.width, inner), y, x, out)
      y += height(k)
    }
  }
  return out
}

export const place = (n: Node, width: number, key: string) => placeAll(n, width).find((p) => keyOf(p.node) === key) || null

// The element keyed `key` in flow in the tree, else null
export function keyed(n: Node, key: string): Node | null {
  if (keyOf(n) === key) return n
  for (const k of inFlow(n)) {
    const found = keyed(k, key)
    if (found) return found
  }
  return null
}

export const STEP_MS = 90                           // a list moves at most a row this often: a wheel step is a row

// What a wheel tick or a scroll key does to the lists (Queue, Bugs, Tools, Released): only the list selected (a click in
// it) takes them. The wheel over it moves it a row a step, whatever the tick's size, no faster than one every STEP_MS
// (`now`, `last`: the time now and of the last move); the arrow keys (no pointer, `by` ±1) a row, the page keys
// (more) a page. At its top or bottom it keeps them, so the pane does not scroll. { key, to }: the list and its new
// first row; null: the pane scrolls as usual (nothing selected, the wheel elsewhere, a list short enough to show
// whole). `board` is the board as drawn and `cols` its width, `pointer` the pane body's cell, `offset` the pane's own
// scroll when it was drawn, `pad` the padding around the board, `tops` each list's first row.
export type Wheel = {
  board: Node; cols: number; pointer?: { row: number; column: number }; offset: number; pad: { x: number; y: number }
  lists: Lengths; tops: Partial<Record<ListKey, number>>; by: number; now?: number; last?: number; selected: ListKey | null
}
export function wheel({ board, cols, pointer, offset, pad, lists, tops, by, now = 0, last = -Infinity, selected }: Wheel) {
  const list = selected && lists[selected]
  if (!selected || !list || list.n <= list.rows) return null
  const top = clampTop(tops[selected] || 0, list.n, list.rows)
  const to = (step: number) => ({ key: selected, to: clampTop(top + step, list.n, list.rows) })
  if (!pointer) return to(Math.abs(by) > 1 ? Math.sign(by) * list.rows : Math.sign(by))
  const box = place(board, cols, selected)
  const row = offset + pointer.row - pad.y
  const col = pointer.column - pad.x
  if (!box || row < box.top || row >= box.top + box.height || col < box.left || col >= box.left + box.width) return null
  return now - last < STEP_MS || !by ? to(0) : to(Math.sign(by))
}

// The row the window goes to for a scroll key while no list holds the keys: up and down a row, PageUp and PageDown a
// window less a row, Home and End the ends; null when it stays (another key, or already there)
export function boardRow(key: string, offset: number, bodyRows: number, total: number) {
  const last = Math.max(0, total - bodyRows)
  const step = ({ up: -1, down: 1, pageup: -(bodyRows - 1), pagedown: bodyRows - 1 } as Record<string, number>)[key]
  const to = key === 'home' ? 0 : key === 'end' ? last : step != null ? Math.max(0, Math.min(last, offset + step)) : null
  return to === null || to === offset ? null : to
}
