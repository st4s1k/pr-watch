// A text on as many lines as it needs, after its lead (the time, a dot): the next lines start under the text, not
// under the lead; every line the same width, so the text stands in one column; the buttons on its first line
import { buttonsWidth, segsWidth, wrap, type Seg, type TextSeg } from '../text.ts'
import { drawing } from './context.ts'
import { Line, type Press } from './Line.tsx'

type WrappedProps = { key: string; width: number; lead: Seg[]; text: TextSeg; buttons?: Press[] }

export function Wrapped({ key, width, lead, text, buttons = [] }: WrappedProps) {
  const { Box } = drawing().el
  const indent = segsWidth(lead)
  const lines = wrap(text.t, width - indent - buttonsWidth(buttons.map((b) => b.label)))
  return (
    <Box key={key} flexDirection="column">
      {lines.map((t, i) => <Line key={key + '-' + i} width={width} segs={[...(i ? [{ t: ' '.repeat(indent) }] : lead), { ...text, t }]}
        buttons={i ? [] : buttons} />)}
    </Box>
  )
}
