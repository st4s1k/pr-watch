// Clicks: plain boxes and text hear none, so every card and line on the board has a hit layer laid over it (hit.tsx,
// a Client that draws nothing), and each column and row of the board one under it, for its margins: a click on a
// list selects it, anywhere else lets it go (input.ts). Buttons and the gate's box are drawn where they belong, in
// their line; a block on the board lifts them over its hit layer, to the room the line keeps for them, so they take
// their own clicks.
import type { RenderChildren, RenderElement } from 'claude-code'
import { asNode, placeAll, type Node } from '../layout.ts'
import { Card, type CardProps } from './Card.tsx'
import { drawing } from './context.ts'
import { Line, type LineProps } from './Line.tsx'
import { Words } from './Words.tsx'

// A Client over its parent, the whole of it
export function HitLayer({ key }: { key: string }) {
  const { Box, Client } = drawing().el
  return (
    <Box key={'hl-' + key} position="absolute" top={0} left={0} right={0} bottom={0}>
      <Client key={'hit-' + key} module="../hit.tsx" width="100%" height="100%" />
    </Box>
  )
}

const lifts = (n: Node) => n.type === 'Button' || n.type === 'Client'

// The same tree with each Button and Client in it swapped for blank room as wide
function emptied(n: Node): RenderElement {
  const { el } = drawing()
  if (n.type === 'Button') return <el.Box key={String(n.props?.key)} width={n.props?.label ? String(n.props.label).length + 4 : 4} />
  if (n.type === 'Client') return <Words seg={{ t: ' '.repeat(Number(n.props?.width) || 0) }} />
  const kids = n.children || []
  if (n.type !== 'Box' || !kids.some((k) => typeof k !== 'string' && holds(k))) return n as RenderElement
  return h(el.Box, { ...n.props }, ...kids.map((k) => (typeof k === 'string' ? k : emptied(k)))) as RenderElement
}
const holds = (n: Node): boolean => lifts(n) || (n.children || []).some((k) => typeof k !== 'string' && holds(k))

// A card or a line on the board, `width` wide: what it draws, its hit layer over it, and over that what takes its
// own clicks, each where its room is
function block(key: string, width: number, grow: boolean, content: RenderElement) {
  const { Box } = drawing().el
  const over = placeAll(asNode(content), width).filter((p) => lifts(p.node)).map((p) =>
    <Box key={(p.node.type === 'Button' ? 'tb-' : 'tg-') + String(p.node.props?.key)} position="absolute" top={p.top} left={p.left}>
      {p.node as RenderElement}
    </Box>)
  return (
    <Box key={'w-' + key} flexDirection="column" width={width} flexGrow={grow ? 1 : undefined}>
      {over.length ? emptied(asNode(content)) : content}
      <HitLayer key={key} />
      {over}
    </Box>
  )
}

// A card on the board: it grows to fill its block, and its block grows with `grow` (the last of a column ends level)
export function BoardCard({ children, ...card }: CardProps) {
  return block(card.key, card.width, !!card.grow, <Card {...card} grow>{children}</Card>)
}

export function BoardLine(props: LineProps) {
  return block(props.key, props.width, false, <Line {...props} />)
}

// A column or a row of the board, a hit layer under it
export function Stack({ key, width, children }: { key: string; width?: number; children?: RenderChildren }) {
  const { Box } = drawing().el
  return <Box key={key} flexDirection="column" width={width}><HitLayer key={'bg-' + key} />{children}</Box>
}

export function Beside({ key, gap, children }: { key: string; gap: number; children?: RenderChildren }) {
  const { Box } = drawing().el
  return <Box key={key} flexDirection="row" columnGap={gap}><HitLayer key={'bg-' + key} />{children}</Box>
}
