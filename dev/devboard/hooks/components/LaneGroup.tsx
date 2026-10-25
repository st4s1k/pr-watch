// A lane: a card like the board's others (ui/Card.tsx: USAGE, SESSIONS, RELEASED), its title line "▾ FEATURES  ● building ·
// 4 waiting · 7 done · 0 parked" with its buttons at the right end, folded or open (the maintainer, 2026-10-25: "a lane
// should look exactly like the board's other cards"). The four cards (In flight, Queue, Done, Parked) lie inside it,
// `inside(width)` wide. A click on the title folds it (folds.ts); the lane's cards are not made while it is folded, so an
// edge never pulses unseen. The words never touch the buttons: parts that do not fit drop whole from the end.
import type { RenderChildren } from 'claude-code'
import type { BoardData } from '../model.ts'
import { buttonsWidth, segsWidth, type TextSeg } from '../text.ts'
import { inside, shut } from '../ui/Card.tsx'
import { drawing } from '../ui/context.ts'
import { EdgeCard } from '../ui/layers.tsx'
import type { Press } from '../ui/Line.tsx'
import { pauseButton } from './Flight.tsx'

type LaneGroupProps = { key: string; title: string; status: TextSeg[]; buttons?: Press[]; width: number; body: (inner: number) => RenderChildren }

const SEP = ' · '

// The status without its last parts until the title and it fit `room` (a part is what lies between two ' · '): whole
// parts only, never a cut word
export function fitted(title: string, status: TextSeg[], room: number): TextSeg[] {
  const parts: TextSeg[][] = [[]]
  for (const seg of status) seg.t === SEP ? parts.push([]) : parts[parts.length - 1]!.push(seg)
  const sep: TextSeg = status.find((x) => x.t === SEP) ?? { t: SEP, d: true }
  for (let n = parts.length; n > 0; n--) {
    const segs = parts.slice(0, n).flatMap((p, i) => (i ? [sep, ...p] : p))
    if (2 + title.length + 2 + segsWidth(segs) <= room || n === 1) return n === 1 && !segs.length ? [] : segs
  }
  return []
}

export function LaneGroup({ key, title, status, buttons = [], width, body }: LaneGroupProps) {
  const { Box } = drawing().el
  const room = inside(width) - buttonsWidth(buttons.map((b) => b.label))
  const words = fitted(title, status, room - 1)
  return (
    <EdgeCard key={key} width={width} title={title} status={words} openStatus={words} buttons={buttons}>
      {shut(key) ? null : <Box key={key + '-in'} flexDirection="column" width={inside(width)}>{body(inside(width))}</Box>}
    </EdgeCard>
  )
}

// The Tests heading's buttons: Pause (Resume while you paused it), then Log on a last run that failed; Start instead of
// Pause while the tests job does not run (the maintainer, 2026-10-15: "why didn't you just pause it, instead of
// stopping it, this way I could restart it with a button")
export const testsButtons = (d: BoardData, onPause: () => void, onStart: () => void, onLog?: () => void): Press[] =>
  [d.tests_job?.state === 'off' ? { key: 'start-tests', label: 'Start', onPress: onStart } : pauseButton(d, 'tests', onPause),
    ...(d.tests_job?.result === 'failed' && onLog ? [{ key: 't-log', label: 'Log', onPress: onLog }] : [])]
