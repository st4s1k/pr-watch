// The SETTINGS card, second in the RUNNERS card (Runners.tsx): the runners' session settings as one table (the
// maintainer, 2026-10-16, "this can be better arranged, oneline warps and no colors", then "A": specs/settings-card-
// mockup.png). The column heads MODEL, EFFORT, WORKFLOWS, CLOUD once under the title; a runner is a bold colored line
// with what it runs in grey, then a plan line and a build line, each value under its head, the build line with the
// two switches, "○ off" grey and "● on" green (a press flips it). The model and the effort are the board's own
// dropdowns (ui/Dropdown.tsx), the model from /model's five rows (models.ts). Earlier (2026-10-06, "I want to
// configure the claude model and effort from the devboard", 2026-10-15, "those lower models can be good with a good
// plan"): the plan line (plan sessions, doctors, triage: Opus) and the build line (builds, fixes, rebases: Sonnet).
// Narrow, under TABLE columns: no heads, a line's name, then its controls under it, labelled. A session already
// running keeps its own; Watch says what it runs on
import type { BoardData, RunStage } from '../model.ts'
import { pad } from '../text.ts'
import { drawing } from '../ui/context.ts'
import { Dropdown } from '../ui/Dropdown.tsx'
import { inside } from '../ui/Card.tsx'
import { Gap, Line } from '../ui/Line.tsx'
import { Words } from '../ui/Words.tsx'
import { EdgeCard, EdgeHead } from '../ui/layers.tsx'
import { LANES, options, shown, STAGES, type Lane, type Part } from '../settings.ts'

type OnSet = (lane: Lane, part: Part, value?: string) => void
type SessionSettingsProps = { data: BoardData; width: number; onSet: OnSet }

const NAME: Record<Lane, [string, string]> = { '': ['Queue runner', 'builds · fixes · rebases · doctors · triage'],
  bugs: ['Bug runner', 'builds · fixes · rebases'], tools: ['Tools runner', 'builds · fixes'] }
// The table's columns: a line's name, model, effort, workflows, cloud; its width is their sum
const COLS = { name: 9, model: 24, effort: 31, workflows: 10, cloud: 6 }
const TABLE = COLS.name + COLS.model + COLS.effort + COLS.workflows + COLS.cloud
const HEADS: [keyof typeof COLS, string][] = [['model', 'MODEL'], ['effort', 'EFFORT'], ['workflows', 'WORKFLOWS'], ['cloud', 'CLOUD']]

type Pick = { part: Part; label: 'model' | 'effort'; value: string; options: ReturnType<typeof options> }
type Switch = { part: 'workflows' | 'cloud'; on: boolean }
type Stageline = { stage: RunStage; picks: Pick[]; switches: Switch[] }

// A runner's two lines: the plan line's dropdowns, the build line's dropdowns and its two switches
function linesOf(lane: Lane, d: BoardData): Stageline[] {
  const s = shown(d)[lane]
  return STAGES.map((stage) => ({ stage,
    switches: stage === 'build' ? [{ part: 'workflows', on: s.workflows }, { part: 'cloud', on: s.cloud }] as Switch[] : [],
    picks: (['model', 'effort'] as const).map((label) => ({ part: `${stage}.${label}` as Part, label, value: s[stage][label],
      options: options(label, label === 'model' ? d.model_versions || {} : {}, s[stage][label], (label === 'model' ? d.default_model : d.default_effort)?.[lane] || '') })) }))
}

type LineProps = { id: string; line: Stageline; width: number; onPick: (part: Part, value?: string) => void }

// A switch: "○ off" grey, "● on" green; wide, in a column of `room`; narrow, its name first
function Toggle({ id, sw, room, onPick }: { id: string; sw: Switch; room?: number; onPick: LineProps['onPick'] }) {
  const { Box, Button } = drawing().el
  const mark = sw.on ? '● on' : '○ off'
  const label = room ? mark : sw.part + ' ' + mark
  const tone = sw.on ? 'success' : 'inactive'
  const button = <Button key={id + sw.part} plain label={label} onPress={() => onPick(sw.part)}><Words seg={{ t: label, c: tone }} /></Button>
  return room ? <Box key={id + sw.part + '-col'} width={room} flexShrink={0}>{button}</Box> : button
}

// One line: its name, then its dropdowns and switches each under its head, or, narrow, under its name
function Stageline({ id, line, width, onPick }: LineProps) {
  const { Box } = drawing().el
  const table = width >= TABLE
  const words = <Line key={id + 'name'} width={table ? COLS.name : width} segs={[{ t: pad('  ' + line.stage, COLS.name), c: 'warning' }]} />
  // Fixed boxes that never shrink: a Line's text box grows, and unboxed it took the room the columns needed
  const name = table ? <Box key={id + 'name-col'} width={COLS.name} flexShrink={0}>{words}</Box> : words
  const picks = line.picks.map((p) => <Box key={id + p.label + '-col'} width={table ? COLS[p.label] : undefined} flexShrink={table ? 0 : undefined}>
    <Dropdown key={id + p.label} label={table ? undefined : p.label} options={p.options} value={p.value} onPick={(v: string) => onPick(p.part, v)} /></Box>)
  const switches = line.switches.map((sw) => <Toggle id={id.replace(/-(plan|build)-$/, '-')} sw={sw} room={table ? COLS[sw.part] : undefined} onPick={onPick} />)
  if (!table) {
    return <Box key={id + 'line'} flexDirection="column" width={width}>{name}
      <Box key={id + 'controls'} flexDirection="column">{picks}{switches}</Box></Box>
  }
  return <Box key={id + 'line'} flexDirection="row" width={width}>{name}{picks}{switches}</Box>
}

// A runner's block: an empty line (the maintainer, 2026-10-19: "need some space before Queue runner, Bug runner, Tools
// runner"), its name and what its sessions are, then its plan line and its build line
function Settings({ lane, d, width, onSet }: { lane: Lane; d: BoardData; width: number; onSet: OnSet }) {
  const { Box } = drawing().el
  const id = 'set-' + (lane || 'runner') + '-'
  return <Box key={id + 'block'} flexDirection="column" width={width}>
    <Gap key={id + 'gap'} />
    <Line key={id + 'words'} width={width} segs={[{ t: pad(NAME[lane][0], 14), b: true, c: 'permission' }, { t: NAME[lane][1], d: true }]} />
    {linesOf(lane, d).map((line) => <Stageline id={id + line.stage + '-'} line={line} width={width}
      onPick={(part, value) => onSet(lane, part, value)} />)}
  </Box>
}

// The column heads, once: each over its column; none when the card is narrow
function Heads({ width }: { width: number }) {
  const segs = [{ t: ' '.repeat(COLS.name) }, ...HEADS.map(([k, t]) => ({ t: pad(t, COLS[k]), d: true }))]
  return <Line key="set-heads" width={width} segs={segs} />
}

// The card, `width` wide: its title line, the heads, then a block each. An EdgeCard, as the list cards: its dropdowns
// and buttons lie over no hit layer and take their own clicks where they are
export function SessionSettings({ data: d, width, onSet }: SessionSettingsProps) {
  const iw = inside(width)
  return <EdgeCard key="settings" width={width} head={<EdgeHead card="settings" title="settings" width={iw} />}>
    {iw >= TABLE ? <Heads width={iw} /> : null}
    {LANES.map((lane) => <Settings lane={lane} d={d} width={iw} onSet={onSet} />)}</EdgeCard>
}
