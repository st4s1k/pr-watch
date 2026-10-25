// A lane: one round box, its words in the top border ("╭─ ▾ FEATURES  ● building · … ─╮"): a dim ▾ (open) or ▸ (folded),
// its name in bold capitals, then its state and count (the maintainer, 2026-10-25: "B: lane box"). Its cards lie inside
// (`width - 4` columns). A click on its words folds the lane to its two border lines (folds.ts), as a card's title line
// does; the lane's cards are not made while it is folded, so an edge never pulses unseen. Its buttons sit in the border
// beside the words, outside their hit layer (a click on one presses it).
import type { RenderChildren } from 'claude-code'
import { asNode, height } from '../layout.ts'
import type { BoardData } from '../model.ts'
import { buttonsWidth, segsWidth, type Seg } from '../text.ts'
import { inside, shut } from '../ui/Card.tsx'
import { drawing } from '../ui/context.ts'
import { HitLayer } from '../ui/layers.tsx'
import { Line, type Press } from '../ui/Line.tsx'
import { pauseButton } from './Flight.tsx'

type LaneGroupProps = { key: string; title: string; status: Seg[]; buttons?: Press[]; width: number; body: (inner: number) => RenderChildren }

const dim = (t: string): Seg => ({ t, d: true })

// The cards between the box's side borders: the Box has no open top, so each side is a column of │ as high as the cards
function sides(key: string, width: number, body: LaneGroupProps['body']) {
  const { Box } = drawing().el
  const inner = <Box key={key + '-in'} flexDirection="column" width={inside(width)}>{body(inside(width))}</Box>
  const bar = (side: string, text: string) => (
    <Box key={key + side} flexDirection="column" width={2}>
      {Array.from({ length: height(asNode(inner)) }, (_, i) => <Line key={key + side + i} width={2} segs={[dim(text)]} />)}
    </Box>)
  return <Box key={key + '-box'} flexDirection="row" width={width}>{bar('-l-bar', '│ ')}{inner}{bar('-r-bar', ' │')}</Box>
}

export function LaneGroup({ key, title, status, buttons = [], width, body }: LaneGroupProps) {
  const { Box, Button } = drawing().el
  const open = !shut(key)
  const words: Seg[] = [dim(open ? '▾ ' : '▸ '), { t: title.toUpperCase(), b: true }, ...(status.length ? [{ t: '  ' }, ...status] : [])]
  const tail = buttons.length ? 3 : 2                                  // " ─╮" after buttons, "─╮" after the fill
  const btns = buttons.length ? buttonsWidth(buttons.map((b) => b.label)) - 1 : 0   // its boxes and the gaps between them
  const room = width - 3 - tail - btns
  const fill = dim(' ' + '─'.repeat(Math.max(0, room - 1 - segsWidth(words))))
  // The top border as a row of parts that cannot shrink (each fixed in width, flexShrink 0: the terminal's layout would
  // else shrink a Text at a time and cut the words, wrap a button, push the corner off): the corner, the words with
  // their hit layer, the buttons (a gap box between two), the tail
  const fixed = (k: string, w: number, ...kids: RenderChildren[]) => <Box key={key + k} width={w} flexShrink={0}>{kids}</Box>
  return (
    <Box key={key} flexDirection="column" width={width}>
      <Box key={key + '-head'} flexDirection="row" width={width}>
        {fixed('-l', 3, <Line key={key + '-l'} width={3} segs={[dim('╭─ ')]} />)}
        <Box key={key + '-words'} flexDirection="column" width={room} flexShrink={0}>
          <Line key={key + '-h'} width={room} segs={[...words, fill]} />
          <HitLayer key={key + '-title'} />
        </Box>
        {buttons.flatMap((b, i) => [...(i ? [<Box key={b.key + '-gap'} width={1} flexShrink={0} />] : []),
          <Button key={b.key} label={b.label} onPress={b.onPress} />])}
        {fixed('-r', tail, <Line key={key + '-r'} width={tail} segs={[dim(buttons.length ? ' ─╮' : '─╮')]} />)}
      </Box>
      {open ? sides(key, width, body) : null}
      <Line key={key + '-foot'} width={width} segs={[dim('╰' + '─'.repeat(width - 2) + '╯')]} />
    </Box>
  )
}

// The Tests heading's buttons: Pause (Resume while you paused it), then Log on a last run that failed; Start instead of
// Pause while the tests job does not run (the maintainer, 2026-10-15: "why didn't you just pause it, instead of
// stopping it, this way I could restart it with a button")
export const testsButtons = (d: BoardData, onPause: () => void, onStart: () => void, onLog?: () => void): Press[] =>
  [d.tests_job?.state === 'off' ? { key: 'start-tests', label: 'Start', onPress: onStart } : pauseButton(d, 'tests', onPause),
    ...(d.tests_job?.result === 'failed' && onLog ? [{ key: 't-log', label: 'Log', onPress: onLog }] : [])]
