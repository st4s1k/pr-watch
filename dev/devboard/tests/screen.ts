// A card as the terminal shows it, row by row: each Text, bar and picture where layout.ts places it, the buttons its
// block lifts over it put back (a dropdown's face plain), a Client blank (the gate's boxes draw themselves: the
// gatebox tests read them), its border left out, trailing spaces cut. A picture says "[chart]" on its first row.
import { frame, placeAll, textOf, type Node } from '../hooks/layout.ts'
import { colours, face, find, must, said } from './kit.tsx'

// A text the gate's rows wrap (BuildsMay.tsx), its lines joined again: the line keyed `key`, then `key`-1, -2, …
export function unwrapped(b: Node, key: string) {
  const lines = [must(b, key)]
  for (let i = 1, n = find(b, key + '-1'); n; n = find(b, key + '-' + ++i)) lines.push(n)
  return lines.map(said).join(' ')
}

export function cardRows(b: Node, key: string): string[] {
  const block = must(b, 'w-' + key)
  const card = must(block, key)
  const grid: string[][] = []
  const put = (top: number, left: number, s: string) => {
    const row = (grid[top] ||= [])
    ;[...s].forEach((ch, i) => (row[left + i] = ch))
  }
  const placed = placeAll(block, Number(block.props?.width))
  for (const p of placed) {
    if (p.node.type === 'Text') put(p.top, p.left, textOf(p.node))
    if (p.node.type === 'Raster') put(p.top, p.left, colours(String(p.node.props?.cells)).map((c) => c[0]).join(''))
    if (p.node.type === 'Image') put(p.top, p.left, '[chart]')
  }
  for (const p of placed) if (p.node.props?.key === 'week-pic') put(p.top, p.left, '[chart]')   // the week's picture sits in an absolute box of its own, over its Client's blank room
  for (const a of (block.children || []).filter((c): c is Node => typeof c !== 'string')) {
    const inner = (a.children || [])[0]
    if (a.props?.position === 'absolute' && typeof inner !== 'string' && inner?.type === 'Button') put(Number(a.props.top), Number(a.props.left), face(inner))
  }
  const at = placed.find((p) => p.node === card)!
  const [x, y] = [at.left + frame(card).x, at.top + frame(card).y]
  return Array.from({ length: at.height - 2 * frame(card).y }, (_, i) =>
    Array.from({ length: Math.max(0, (grid[y + i]?.length || 0) - x) }, (_, j) => grid[y + i]?.[x + j] ?? ' ').join('').trimEnd())
}
