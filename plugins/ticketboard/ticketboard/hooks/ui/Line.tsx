// A row of the board: its segments side by side, lit up under the pointer when it is a `hover` row; an empty row is
// one blank line
import type { Row } from '../rows/text.ts'
import { drawing } from './context.ts'
import { Segment } from './Segment.tsx'

export function Line({ row }: { row: Pick<Row, 'key' | 'segs' | 'hover'> }) {
  const { Box, Text } = drawing().el
  return (
    <Box key={row.key} flexDirection="row" {...(row.hover ? { hover: { backgroundColor: 'subtle' as const } } : {})}>
      {row.segs.length ? row.segs.map((seg, i) => <Segment seg={seg} at={i} />) : <Text key="blank">{' '}</Text>}
    </Box>
  )
}
