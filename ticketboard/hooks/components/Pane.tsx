// The pane: the board's cards with room around them (two columns each side, a line above and below, a line between
// cards), and the loose rows (the buttons) in line with the cards' text
import type { BoardNode } from '../rows/text.ts'
import { EDGE_X, EDGE_Y } from '../rows/text.ts'
import { drawing } from '../ui/context.ts'
import { Line } from '../ui/Line.tsx'
import { Card } from './Card.tsx'

export function Pane({ nodes, cols }: { nodes: BoardNode[]; cols: number }) {
  const { Box } = drawing().el
  return (
    <Box flexDirection="column" paddingX={EDGE_X} paddingY={EDGE_Y} rowGap={1}>
      {nodes.map((n) => (n.k === 'card' ? <Card card={n} cols={cols} /> : <Line row={n} />))}
    </Box>
  )
}
