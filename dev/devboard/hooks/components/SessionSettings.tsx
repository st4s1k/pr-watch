// The SETTINGS card, second in the RUNNERS card (Runners.tsx): the runners' session settings, a block each (the
// maintainer, 2026-10-06: "I want to configure the claude model and effort from the devboard, for the sessions"; and
// 2026-10-15, "those lower models can be good with a good plan": a plan line and a build line). A block is the runner's
// name and what its sessions are, then its plan line (the plan sessions, the doctors, the triage: Opus) and its build
// line (builds, fixes, rebases: Sonnet), each with its model and its effort, the build line with workflows too (and
// cloud, for a runner that can build in a cloud session: settings.ts's CLOUD_LANES). The model and the effort are
// dropdowns ("I hoped the pickers for the model and effor would be dropdowns"), the board's own (ui/Dropdown.tsx: a
// click opens the list over the board, nothing moves; a click on an option picks it): the model from /model's five rows
// (Default, Opus, Fable, Sonnet, Haiku, each with its version and line: models.ts), the effort default, by size (S
// medium, else high) to max; workflows and cloud each a button, on and off.
// "default" says which, known, not guessed: "default (Opus 5.5)", "default (xhigh)" (progress.py's default_model
// and default_effort). Narrow: the labels go, then the dropdowns take a line of their own. A session already running
// keeps its own; Watch says what it runs on
import type { BoardData, RunStage } from '../model.ts'
import { pad, width as textWidth } from '../text.ts'
import { drawing } from '../ui/context.ts'
import { Dropdown, face } from '../ui/Dropdown.tsx'
import { inside } from '../ui/Card.tsx'
import { Line } from '../ui/Line.tsx'
import { EdgeCard, EdgeHead } from '../ui/layers.tsx'
import { CLOUD_LANES, LANES, options, shown, STAGES, type Lane, type Part } from '../settings.ts'

type OnSet = (lane: Lane, part: Part, value?: string) => void
type SessionSettingsProps = { data: BoardData; width: number; onSet: OnSet }

const NAME: Record<Lane, [string, string]> = { '': ['runner', 'builds, fixes, rebases, doctors, triage'], bugs: ['bug runner', 'builds, fixes, rebases'],
  tools: ['tools runner', 'builds, fixes'] }
const NAMED = 14                                       // the runner's name and a line's name, padded

// A stage line's dropdowns and button: what it holds, before it is laid out
type Pick = { part: Part; label: 'model' | 'effort'; value: string; options: ReturnType<typeof options> }
type Toggled = { part: 'workflows' | 'cloud'; label: string }   // a button: what it sets, what it says
type Stageline = { stage: RunStage; picks: Pick[]; buttons: Toggled[] }

// "builds, fixes run on": what that runner's sessions are
const what = (lane: Lane) => NAME[lane][1] + ' run on'

// A runner's two lines: the plan line's dropdowns, the build line's dropdowns and its workflows button (and cloud)
function linesOf(lane: Lane, d: BoardData): Stageline[] {
  const s = shown(d)[lane]
  const buttons: Toggled[] = [{ part: 'workflows', label: 'workflows ' + (s.workflows ? 'on' : 'off') },
    ...(CLOUD_LANES.includes(lane) ? [{ part: 'cloud' as const, label: 'cloud ' + (s.cloud ? 'on' : 'off') }] : [])]
  return STAGES.map((stage) => ({ stage, buttons: stage === 'build' ? buttons : [],
    picks: (['model', 'effort'] as const).map((label) => ({ part: `${stage}.${label}` as Part, label, value: s[stage][label],
      options: options(label, label === 'model' ? d.model_versions || {} : {}, s[stage][label], (label === 'model' ? d.default_model : d.default_effort)?.[lane] || '') })) }))
}

// How a line lays out `width` wide: whether it is one line (inLine), with the dropdowns' labels, or its controls in a
// row under its name, or a line each
function layoutOf(line: Stageline, width: number) {
  const flows = line.buttons.reduce((w, b) => w + 1 + textWidth(b.label) + 4, 0)
  const room = (labelled: boolean) => line.picks.reduce((w, p) =>
    w + 1 + textWidth(face({ ...p, label: labelled ? p.label : undefined })), 1 + flows)
  const inLine = NAMED + room(false) <= width
  const labelled = inLine ? NAMED + room(true) <= width : room(true) <= width
  return { inLine, labelled, row: inLine || room(false) <= width }
}

type LineProps = { id: string; line: Stageline; width: number; onPick: (part: Part, value?: string) => void }

// One line: its name, then its dropdowns and button beside it, or under it when the width is short
function Stageline({ id, line, width, onPick }: LineProps) {
  const { Box, Button } = drawing().el
  const { inLine, labelled, row } = layoutOf(line, width)
  const controls = [
    ...line.picks.map((p) => <Dropdown key={id + p.label} label={labelled ? p.label : undefined} options={p.options} value={p.value}
      onPick={(v: string) => onPick(p.part, v)} />),
    ...line.buttons.map((b) => <Button key={id.replace(/-(plan|build)-$/, '-') + b.part} label={b.label}
      onPress={() => onPick(b.part)} />),
  ]
  const name = <Line key={id + 'name'} width={inLine ? NAMED : width} segs={[{ t: pad('  ' + line.stage, NAMED), d: true }]} />
  if (!inLine) {
    return <Box key={id + 'line'} flexDirection="column" width={width}>
      {name}
      {row ? <Box key={id + 'controls'} flexDirection="row" columnGap={1}><Box key={id + 'indent'} width={0} />{controls}</Box>
        : <Box key={id + 'controls'} flexDirection="column">{controls}</Box>}
    </Box>
  }
  return <Box key={id + 'line'} flexDirection="row" columnGap={1} width={width}>
    <Box key={id + 'text'} width={NAMED}>{name}</Box>
    {controls}
  </Box>
}

// A runner's block: its name and what its sessions are, then its plan line and its build line
function Settings({ lane, d, width, onSet }: { lane: Lane; d: BoardData; width: number; onSet: OnSet }) {
  const { Box } = drawing().el
  const id = 'set-' + (lane || 'runner') + '-'
  return <Box key={id + 'block'} flexDirection="column" width={width}>
    <Line key={id + 'words'} width={width} segs={[{ t: pad(NAME[lane][0], NAMED), b: true, c: 'inactive' }, { t: what(lane), d: true }]} />
    {linesOf(lane, d).map((line) => <Stageline id={id + line.stage + '-'} line={line} width={width}
      onPick={(part, value) => onSet(lane, part, value)} />)}
  </Box>
}

// The card, `width` wide: its title line, then a block each. An EdgeCard, as the list cards: its dropdowns and buttons
// lie over no hit layer and take their own clicks where they are
export function SessionSettings({ data: d, width, onSet }: SessionSettingsProps) {
  const iw = inside(width)
  return <EdgeCard key="settings" width={width} head={<EdgeHead card="settings" title="settings" width={iw} />}>
    {LANES.map((lane) => <Settings lane={lane} d={d} width={iw} onSet={onSet} />)}</EdgeCard>
}
