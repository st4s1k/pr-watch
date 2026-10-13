// A line of the board: its segments fitted to its width (cut with …, never wrapped), a right part pushed to the
// edge, its buttons at the end. On the board, the buttons are lifted over the line's hit layer (layers.tsx). A `link`
// is a plain Button right after the segments: its label reads as part of the line, cut to the room left, and the
// pointer lights it (a runner's name in Sessions opens its session: the maintainer, 2026-10-13, "I need visual feedback
// on hover")
import { buttonsWidth, fitLine, segsWidth, width as columns, type Seg } from '../text.ts'
import { drawing } from './context.ts'
import { Segment } from './Segment.tsx'

// A button; `plain`: its label alone, dim at rest and lit under the pointer, `scope` the hover group it lights (a queue's
// ‖ shows its pause line over the row: QueueList.tsx)
export type Press = { key: string; label: string; onPress: () => unknown; plain?: boolean; scope?: string }
export type LineProps = { key: string; width: number; segs: Seg[]; right?: Seg[]; buttons?: Press[]; link?: Press }

// A Press drawn: plain ones dim, lit under the pointer, in their hover group
function button(b: Press) {
  const { Button } = drawing().el
  return b.plain ? <Button key={b.key} label={b.label} onPress={b.onPress} plain dimColor hover={b.scope ? { scope: b.scope } : undefined} />
    : <Button key={b.key} label={b.label} onPress={b.onPress} />
}

export function Line({ key, width, segs, right, buttons = [], link }: LineProps) {
  const { Box, Button } = drawing().el
  if (link) {                                 // fixed widths, as fitLine's: a growing Box would put the lifted buttons off by one
    const avail = width - buttonsWidth(buttons)
    const rightW = right ? segsWidth(right) : 0
    const label = fitLine([{ t: link.label }], Math.max(1, avail - segsWidth(segs) - (right ? rightW + 1 : 0)))
      .map((s) => ('t' in s ? s.t : '')).join('')
    const gap = Math.max(right ? 1 : 0, avail - segsWidth(segs) - columns(label) - rightW)
    return (
      <Box key={key} flexDirection="row" columnGap={buttons.length ? 1 : 0}>
        <Box key="t" flexDirection="row" flexGrow={1} flexShrink={1}>
          {segs.map((seg) => <Segment seg={seg} />)}
          <Button key={link.key} label={label} plain onPress={link.onPress} />
          {[{ t: ' '.repeat(gap) }, ...(right || [])].map((seg) => <Segment seg={seg} />)}
        </Box>
        {buttons.map(button)}
      </Box>
    )
  }
  const fitted = fitLine(segs, width, right, buttons)
  return (
    <Box key={key} flexDirection="row" columnGap={buttons.length ? 1 : 0}>
      <Box key="t" flexDirection="row" flexGrow={1} flexShrink={1}>{fitted.map((seg) => <Segment seg={seg} />)}</Box>
      {buttons.map(button)}
    </Box>
  )
}

// An empty line
export function Gap({ key }: { key: string }) {
  const { Box } = drawing().el
  return <Box key={key} height={1} />
}
