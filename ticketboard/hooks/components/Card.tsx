// A card: a round dim border (blue while it is selected), a space of padding each side, its rows inside. What the rows
// say is decided in rows/, one file per card; this only draws them. A card that scrolls (Sessions) is drawn as
// devboard's lists are: its rows with each button and box left blank, a hit layer over all of it (hit.tsx), and over
// that each button and box where its room is, so they still take their own clicks.
import { blanked, CARD_PAD, cardWidth, segWidth, type CardNode, type Row } from '../rows/text.ts'
import { drawing } from '../ui/context.ts'
import { Line } from '../ui/Line.tsx'
import { Segment } from '../ui/Segment.tsx'

export function Card({ card, cols }: { card: CardNode; cols: number }) {
  const { Box, Client } = drawing().el
  const frame = (rows: Row[]) => (
    <Box key={card.key} flexDirection="column" width={cardWidth(cols)} borderStyle="round" paddingX={CARD_PAD}
      {...(card.selected ? { borderColor: 'permission' as const } : { borderDimColor: true })}>
      {rows.map((row) => <Line row={row} />)}
    </Box>
  )
  if (!card.hit) return frame(card.rows)
  const lifted = card.rows.flatMap((row, y) => {
    let x = 0
    return row.segs.flatMap((seg) => {
      const at = x
      x += segWidth(seg)
      return 'btn' in seg || 'input' in seg ? [{ seg, y, x: at }] : []
    })
  })
  return (
    <Box key={'w-' + card.key} flexDirection="column" width={cardWidth(cols)}>
      {frame(card.rows.map(blanked))}
      <Box key={'hl-' + card.key} position="absolute" top={0} left={0} right={0} bottom={0}>
        <Client key={'hit-' + card.key} module="../hit.tsx" width="100%" height="100%" />
      </Box>
      {lifted.map(({ seg, y, x }, i) => (
        <Box key={'lift-' + ('btn' in seg ? seg.btn.key : 'input' in seg ? seg.input.key : i)} position="absolute" top={1 + y} left={1 + CARD_PAD + x}>
          <Segment seg={seg} at={i} />
        </Box>
      ))}
    </Box>
  )
}
