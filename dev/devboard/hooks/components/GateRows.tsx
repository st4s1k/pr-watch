// The gate's rows on the Usage card, the gate's and the resume line's (the maintainer, 2026-10-14: "can you make this
// more structured, so that the controls don't move when I change value, it's just wrapped text that changes", then
// "yes build it"): a column of controls at the left, the same in every row and for every value, then the row's words
// in a column right of it, wrapped there:
//   ┇ [on]   79 % ▲▼  Builds' budget ▾   of the week, spread evenly
//                                        builds used 37 % · their share by now: 30 % · 7 % over it
//   ┇ [off]   5 % ▲▼  resume gap         builds go on at the pause line
// The controls: the mark, the box (room for three digits: gatebox.tsx), a space, then the mode's dropdown, or the resume
// row's "resume gap", padded to the longest mode. In a card narrower than BESIDE the words go on the lines under the
// controls, from the card's left edge, still wrapped; narrower than the controls (the narrowest board's card, 33) the
// space after the box goes, and narrower still the dropdown takes a line of its own under them.
import { WIDTH } from '../gatebox.tsx'
import { segsWidth, width as textWidth, wrapSegs, type ElementSeg, type Seg, type TextSeg } from '../text.ts'
import { drawing } from '../ui/context.ts'
import { face } from '../ui/Dropdown.tsx'
import { Line } from '../ui/Line.tsx'

const grey = (t: string): TextSeg => ({ t, c: 'inactive' })

// The gate's modes, its row's dropdown: "Pause line ▾", "Builds' budget ▾"
export const MODES = [{ value: 'pause', label: 'Pause line' }, { value: 'budget', label: "Builds' budget" }]
export const MODE_W = Math.max(...MODES.map((o) => textWidth(face({ options: MODES, value: o.value }))))
export const BESIDE = 70                               // a card this wide inside or wider: the words beside the controls
const GAP = 3                                          // between the controls and the words

// One of a row's texts: the key of its first line, its runs (each text starts a line of its own)
export type Words = { key: string; segs: TextSeg[] }

// The controls' width in a card `w` wide: the mark, the box, the space after it where it fits, the mode's column
export function controlsWidth(w: number) {
  const full = 2 + WIDTH + 1 + MODE_W
  return full <= w ? full : full - 1
}

// A gate row in a card `w` wide: `mark`, `box` and `name` (the mode's dropdown or the resume row's label), then `texts`
export function gateRow(key: string, w: number, mark: TextSeg, box: ElementSeg, name: Seg, texts: Words[]) {
  const { Box } = drawing().el
  const cw = controlsWidth(w)
  const named = [name, ...(segsWidth([name]) < MODE_W ? [grey(' '.repeat(MODE_W - segsWidth([name])))] : [])]
  const head: Seg[] = [mark, box, ...(cw > 2 + WIDTH + MODE_W ? [grey(' ')] : [])]
  const own = cw > w                                   // no room for the name beside the box: a line of its own under it
  const controls = own ? head : [...head, ...named]
  const lines = (tw: number) => texts.flatMap((x) => wrapSegs(x.segs, tw).map((segs, i) =>
    <Line key={i ? x.key + '-' + i : x.key} width={tw} segs={segs} />))
  if (w < BESIDE || !texts.length) {
    return [<Line key={key} width={w} segs={controls} />, ...(own ? [<Line key={key + '-name'} width={w} segs={[grey('  '), name]} />] : []),
      ...lines(w)]
  }
  return [
    <Box key={key} flexDirection="row" columnGap={GAP}>
      <Box key={key + '-controls'} width={cw}><Line key={key + '-c'} width={cw} segs={controls} /></Box>
      <Box key={key + '-text'} flexDirection="column" width={w - cw - GAP}>{lines(w - cw - GAP)}</Box>
    </Box>,
  ]
}
