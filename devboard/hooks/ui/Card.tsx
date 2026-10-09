// A card: a round border, a space each side, its edge dim or in a tone (blue once its list is selected), or pulsing
// green (an In flight card whose runner works: steady green where nothing moves). Its inside is `width - 4` columns
import type { RenderChildren } from 'claude-code'
import { folded } from '../folds.ts'
import type { Tone } from '../model.ts'
import { hex, mix } from '../palette.ts'
import type { TextSeg } from '../text.ts'
import { glow } from '../working.ts'
import { drawing } from './context.ts'
import { Line, type Press } from './Line.tsx'

export type Edge = 'dim' | 'pulse' | Tone
export type CardProps = { key: string; width: number; edge?: Edge; selected?: boolean; grow?: boolean; children?: RenderChildren }

export const inside = (width: number) => width - 4

// The pulsing edge at the drawing's frame, and the drawing told it pulses
function pulse() {
  const d = drawing()
  if (!d.moves) return { borderColor: 'success' }
  d.pulsing = true
  return { borderColor: hex(mix(d.palette.success, d.palette.successLo, glow(d.frame))) }
}

export function Card({ key, width, edge = 'dim', selected, grow, children }: CardProps) {
  const { el, palette } = drawing()
  const border = selected ? { borderColor: hex(palette.blue) } : edge === 'dim' ? { borderDimColor: true } : edge === 'pulse' ? pulse()
    : { borderColor: edge }
  return (
    <el.Box key={key} flexDirection="column" width={width} borderStyle="round" paddingX={1} flexGrow={grow ? 1 : undefined} {...border}>
      {children}
    </el.Box>
  )
}

// The card keyed `card` is folded now, as a click on its title line left it (folds.ts)
export const shut = (card: string) => folded(drawing().folds ?? {}, card)

// Before a card's title, when it folds: a dim ▾ while it is open, ▸ while it is folded
export const MARK_WIDTH = 2
export const foldMark = (card: string): TextSeg => ({ t: shut(card) ? '▸ ' : '▾ ', d: true })

// A card's title line: the mark of the card it folds (`fold`), its name in faint capitals, what it says next to it,
// its buttons
type EyebrowProps = { key: string; width: number; title: string; extra?: string; tone?: Tone; buttons?: Press[]; fold?: string }
export function Eyebrow({ key, width, title, extra, tone = 'inactive', buttons, fold }: EyebrowProps) {
  return <Line key={key} width={width} buttons={buttons}
    segs={[...(fold ? [foldMark(fold)] : []), { t: title.toUpperCase(), d: true, b: true }, ...(extra ? [{ t: '  ' + extra, c: tone }] : [])]} />
}
