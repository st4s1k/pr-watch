// The pane: the board with room around it (two columns each side, a line above and below), the background's hit layer
// under it (it hears the margins), and an empty box at each row, where the scroll keys bring the window (input.ts).
// `offset`: the pane's own scroll; each hit layer starts at its block's first row in view (scrolled.ts)
import type { RenderElement } from 'claude-code'
import { asNode, height, type Node } from '../layout.ts'
import { drawing } from '../ui/context.ts'
import { HitLayer } from '../ui/layers.tsx'
import { layerTop, scrolled } from '../ui/scrolled.ts'

export const PAD = { x: 2, y: 1 }

// The pane's rows: the board's and its room above and below
export const paneRows = (board: Node) => height(board) + 2 * PAD.y

export function Pane({ board, width, offset = 0 }: { board: RenderElement; width: number; offset?: number }) {
  const { Box } = drawing().el
  const rows = paneRows(asNode(board))
  return (
    <Box key="root" flexDirection="column" width={width}>
      <HitLayer key="bg-root" top={layerTop(offset, 0, rows)} />
      {Array.from({ length: rows }, (_, i) => <Box key={'row-' + i} position="absolute" top={i} left={0} width={0} height={1} />)}
      <Box key="pad" flexDirection="column" marginX={PAD.x} marginY={PAD.y}>{scrolled(asNode(board), offset - PAD.y) as RenderElement}</Box>
    </Box>
  )
}
