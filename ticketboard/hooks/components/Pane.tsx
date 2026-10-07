// The pane: the board's cards with room around them (two columns each side, a line above and below, a line between
// cards), and the loose rows (the buttons) in line with the cards' text. Every card and row has a hit layer over it,
// and the pane one under all (ui/HitLayer.tsx): a click anywhere off the selected card lets it go (scroll.ts), as on
// devboard. And an empty box at each row, where the scroll keys bring the window while a hit layer holds the keyboard
import { height } from '../lines.ts'
import type { BoardNode } from '../rows/text.ts'
import { EDGE_X, EDGE_Y } from '../rows/text.ts'
import { drawing } from '../ui/context.ts'
import { HitLayer, LayeredLine } from '../ui/HitLayer.tsx'
import { Card } from './Card.tsx'

export function Pane({ nodes, cols }: { nodes: BoardNode[]; cols: number }) {
  const { Box } = drawing().el
  return (
    <Box key="root" flexDirection="column" width={cols}>
      <HitLayer key="bg" />
      {Array.from({ length: height(nodes) }, (_, i) => <Box key={'row-' + i} position="absolute" top={i} left={0} width={0} height={1} />)}
      <Box key="board" flexDirection="column" marginX={EDGE_X} marginY={EDGE_Y} rowGap={1}>
        {nodes.map((n) => (n.k === 'card' ? <Card card={n} cols={cols} /> : <LayeredLine row={n} />))}
      </Box>
    </Box>
  )
}
