// A card: a round dim border, a space of padding each side, its rows inside. What the rows say is decided in rows/,
// one file per card; this only draws them.
import { CARD_PAD, cardWidth, type CardNode } from '../rows/text.ts'
import { drawing } from '../ui/context.ts'
import { Line } from '../ui/Line.tsx'

export function Card({ card, cols }: { card: CardNode; cols: number }) {
  const { Box } = drawing().el
  return (
    <Box key={card.key} flexDirection="column" width={cardWidth(cols)} borderStyle="round" borderDimColor paddingX={CARD_PAD}>
      {card.rows.map((row) => <Line row={row} />)}
    </Box>
  )
}
