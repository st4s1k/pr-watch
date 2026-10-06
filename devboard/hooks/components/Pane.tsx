// The pane: the board with room around it (two columns each side, a line above and below), the background's hit layer
// under it (it hears the margins), and an empty box at each row, where the scroll keys bring the window (input.ts)
import type { RenderElement } from 'claude-code'
import { asNode, height, type Node } from '../layout.ts'
import { drawing } from '../ui/context.ts'
import { HitLayer } from '../ui/layers.tsx'

export const PAD = { x: 2, y: 1 }

// The pane's rows: the board's and its room above and below
export const paneRows = (board: Node) => height(board) + 2 * PAD.y

export function Pane({ board, width }: { board: RenderElement; width: number }) {
  const { Box } = drawing().el
  return (
    <Box key="root" flexDirection="column" width={width}>
      <HitLayer key="bg-root" />
      {Array.from({ length: paneRows(asNode(board)) }, (_, i) => <Box key={'row-' + i} position="absolute" top={i} left={0} width={0} height={1} />)}
      <Box key="pad" flexDirection="column" marginX={PAD.x} marginY={PAD.y}>{board}</Box>
    </Box>
  )
}
