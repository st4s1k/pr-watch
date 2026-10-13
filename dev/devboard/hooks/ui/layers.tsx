// Clicks: plain boxes and text hear none, so every card and line on the board has a hit layer laid over it (hit.tsx,
// a Client that draws nothing), and each column and row of the board one under it, for its margins: a click on a
// list selects it, anywhere else lets it go (input.ts). Buttons and the gate's box are drawn where they belong, in
// their line; a block on the board lifts them over its hit layer, to the room the line keeps for them, so they take
// their own clicks. A list's card, the Dev tools' and the RUNNERS card are the exceptions: a list's title line, with
// its dropdown's face and its ▲ ▼, lies over no hit layer, as do the RUNNERS card's Pause and Stop and its SETTINGS
// card's dropdowns; the Dev tools and the RUNNERS card hold cards with layers of their own (EdgeCard). An open
// dropdown's list is drawn by the pane, over all of it (components/Pane.tsx). A card that folds draws its title line
// alone while folded (folds.ts): its `head`, apart from what it holds.
import type { RenderChildren, RenderElement } from 'claude-code'
import { asNode, inFlow, natural, placeAll, type Node } from '../layout.ts'
import { buttonsWidth } from '../text.ts'
import { Card, Eyebrow, shut, type CardProps } from './Card.tsx'
import { drawing } from './context.ts'
import { Line, type LineProps, type Press } from './Line.tsx'
import { Words } from './Words.tsx'

export const LAYER = 'hl-'           // a hit layer's Box key starts so (scrolled.ts finds them by it)

// A Client over its parent, the whole of it, or from `top` down (its rows above the window: scrolled.ts)
export function HitLayer({ key, top = 0 }: { key: string; top?: number }) {
  const { Box, Client } = drawing().el
  return (
    <Box key={LAYER + key} position="absolute" top={top} left={0} right={0} bottom={0}>
      <Client key={'hit-' + key} module="../hit.tsx" width="100%" height="100%" />
    </Box>
  )
}

const lifted = (n: Node) => n.type === 'Button' || n.type === 'Client'
const holdsLifted = (n: Node): boolean => lifted(n) || inFlow(n).some(holdsLifted)

// The same tree with each Button and Client in it swapped for blank room as wide
function emptied(n: Node): RenderElement {
  const { el } = drawing()
  if (n.type === 'Button') return <el.Box key={String(n.props?.key)} width={natural(n)} />
  if (n.type === 'Client') return <Words seg={{ t: ' '.repeat(natural(n)) }} />
  if (!holdsLifted(n)) return n as RenderElement
  return h(el.Box, { ...n.props }, ...(n.children || []).map((k) => (typeof k === 'string' ? k : emptied(k)))) as RenderElement
}

// A card or a line on the board, `width` wide: what it draws, its hit layer over it, and over that what takes its
// own clicks, each where its room is
function block(key: string, width: number, grow: boolean, content: RenderElement) {
  const { Box } = drawing().el
  const over = placeAll(asNode(content), width).filter((p) => lifted(p.node)).map((p) =>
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

// A card on the board: its title line `head` (folded, alone), then what it holds; it grows to fill its block, and its
// block grows with `grow` (the last of a column ends level)
export function BoardCard({ head, children, ...card }: CardProps & { head?: RenderElement }) {
  return block(card.key, card.width, !!card.grow, <Card {...card} grow>{head}{shut(card.key) ? null : children}</Card>)
}

// A card whose title line `head` lies over no hit layer of its own (a list's, the Dev tools'): the head lays one over
// its words ("<card>-title"), and one keyed "<card>-edge" lies under all of it, for its border and blank room. Folded,
// its head alone
export function EdgeCard({ head, children, ...card }: CardProps & { head: RenderElement }) {
  const { Box } = drawing().el
  return (
    <Box key={'w-' + card.key} flexDirection="column" width={card.width}>
      <HitLayer key={card.key + '-edge'} />
      <Card {...card}>{head}{shut(card.key) ? null : children}</Card>
    </Box>
  )
}

// An EdgeCard's title line, `width` wide: the card's name, a hit layer over it ("<card>-title": a click folds the
// card), its buttons at the right end, where they take their own clicks
export function EdgeHead({ card, title, width, buttons = [] }: { card: string; title: string; width: number; buttons?: Press[] }) {
  const { Box, Button } = drawing().el
  const room = width - buttonsWidth(buttons.map((b) => b.label))
  return (
    <Box key={card + '-head'} flexDirection="row" columnGap={1}>
      <Box key={card + '-words'} flexDirection="column" width={room}>
        <Eyebrow key={card + '-h'} width={room} title={title} fold={card} />
        <HitLayer key={card + '-title'} />
      </Box>
      {buttons.map((b) => <Button key={b.key} label={b.label} onPress={b.onPress} />)}
    </Box>
  )
}

// A list's card on the board (List.tsx: Queue, Bugs, Tools, Released, Done), as tall as what it shows: its title line
// `head` over no hit layer, so its buttons (the dropdown's face, ▲ ▼) take their own clicks where they are; a hit
// layer keyed as the card over its rows, or the list's own (`layer`: a queue's, queuehit.tsx)
export function ListCard({ head, layer, children, ...card }: CardProps & { head: RenderElement; layer?: RenderElement }) {
  const { Box } = drawing().el
  return (
    <EdgeCard {...card} head={head}>
      <Box key={card.key + '-rows'} flexDirection="column">{children}{layer ?? <HitLayer key={card.key} />}</Box>
    </EdgeCard>
  )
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
