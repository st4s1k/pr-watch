// A card: a round border, a space each side, its edge dim or in a tone (blue once its list is selected), or pulsing
// green (an In flight card whose runner works: steady green where nothing moves). Its inside is `width - 4` columns.
// A card with a `title` owns its title line and its fold (the maintainer, 2026-10-09: "click the header of any card and
// collapse it"; 2026-10-16: every card one Card): a dim ▾ (open) or ▸ (folded), its name in faint capitals, and its words
// after it: folded, its `status` (what the card holds: Errors "2 handled today", a queue "1 building · next: …"); open,
// its `openStatus` when it has one (a list's "62 waiting", "3 today": the maintainer, 2026-10-25: "these should always be
// in the title … they consume an extra line expanded"), and then its body does not say it again. Its buttons at the right end; the ones marked `openOnly` (▲ ▼, Clear done) go while it is folded.
// A `dropdown` (a list's rows pick) stays folded or not, between the words and the buttons. A card folded draws its
// title line alone. Which cards are folded is kept by the board's store (folds.ts)
import type { RenderChildren, RenderElement } from 'claude-code'
import { asNode, natural } from '../layout.ts'
import { folded } from '../folds.ts'
import type { Tone } from '../model.ts'
import { hex, mix } from '../palette.ts'
import { buttonsWidth, type Seg } from '../text.ts'
import { glow } from '../working.ts'
import { drawing } from './context.ts'
import { Line, type Press } from './Line.tsx'

export type Edge = 'dim' | 'pulse' | Tone
export type CardButton = Press & { openOnly?: boolean }
export type CardProps = {
  key: string; width: number; edge?: Edge; selected?: boolean; grow?: boolean; children?: RenderChildren
  title?: string; status?: Seg[]; openStatus?: Seg[]; buttons?: CardButton[]
  dropdown?: RenderElement           // between the title's words and its buttons
  titleLayer?: RenderElement         // a hit layer over the title's words (a click folds the card: layers.tsx)
}

export const inside = (width: number) => width - 4

// The pulsing edge at the drawing's frame, and the drawing told it pulses
function pulse() {
  const d = drawing()
  if (!d.moves) return { borderColor: 'success' }
  d.pulsing = true
  return { borderColor: hex(mix(d.palette.success, d.palette.successLo, glow(d.frame))) }
}

// The card keyed `card` is folded now, as a click on its title line left it
export const shut = (card: string) => folded(drawing().folds ?? {}, card)

// The title line, `iw` wide: the mark, the name, its status (folded or open), then the dropdown and the buttons. With a
// dropdown or a hit layer, the words lie in a column of their own, as wide as the room the rest leaves
function titleLine({ key, title = '', status = [], openStatus = [], buttons = [], dropdown, titleLayer }: CardProps, iw: number, fold: boolean) {
  const { Box, Button } = drawing().el
  const segs: Seg[] = [{ t: fold ? '▸ ' : '▾ ', d: true }, { t: title.toUpperCase(), d: true, b: true },
    ...((fold ? status : openStatus).length ? [{ t: '  ' }, ...(fold ? status : openStatus)] : [])]
  const shown = fold ? buttons.filter((b) => !b.openOnly) : buttons
  if (!dropdown && !titleLayer) return <Line key={key + '-h'} width={iw} segs={segs} buttons={shown} />
  const labels = buttonsWidth(shown.map((b) => b.label))
  const room = iw - (dropdown ? natural(asNode(dropdown)) + 1 : 0) - (shown.length ? (dropdown ? 1 : 0) + labels : 0)
  return (
    <Box key={key + '-head'} flexDirection="row" columnGap={1} width={iw}>
      <Box key={key + '-words'} flexDirection="column" width={room}>
        <Line key={key + '-h'} width={room} segs={segs} />
        {titleLayer}
      </Box>
      {dropdown}
      {dropdown && shown.length ? <Box key={key + '-gap'} width={0} /> : null}
      {shown.map((b) => <Button key={b.key} label={b.label} onPress={b.onPress} />)}
    </Box>
  )
}

export function Card(props: CardProps) {
  const { key, width, edge = 'dim', selected, grow, title, children } = props
  const { el, palette } = drawing()
  const border = selected ? { borderColor: hex(palette.blue) } : edge === 'dim' ? { borderDimColor: true } : edge === 'pulse' ? pulse()
    : { borderColor: edge }
  const fold = title != null && shut(key)
  return (
    <el.Box key={key} flexDirection="column" width={width} borderStyle="round" paddingX={1} flexGrow={grow ? 1 : undefined} {...border}>
      {title != null ? titleLine(props, inside(width), fold) : null}
      {fold ? null : children}
    </el.Box>
  )
}
