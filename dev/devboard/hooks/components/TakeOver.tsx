// The pane while another session has the board's name (sessionname.ts): the board's top line, then, in place of the
// board, one card that asks to take it over, in the pane as the ticket board asks its start question (the maintainer,
// 2026-10-15: "a message saying that a devboard is already running, want to stop that session and restart here?").
// Yes stops that session and shows the board here; No closes the pane
import type { BoardData } from '../model.ts'
import type { SessionRecord } from '../sessionname.ts'
import { inside } from '../ui/Card.tsx'
import { BoardCard, Stack } from '../ui/layers.tsx'
import { Line } from '../ui/Line.tsx'
import { Wrapped } from '../ui/Wrapped.tsx'
import { Header, Problem } from './Header.tsx'

type TakeOverProps = { held: SessionRecord; home: string; data: BoardData | null; problem: string; width: number
  on: { yes: () => unknown; no: () => unknown } }

// The question: the session by its pid and folder (its name is the board's)
export function takeOverText(held: SessionRecord, home: string) {
  const folder = held.cwd ? ', in ' + (home && held.cwd.startsWith(home) ? '~' + held.cwd.slice(home.length) : held.cwd) : ''
  return 'A dev board already runs in another session (pid ' + held.pid + folder + '). Stop that session and run the board here?'
}

export function TakeOver({ held, home, data, problem, width, on }: TakeOverProps) {
  const iw = inside(width)
  return (
    <Stack key="board">
      <Header data={data} width={width} problem={problem} />
      {problem ? <Problem width={width} problem={problem} /> : null}
      <BoardCard key="takeover" width={width} edge="warning">
        <Wrapped key="takeover-q" width={iw} lead={[]} text={{ t: takeOverText(held, home) }} />
        <Line key="takeover-a" width={iw} segs={[]} buttons={[{ key: 'takeover-yes', label: 'Yes', onPress: on.yes },
          { key: 'takeover-no', label: 'No', onPress: on.no }]} />
      </BoardCard>
    </Stack>
  )
}
