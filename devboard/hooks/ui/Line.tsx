// A line of the board: its segments fitted to its width (cut with …, never wrapped), a right part pushed to the
// edge, its buttons at the end. On the board, the buttons are lifted over the line's hit layer (layers.tsx)
import { fitLine, type Seg } from '../text.ts'
import { drawing } from './context.ts'
import { Segment } from './Segment.tsx'

export type Press = { key: string; label: string; onPress: () => unknown }
export type LineProps = { key: string; width: number; segs: Seg[]; right?: Seg[]; buttons?: Press[] }

export function Line({ key, width, segs, right, buttons = [] }: LineProps) {
  const { Box, Button } = drawing().el
  const fitted = fitLine(segs, width, right, buttons.map((b) => b.label))
  return (
    <Box key={key} flexDirection="row" columnGap={buttons.length ? 1 : 0}>
      <Box key="t" flexDirection="row" flexGrow={1} flexShrink={1}>{fitted.map((seg) => <Segment seg={seg} />)}</Box>
      {buttons.map((b) => <Button key={b.key} label={b.label} onPress={b.onPress} />)}
    </Box>
  )
}

// An empty line
export function Gap({ key }: { key: string }) {
  const { Box } = drawing().el
  return <Box key={key} height={1} />
}
