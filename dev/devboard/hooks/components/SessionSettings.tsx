// The SETTINGS card, second in the RUNNERS card (Runners.tsx): the runners' session settings, each runner in its own thin
// box (SettingsBox.tsx: the maintainer, 2026-10-20, "E3"; before, one table with column heads: 2026-10-16, "A"). The
// model and the effort are the board's own dropdowns (ui/Dropdown.tsx), the model from /model's five rows (models.ts).
// Earlier (2026-10-06, "I want to configure the claude model and effort from the devboard", 2026-10-15, "those lower
// models can be good with a good plan"): the plan line (plan sessions, doctors, triage: Opus) and the build line
// (builds, fixes, rebases: Sonnet). Narrow, under BOX columns: the same boxes as wide as the card, model and effort on two
// lines in one column (the maintainer, 2026-10-25: "narrow.png lgtm"). The card's foot holds the two
// master switches (MasterLines.tsx). A session already running keeps its own; Watch says what it runs on
import type { BoardData } from '../model.ts'
import { drawing } from '../ui/context.ts'
import { inside } from '../ui/Card.tsx'
import { Gap } from '../ui/Line.tsx'
import { EdgeCard } from '../ui/layers.tsx'
import { LANES, type Lane, type Part } from '../settings.ts'
import { MasterLines } from './MasterLines.tsx'
import { BOX, SettingsBox } from './SettingsBox.tsx'

type OnSet = (lane: Lane, part: Part, value?: string) => void
type SessionSettingsProps = { data: BoardData; width: number; onSet: OnSet; onCredit: () => void; onCloud: () => void }

const NAME: Record<Lane, [string, string]> = { '': ['Queue runner', 'builds · fixes · rebases · doctors · triage'],
  bugs: ['Bug runner', 'builds · fixes · rebases'], testfix: ['Tests runner', 'builds · fixes · rebases'],
  tools: ['Tools runner', 'builds · fixes'], rust: ['Rust runner', 'builds · fixes · rebases'] }

// A runner's box, an empty line above each (the maintainer, 2026-10-25: below the SETTINGS title too); narrow, the same
// box as wide as the card
function Runner({ lane, d, width, onSet }: { lane: Lane; d: BoardData; width: number; onSet: OnSet }) {
  const { Box } = drawing().el
  const id = 'set-' + (lane || 'runner') + '-'
  return <Box key={id + 'block'} flexDirection="column" width={width}>
    <Gap key={id + 'gap'} />
    <SettingsBox lane={lane} d={d} id={id} name={NAME[lane][0]} runs={NAME[lane][1]} onSet={onSet} width={Math.min(width, BOX)} />
  </Box>
}

// The card, `width` wide: its title line, then a box each. An EdgeCard, as the list cards: its
// dropdowns and buttons lie over no hit layer and take their own clicks where they are
export function SessionSettings({ data: d, width, onSet, onCredit, onCloud }: SessionSettingsProps) {
  const iw = inside(width)
  return <EdgeCard key="settings" width={width} title="settings">
    {LANES.map((lane) => <Runner lane={lane} d={d} width={iw} onSet={onSet} />)}
    <Gap key="api-credit-gap" />
    <MasterLines data={d} width={iw} onCredit={onCredit} onCloud={onCloud} />
  </EdgeCard>
}
