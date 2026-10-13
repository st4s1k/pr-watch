// Clicks, as on devboard: plain boxes and text hear none, so every card and loose row has a hit layer laid over it (a
// Client, hit.tsx, that draws nothing), and the pane one under all of it. Each tells scroll.ts of a click and of the keys
// after it, by its key `hit-<key>`: a click on the Sessions card selects it, anywhere else lets it go. A card's or a
// row's buttons and boxes are drawn over its layer, where their room is, so they still take their own clicks.
import { blanked, segWidth, type Row } from '../rows/text.ts'
import { drawing } from './context.ts'
import { Line } from './Line.tsx'
import { Segment } from './Segment.tsx'

// `hidden` rows of it are scrolled away above the pane's window, and the layer starts under them: the engine shows a
// Client cut at the window's top with its whole height, so it reaches that many rows past its card and takes their
// clicks (the Stories card scrolled took Refresh's under it, 0.28.4)
export function HitLayer({ key, hidden = 0 }: { key: string; hidden?: number }) {
  const { Box, Client } = drawing().el
  return (
    <Box key={'hl-' + key} position="absolute" top={hidden} left={0} right={0} bottom={0}>
      <Client key={'hit-' + key} module="../hit.tsx" width="100%" height="100%" />
    </Box>
  )
}

// The buttons and boxes of `rows`, each over its room: the rows start `dy` rows down and `dx` columns in
export function lifted(rows: Row[], dx: number, dy: number) {
  const { Box } = drawing().el
  return rows.flatMap((row, y) => {
    let x = 0
    return row.segs.flatMap((seg, i) => {
      const at = x
      x += segWidth(seg)
      if (!('btn' in seg) && !('input' in seg)) return []
      return [<Box key={'lift-' + ('btn' in seg ? seg.btn.key : seg.input.key)} position="absolute" top={dy + y} left={dx + at}>
        <Segment seg={seg} at={i} />
      </Box>]
    })
  })
}

// A loose row (the buttons under the cards), `width` wide, its hit layer over it, its buttons over that. Without a
// width the box has no room for the layer and the buttons lifted over it, and they hear no click (devboard's block())
export function LayeredLine({ row, width }: { row: Row; width: number }) {
  const { Box } = drawing().el
  return (
    <Box key={'w-' + row.key} flexDirection="column" width={width}>
      <Line row={blanked(row)} />
      <HitLayer key={row.key} />
      {lifted([row], 0, 0)}
    </Box>
  )
}
