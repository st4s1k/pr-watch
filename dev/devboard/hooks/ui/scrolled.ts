// The pane scrolled down: the terminal lays a hit layer (layers.tsx) over a block partly scrolled out of view at its
// full height from the window's top, so it reaches past the block's bottom by the rows scrolled away and takes the
// hover and clicks of what lies below (the ticket board's session found it, 2026-10-09: their Refresh button under a
// scrolled card went dead). So each hit layer starts at its block's first row in view; unscrolled, nothing changes.
// The pane cuts each scroll's window from the board laid out (laid.ts keeps it), so the scroll is always the current one.
// Pure, no $.
import { frame, height, inFlow, isRow, type Node } from '../layout.ts'
import { LAYER } from './layers.tsx'

// Where a block's hit layer starts: the block's rows above the window (`offset` the first row in view, `top` and
// `rows` the block's own), 0 when it is all in view, all of them when it is all above
export const layerTop = (offset: number, top: number, rows: number) => Math.max(0, Math.min(rows, offset - top))

const isLayer = (c: Node | string): c is Node => typeof c !== 'string' && String(c.props?.key).startsWith(LAYER)
// The layer with its top set to `at`; one that holds its rows (rowhit.tsx, queuehit.tsx) is told how many are above the window
const moveLayer = (c: Node, at: number): Node => ({ ...c, props: { ...c.props, top: at },
  children: (c.children || []).map((k) => (typeof k === 'string' || !k.props?.props ? k : { ...k, props: { ...k.props, props: { ...(k.props.props as object), skip: at } } })) })
const grows = (n: Node) => (typeof n.props?.flexGrow === 'number' ? n.props.flexGrow : 0)

// The tree with each hit layer's top set for `offset`, its first row in view. `top` and `rows`: where the tree sits
// and how tall it is drawn: a row's children as tall as the row, a column's child that grows taking its spare rows
export function scrolled(n: Node, offset: number, top = 0, rows = height(n)): Node {
  if (n.type !== 'Box' || offset <= top) return n                      // all of it in view: its layers stay at 0
  const f = frame(n)
  const inner = rows - 2 * f.y
  const kids = inFlow(n)
  const spare = Math.max(0, inner - kids.reduce((a, k) => a + height(k), 0))
  const growth = kids.reduce((a, k) => a + grows(k), 0)
  const moved = new Map<Node, Node>()
  let y = top + f.y
  for (const k of kids) {
    const h = isRow(n) ? inner : height(k) + (growth ? (spare * grows(k)) / growth : 0)
    moved.set(k, scrolled(k, offset, y, h))
    if (!isRow(n)) y += h
  }
  const at = layerTop(offset, top, rows)
  const children = (n.children || []).map((c) =>
    (typeof c === 'string' ? c : isLayer(c) ? moveLayer(c, at) : moved.get(c) || c))
  return { ...n, children }
}
