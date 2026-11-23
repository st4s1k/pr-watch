// The pane: the board's cards with room around them (two columns each side, a line above and below, a line between
// cards), and the loose rows (the buttons) in line with the cards' text. Every card, row, gap and margin has a hit layer
// over it (ui/HitLayer.tsx): a click anywhere off the selected card lets it go (scroll.ts), as on devboard. A layer
// under the others hears nothing in the pane, so the gaps and margins are boxes of their own. And an empty box at each
// row, where the scroll keys bring the window while a hit layer holds the keyboard.
import { height, hiddenRows } from '../lines.ts'
import type { BoardNode } from '../rows/text.ts'
import { cardWidth, EDGE_X, EDGE_Y } from '../rows/text.ts'
import { drawing } from '../ui/context.ts'
import { HitLayer, LayeredLine } from '../ui/HitLayer.tsx'
import { Card } from './Card.tsx'

// Room that hears a click: a gap or a margin
function Room({ key, width, height: rows }: { key: string; width?: number; height?: number }) {
  const { Box } = drawing().el
  return <Box key={'room-' + key} {...(width ? { width } : {})} {...(rows ? { height: rows } : {})}><HitLayer key={key} /></Box>
}

export function Pane({ nodes, cols, offset = 0 }: { nodes: BoardNode[]; cols: number; offset?: number }) {
  const { Box } = drawing().el
  return (
    <Box key="root" flexDirection="column" width={cols}>
      {Array.from({ length: height(nodes) }, (_, i) => <Box key={'row-' + i} position="absolute" top={i} left={0} width={0} height={1} />)}
      <Room key="top" height={EDGE_Y} />
      <Box key="middle" flexDirection="row">
        <Room key="left" width={EDGE_X} />
        <Box key="board" flexDirection="column" width={cols - 2 * EDGE_X}>
          {nodes.flatMap((n, i) => [...(i ? [<Room key={'gap-' + i} height={1} />] : []),
            n.k === 'card' ? <Card card={n} cols={cols} hidden={hiddenRows(nodes, i, offset)} /> : <LayeredLine row={n} width={cardWidth(cols)} />])}
        </Box>
        <Room key="right" width={EDGE_X} />
      </Box>
      <Room key="bottom" height={EDGE_Y} />
    </Box>
  )
}
