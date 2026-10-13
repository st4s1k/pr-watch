// A card: a round dim border (blue while it is selected), a space of padding each side, its rows inside. What the rows
// say is decided in rows/, one file per card; this only draws them, as devboard's cards are drawn: the rows with each
// button and box left blank, a hit layer over all of it, and over that each button and box where its room is
// (ui/HitLayer.tsx), so a click anywhere on it is heard and the buttons still take their own.
import { blanked, CARD_PAD, cardWidth, type CardNode } from '../rows/text.ts'
import { drawing } from '../ui/context.ts'
import { HitLayer, lifted } from '../ui/HitLayer.tsx'
import { Line } from '../ui/Line.tsx'

export function Card({ card, cols, hidden = 0 }: { card: CardNode; cols: number; hidden?: number }) {
  const { Box } = drawing().el
  return (
    <Box key={'w-' + card.key} flexDirection="column" width={cardWidth(cols)}>
      <Box key={card.key} flexDirection="column" width={cardWidth(cols)} borderStyle="round" paddingX={CARD_PAD}
        {...(card.selected ? { borderColor: 'permission' as const } : { borderDimColor: true })}>
        {card.rows.map((row) => <Line row={blanked(row)} />)}
      </Box>
      <HitLayer key={card.key} hidden={hidden} />
      {lifted(card.rows, 1 + CARD_PAD, 1)}
    </Box>
  )
}
