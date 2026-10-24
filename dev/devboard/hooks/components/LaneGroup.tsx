// A lane's heading and what it holds (lanegroups.ts): a line with a dim ▾ (open) or ▸ (folded), its name in bold
// capitals, then its state and count; a dim rule under it. A click on its words folds the lane to that line (folds.ts),
// as a card's title line does; the lane's cards are not made while it is folded, so an edge never pulses unseen. Its
// buttons sit beside the words, outside their hit layer (a click on one presses it).
import type { RenderChildren } from 'claude-code'
import type { BoardData } from '../model.ts'
import { buttonsWidth, type Seg } from '../text.ts'
import { shut } from '../ui/Card.tsx'
import { drawing } from '../ui/context.ts'
import { HitLayer } from '../ui/layers.tsx'
import { Line, type Press } from '../ui/Line.tsx'
import { pauseButton } from './Flight.tsx'

type LaneGroupProps = { key: string; title: string; status: Seg[]; buttons?: Press[]; width: number; body: () => RenderChildren }

export function LaneGroup({ key, title, status, buttons = [], width, body }: LaneGroupProps) {
  const { Box, Button } = drawing().el
  const open = !shut(key)
  const words: Seg[] = [{ t: open ? '▾ ' : '▸ ', d: true }, { t: title.toUpperCase(), b: true }, ...(status.length ? [{ t: '  ' }, ...status] : [])]
  const room = width - buttonsWidth(buttons.map((b) => b.label))
  return (
    <Box key={key} flexDirection="column" width={width}>
      <Box key={key + '-head'} flexDirection="row" columnGap={1} width={width}>
        <Box key={key + '-words'} flexDirection="column" width={room}>
          <Line key={key + '-h'} width={room} segs={words} />
          <HitLayer key={key + '-title'} />
        </Box>
        {buttons.map((b) => <Button key={b.key} label={b.label} onPress={b.onPress} />)}
      </Box>
      <Line key={key + '-rule'} width={width} segs={[{ t: '━'.repeat(width), d: true }]} />
      {open ? body() : null}
    </Box>
  )
}

// The Tests heading's buttons: Pause (Resume while you paused it), then Log on a last run that failed; Start instead of
// Pause while the tests job does not run (the maintainer, 2026-10-15: "why didn't you just pause it, instead of
// stopping it, this way I could restart it with a button")
export const testsButtons = (d: BoardData, onPause: () => void, onStart: () => void, onLog?: () => void): Press[] =>
  [d.tests_job?.state === 'off' ? { key: 'start-tests', label: 'Start', onPress: onStart } : pauseButton(d, 'tests', onPause),
    ...(d.tests_job?.result === 'failed' && onLog ? [{ key: 't-log', label: 'Log', onPress: onLog }] : [])]
