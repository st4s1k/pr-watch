// A line of the board: its segments fitted to its width (cut with …, never wrapped), a right part pushed to the
// edge, its buttons at the end. On the board, the buttons are lifted over the line's hit layer (layers.tsx). A `link`
// is a plain Button right after the segments: its label reads as part of the line, cut to the room left, and the
// pointer lights it (a runner's name in Sessions opens its session: the maintainer, 2026-10-13, "I need visual feedback
// on hover")
import { buttonsWidth, fitLine, segsWidth, type Seg } from '../text.ts'
import { drawing } from './context.ts'
import { Segment } from './Segment.tsx'

export type Press = { key: string; label: string; onPress: () => unknown }
export type LineProps = { key: string; width: number; segs: Seg[]; right?: Seg[]; buttons?: Press[]; link?: Press }

export function Line({ key, width, segs, right, buttons = [], link }: LineProps) {
  const { Box, Button } = drawing().el
  if (link) {
    const room = Math.max(1, width - buttonsWidth(buttons.map((b) => b.label)) - segsWidth(segs) - (right ? segsWidth(right) + 1 : 0))
    const label = fitLine([{ t: link.label }], room).map((s) => ('t' in s ? s.t : '')).join('')
    return (
      <Box key={key} flexDirection="row" columnGap={buttons.length ? 1 : 0}>
        <Box key="t" flexDirection="row" flexGrow={1} flexShrink={1}>
          {segs.map((seg) => <Segment seg={seg} />)}
          <Button key={link.key} label={label} plain onPress={link.onPress} />
          <Box key="gap" flexGrow={1} />
          {(right || []).map((seg) => <Segment seg={seg} />)}
        </Box>
        {buttons.map((b) => <Button key={b.key} label={b.label} onPress={b.onPress} />)}
      </Box>
    )
  }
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
