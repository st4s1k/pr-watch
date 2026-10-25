// One runner's box on the SETTINGS card, wide (the maintainer, 2026-10-20, "E3": settings-sep3.png): a thin box with
// the runner's name bold on its top border and what it runs in grey after it. Inside, no column heads: "plan" and
// "build" in yellow, each with a grey "model" and "effort" before its dropdown; a dotted rule; then "source" (the
// maintainer, 2026-10-25: a radio, subscription, API credit or cloud) and "workflows", each its own line, yellow, its
// controls in the first column after the label
import type { RenderChildren } from 'claude-code'
import type { BoardData } from '../model.ts'
import { pad, width as columns } from '../text.ts'
import { drawing } from '../ui/context.ts'
import { Dropdown } from '../ui/Dropdown.tsx'
import { Line } from '../ui/Line.tsx'
import type { Lane, Part } from '../settings.ts'
import { linesOf, SourceRadio, Toggle, type OnPick, type Stageline } from './settingsLines.tsx'

// The box's columns: the yellow label, "model" and its dropdown, "effort" and its dropdown. The box is their sum plus
// its border, its border and a space each side
const COLS = { label: 10, modelWord: 6, model: 23, effortWord: 7, effort: 30 }
export const INNER = COLS.label + COLS.modelWord + COLS.model + COLS.effortWord + COLS.effort
export const BOX = INNER + 4

type RowProps = { id: string; onPick: OnPick }

// A fixed column that never shrinks: a Line's text box grows, and unboxed it took the room the others needed
function Col({ id, width, children }: { id: string; width: number; children: RenderChildren }) {
  const { Box } = drawing().el
  return <Box key={id} width={width} flexShrink={0}>{children}</Box>
}

// A side of the box, two columns: the border and a space
const side = (id: string, text: string) => <Col id={id} width={2}><Line key={id + '-t'} width={2} segs={[{ t: text, d: true }]} /></Col>

const label = (id: string, text: string, width: number, grey = false) =>
  <Col id={id} width={width}><Line key={id + '-t'} width={width} segs={[grey ? { t: text, d: true } : { t: pad(text, width), c: 'warning' }]} /></Col>

// A plan or build line: its yellow name, then "model" and "effort" in grey, each before its dropdown
function Stage({ id, line, onPick }: RowProps & { line: Stageline }) {
  const { Box } = drawing().el
  const [model, effort] = line.picks.map((p) => <Dropdown key={id + p.label} options={p.options} value={p.value} onPick={(v: string) => onPick(p.part, v)} />)
  return <Box key={id + 'line'} flexDirection="row" width={BOX}>{side(id + 'l', '│ ')}
    {label(id + 'name', line.stage, COLS.label)}{label(id + 'mw', 'model', COLS.modelWord, true)}
    <Col id={id + 'model-col'} width={COLS.model}>{model}</Col>
    {label(id + 'ew', 'effort', COLS.effortWord, true)}<Col id={id + 'effort-col'} width={COLS.effort}>{effort}</Col>{side(id + 'r', ' │')}
  </Box>
}

// "source" on a line of its own, its radio in the first column after the label
function Source({ id, lane, d, onPick }: RowProps & { lane: Lane; d: BoardData }) {
  const { Box } = drawing().el
  return <Box key={id + 'source-line'} flexDirection="row" width={BOX}>{side(id + 'sourcel', '│ ')}
    {label(id + 'source-name', 'source', COLS.label)}
    <Col id={id + 'source-col'} width={INNER - COLS.label}><SourceRadio id={id} lane={lane} d={d} onPick={onPick} room={INNER - COLS.label} /></Col>
    {side(id + 'sourcer', ' │')}</Box>
}

// "workflows" on a line of its own, its switch in the first column after the label
function Switched({ id, line, part, onPick }: RowProps & { line: Stageline; part: 'workflows' }) {
  const { Box } = drawing().el
  const sw = line.switches.find((s) => s.part === part)!
  return <Box key={id + part + '-line'} flexDirection="row" width={BOX}>{side(id + part + 'l', '│ ')}
    {label(id + part + '-name', part, COLS.label)}
    <Toggle id={id} sw={sw} room={INNER - COLS.label} onPick={onPick} />{side(id + part + 'r', ' │')}</Box>
}

// The top border: the corner, the name bold in its colour, what the runner runs in grey, then the border to the corner
function Top({ id, name, runs }: { id: string; name: string; runs: string }) {
  const head = '╭─ '
  const fill = Math.max(1, BOX - columns(head) - columns(name) - columns(' · ' + runs) - 2)
  return <Line key={id + 'top'} width={BOX} segs={[{ t: head, d: true }, { t: name, b: true, c: 'permission' }, { t: ' · ' + runs + ' ', d: true },
    { t: '─'.repeat(fill) + '╮', d: true }]} />
}

export function SettingsBox({ lane, d, id, name, runs, onSet }: { lane: Lane; d: BoardData; id: string; name: string; runs: string;
  onSet: (lane: Lane, part: Part, value?: string) => void }) {
  const { Box } = drawing().el
  const onPick: OnPick = (part, value) => onSet(lane, part, value)
  const lines = linesOf(lane, d)
  const build = lines.find((l) => l.stage === 'build')!
  return <Box key={id + 'box'} flexDirection="column" width={BOX}>
    <Top id={id} name={name} runs={runs} />
    {lines.map((line) => <Stage id={id + line.stage + '-'} line={line} onPick={onPick} />)}
    <Line key={id + 'rule'} width={BOX} segs={[{ t: '│ ' + '┄'.repeat(INNER) + ' │', d: true }]} />
    <Source id={id} lane={lane} d={d} onPick={onPick} />
    <Switched id={id} line={build} part="workflows" onPick={onPick} />
    <Line key={id + 'bottom'} width={BOX} segs={[{ t: '╰' + '─'.repeat(BOX - 2) + '╯', d: true }]} />
  </Box>
}
