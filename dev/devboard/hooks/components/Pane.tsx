// The pane: the board with room around it (two columns each side, a line above and below), the background's hit layer
// under it (it hears the margins), and an empty box at each row, where the scroll keys bring the window (input.ts).
// `offset`: the pane's own scroll; each hit layer starts at its block's first row in view (scrolled.ts). An open
// dropdown's list (`list`) is drawn last, over the board and every hit layer, so it takes its own clicks: under its
// face, or over it near the window's bottom (`bodyRows`: the window's rows; dropdown.ts)
import type { RenderElement } from 'claude-code'
import { listAt, type OpenList } from '../dropdown.ts'
import { asNode, height, type Node } from '../layout.ts'
import { drawing } from '../ui/context.ts'
import { DropdownList } from '../ui/Dropdown.tsx'
import { HitLayer } from '../ui/layers.tsx'
import { layerTop, scrolled } from '../ui/scrolled.ts'

export const PAD = { x: 2, y: 1 }

// The pane's rows: the board's and its room above and below
export const paneRows = (board: Node) => height(board) + 2 * PAD.y

type PaneProps = { board: RenderElement; width: number; offset?: number; list?: OpenList | null; bodyRows?: number }

export function Pane({ board, width, offset = 0, list = null, bodyRows = 40 }: PaneProps) {
  const { Box } = drawing().el
  const rows = paneRows(asNode(board))
  const at = list && listAt(asNode(board), width - 2 * PAD.x, list.id, { rows: list.options.length, width: list.width },
    { offset, rows: bodyRows, pad: PAD.y })
  return (
    <Box key="root" flexDirection="column" width={width}>
      <HitLayer key="bg-root" top={layerTop(offset, 0, rows)} />
      {Array.from({ length: rows }, (_, i) => <Box key={'row-' + i} position="absolute" top={i} left={0} width={0} height={1} />)}
      <Box key="pad" flexDirection="column" marginX={PAD.x} marginY={PAD.y}>
        {scrolled(asNode(board), offset - PAD.y) as RenderElement}
        {list && at ? <Box key="dropdown" position="absolute" top={at.top} left={at.left}><DropdownList list={list} /></Box> : null}
      </Box>
    </Box>
  )
}
