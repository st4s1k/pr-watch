// The SETTINGS card, second in the RUNNERS card (Runners.tsx): the runners' session settings, each runner in its own thin
// box (SettingsBox.tsx: the maintainer, 2026-10-20, "E3"; before, one table with column heads: 2026-10-16, "A"). The
// model and the effort are the board's own dropdowns (ui/Dropdown.tsx), the model from /model's five rows (models.ts).
// Earlier (2026-10-06, "I want to configure the claude model and effort from the devboard", 2026-10-15, "those lower
// models can be good with a good plan"): the plan line (plan sessions, doctors, triage: Opus) and the build line
// (builds, fixes, rebases: Sonnet). Narrow, under BOX columns: no boxes, a runner's name, then each line's name and its
// controls under it, labelled. A session already running keeps its own; Watch says what it runs on
import type { BoardData } from '../model.ts'
import { pad } from '../text.ts'
import { drawing } from '../ui/context.ts'
import { Dropdown } from '../ui/Dropdown.tsx'
import { inside } from '../ui/Card.tsx'
import { Gap, Line } from '../ui/Line.tsx'
import { EdgeCard } from '../ui/layers.tsx'
import { LANES, type Lane, type Part } from '../settings.ts'
import { ApiCreditLine } from './ApiCreditLine.tsx'
import { BOX, SettingsBox } from './SettingsBox.tsx'
import { linesOf, Toggle, type OnPick, type Stageline } from './settingsLines.tsx'

type OnSet = (lane: Lane, part: Part, value?: string) => void
type SessionSettingsProps = { data: BoardData; width: number; onSet: OnSet; onCredit: () => void }

const NAME: Record<Lane, [string, string]> = { '': ['Queue runner', 'builds · fixes · rebases · doctors · triage'],
  bugs: ['Bug runner', 'builds · fixes · rebases'], testfix: ['Tests runner', 'builds · fixes · rebases'],
  tools: ['Tools runner', 'builds · fixes'] }

// One line, narrow: its name, then its labelled dropdowns and switches under it
function Stageline({ id, line, width, onPick }: { id: string; line: Stageline; width: number; onPick: OnPick }) {
  const { Box } = drawing().el
  const name = <Line key={id + 'name'} width={width} segs={[{ t: pad('  ' + line.stage, 9), c: 'warning' }]} />
  const picks = line.picks.map((p) => <Box key={id + p.label + '-col'}>
    <Dropdown key={id + p.label} label={p.label} options={p.options} value={p.value} onPick={(v: string) => onPick(p.part, v)} /></Box>)
  const switches = line.switches.map((sw) => <Toggle id={id.replace(/-(plan|build)-$/, '-')} sw={sw} onPick={onPick} />)
  return <Box key={id + 'line'} flexDirection="column" width={width}>{name}
    <Box key={id + 'controls'} flexDirection="column">{picks}{switches}</Box></Box>
}

// A runner's block, narrow: an empty line (the maintainer, 2026-10-19: "need some space before Queue runner, Bug runner,
// Tools runner"), its name and what its sessions are, then its plan line and its build line
function Narrow({ lane, d, width, onSet }: { lane: Lane; d: BoardData; width: number; onSet: OnSet }) {
  const { Box } = drawing().el
  const id = 'set-' + (lane || 'runner') + '-'
  return <Box key={id + 'block'} flexDirection="column" width={width}>
    <Gap key={id + 'gap'} />
    <Line key={id + 'words'} width={width} segs={[{ t: pad(NAME[lane][0], 14), b: true, c: 'permission' }, { t: NAME[lane][1], d: true }]} />
    {linesOf(lane, d).map((line) => <Stageline id={id + line.stage + '-'} line={line} width={width}
      onPick={(part, value) => onSet(lane, part, value)} />)}
  </Box>
}

// A runner's box, wide, one empty line between the boxes
function Wide({ lane, d, width, onSet, first }: { lane: Lane; d: BoardData; width: number; onSet: OnSet; first: boolean }) {
  const { Box } = drawing().el
  const id = 'set-' + (lane || 'runner') + '-'
  return <Box key={id + 'block'} flexDirection="column" width={width}>
    {first ? null : <Gap key={id + 'gap'} />}
    <SettingsBox lane={lane} d={d} id={id} name={NAME[lane][0]} runs={NAME[lane][1]} onSet={onSet} />
  </Box>
}

// The card, `width` wide: its title line, then a box (narrow, a block) each. An EdgeCard, as the list cards: its
// dropdowns and buttons lie over no hit layer and take their own clicks where they are
export function SessionSettings({ data: d, width, onSet, onCredit }: SessionSettingsProps) {
  const iw = inside(width)
  return <EdgeCard key="settings" width={width} title="settings">
    {LANES.map((lane, i) => (iw >= BOX ? <Wide lane={lane} d={d} width={iw} onSet={onSet} first={i === 0} /> : <Narrow lane={lane} d={d} width={iw} onSet={onSet} />))}
    <Gap key="api-credit-gap" />
    <ApiCreditLine data={d} width={iw} onPress={onCredit} />
  </EdgeCard>
}
