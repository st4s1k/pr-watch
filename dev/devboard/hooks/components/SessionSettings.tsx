// The SETTINGS card, second in the RUNNERS card (Runners.tsx): the runners' session settings, a line each (the
// maintainer, 2026-10-06: "I want to configure the claude model and effort from the devboard, for the sessions"): what
// the runner's sessions (builds, fixes, rebases, the watchdog's doctors, the errors loop's triage), the bug runner's
// and the tools runner's run on. The model and the effort are dropdowns ("I hoped the pickers for the model and effor
// would be dropdowns"), the board's own (ui/Dropdown.tsx: a click opens the list over the board, nothing moves; a
// click on an option picks it): the model from Claude Code's own list, the effort default to max; workflows a button,
// on and off. "default" says which, known, not guessed: "default (Opus 5.5)", "default (xhigh)" (progress.py's
// default_model and default_effort). Narrow: the labels go, then the dropdowns take a line of their own. A session
// already running keeps its own; Watch says what it runs on
import type { BoardData } from '../model.ts'
import { pad, width as textWidth } from '../text.ts'
import { drawing } from '../ui/context.ts'
import { Dropdown, face } from '../ui/Dropdown.tsx'
import { inside } from '../ui/Card.tsx'
import { Line } from '../ui/Line.tsx'
import { EdgeCard, EdgeHead } from '../ui/layers.tsx'
import { LANES, options, shown, type Lane, type Part } from '../settings.ts'

type OnSet = (lane: Lane, part: Part, value?: string) => void
type SessionSettingsProps = { data: BoardData; width: number; models: string[]; onSet: OnSet }

const NAME: Record<Lane, [string, string]> = { '': ['runner', 'builds, fixes, rebases, doctors, triage'], bugs: ['bug runner', 'builds, fixes, rebases'],
  tools: ['tools runner', 'builds, fixes'] }
const NAMED = 14                                       // the runner's name, padded

function Settings({ lane, d, width, models, onSet }: { lane: Lane; d: BoardData; width: number; models: string[]; onSet: OnSet }) {
  const { Box, Button } = drawing().el
  const s = shown(d)[lane]
  const id = 'set-' + (lane || 'runner') + '-'
  const picks = [
    { part: 'model' as const, value: s.model, options: options('model', models, s.model, d.default_model?.[lane] || '') },
    { part: 'effort' as const, value: s.effort, options: options('effort', models, s.effort, d.default_effort?.[lane] || '') },
  ]
  const flows = 'workflows ' + (s.workflows ? 'on' : 'off')
  // The dropdowns and the button, their gaps before each: with the labels ("model: …") or without
  const room = (labelled: boolean) => picks.reduce((w, p) =>
    w + 1 + textWidth(face({ ...p, label: labelled ? p.part : undefined })), 1 + textWidth(flows) + 4)
  const inLine = NAMED + room(false) <= width
  const labelled = inLine ? NAMED + room(true) <= width : room(true) <= width
  const row = inLine || room(false) <= width             // else a line each, under the words
  const controls = [
    ...picks.map((p) => <Dropdown key={id + p.part} label={labelled ? p.part : undefined} options={p.options} value={p.value}
      onPick={(v: string) => onSet(lane, p.part, v)} />),
    <Button key={id + 'workflows'} label={flows} onPress={() => onSet(lane, 'workflows')} />,
  ]
  const words = (w: number) => <Line key={id + 'words'} width={w}
    segs={[{ t: pad(NAME[lane][0], NAMED), b: true, c: 'inactive' }, { t: NAME[lane][1] + ' run on', d: true }]} />
  if (!inLine) {
    return <Box key={id + 'line'} flexDirection="column" width={width}>
      {words(width)}
      {row ? <Box key={id + 'controls'} flexDirection="row" columnGap={1}><Box key={id + 'indent'} width={0} />{controls}</Box>
        : <Box key={id + 'controls'} flexDirection="column">{controls}</Box>}
    </Box>
  }
  const text = width - room(labelled)
  return <Box key={id + 'line'} flexDirection="row" columnGap={1} width={width}>
    <Box key={id + 'text'} width={text}>{words(text)}</Box>
    {controls}
  </Box>
}

// The card, `width` wide: its title line, then a line each. An EdgeCard, as the list cards: its dropdowns and buttons
// lie over no hit layer and take their own clicks where they are
export function SessionSettings({ data: d, width, models, onSet }: SessionSettingsProps) {
  const iw = inside(width)
  return <EdgeCard key="settings" width={width} head={<EdgeHead card="settings" title="settings" width={iw} />}>
    {LANES.map((lane) => <Settings lane={lane} d={d} width={iw} models={models} onSet={onSet} />)}</EdgeCard>
}
