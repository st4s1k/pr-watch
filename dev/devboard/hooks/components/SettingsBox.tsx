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
import { linesOf, noteLines, SourceRadio, Toggle, type OnPick, type Stageline } from './settingsLines.tsx'

// The box's columns: the yellow label, "model" and its dropdown, "effort" and its dropdown. The box is their sum plus
// its border, its border and a space each side
const COLS = { label: 10, modelWord: 6, model: 23, effortWord: 7, effort: 30 }
export const INNER = COLS.label + COLS.modelWord + COLS.model + COLS.effortWord + COLS.effort
export const BOX = INNER + 4

// The box's width and what is inside it: wide it is BOX; narrow (the maintainer, 2026-10-25: "narrow.png lgtm") the card's
// width, the same box with model and effort on two lines in one column
type Size = { box: number; inner: number }
type RowProps = { id: string; onPick: OnPick; size: Size }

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
function Stage({ id, line, onPick, size }: RowProps & { line: Stageline }) {
  const { Box } = drawing().el
  const [model, effort] = line.picks.map((p) => <Dropdown key={id + p.label} options={p.options} value={p.value} onPick={(v: string) => onPick(p.part, v)} />)
  if (size.box < BOX) return <StageNarrow id={id} line={line} model={model!} effort={effort!} size={size} />
  return <Box key={id + 'line'} flexDirection="row" width={BOX}>{side(id + 'l', '│ ')}
    {label(id + 'name', line.stage, COLS.label)}{label(id + 'mw', 'model', COLS.modelWord, true)}
    <Col id={id + 'model-col'} width={COLS.model}>{model}</Col>
    {label(id + 'ew', 'effort', COLS.effortWord, true)}<Col id={id + 'effort-col'} width={COLS.effort}>{effort}</Col>{side(id + 'r', ' │')}
  </Box>
}

// Narrow: the yellow name, "model" and its dropdown; under it "effort" and its dropdown, in the same value column
function StageNarrow({ id, line, model, effort, size }: { id: string; line: Stageline; model: RenderChildren; effort: RenderChildren; size: Size }) {
  const { Box } = drawing().el
  const value = size.inner - COLS.label - COLS.modelWord - 1
  const row = (key: string, name: string, word: string, pick: RenderChildren) => <Box key={id + key + '-line'} flexDirection="row" width={size.box}>
    {side(id + key + 'l', '│ ')}{label(id + key + 'name', name, COLS.label)}{label(id + key + 'w', word, COLS.modelWord + 1, true)}
    <Col id={id + key + '-col'} width={value}>{pick}</Col>{side(id + key + 'r', ' │')}</Box>
  return <Box key={id + 'line'} flexDirection="column" width={size.box}>
    {row('model', line.stage, 'model', model)}{row('effort', '', 'effort', effort)}</Box>
}

// "source" on a line of its own, its radio in the first column after the label
function Source({ id, lane, d, onPick, size }: RowProps & { lane: Lane; d: BoardData }) {
  const { Box } = drawing().el
  const rows = 1 + noteLines(lane, d, size.inner - COLS.label).length        // the radio and its note: the side bars as high
  const bars = (key: string, text: string) => <Col id={id + key} width={2}><Box key={id + key + '-c'} flexDirection="column">
    {Array.from({ length: rows }, (_, i) => <Line key={id + key + i} width={2} segs={[{ t: text, d: true }]} />)}</Box></Col>
  return <Box key={id + 'source-line'} flexDirection="row" width={size.box}>{bars('sourcel', '│ ')}
    {label(id + 'source-name', 'source', COLS.label)}
    <Col id={id + 'source-col'} width={size.inner - COLS.label}><SourceRadio id={id} lane={lane} d={d} onPick={onPick} room={size.inner - COLS.label} /></Col>
    {bars('sourcer', ' │')}</Box>
}

// "workflows" on a line of its own, its switch in the first column after the label
function Switched({ id, line, part, onPick, size }: RowProps & { line: Stageline; part: 'workflows' }) {
  const { Box } = drawing().el
  const sw = line.switches.find((s) => s.part === part)!
  return <Box key={id + part + '-line'} flexDirection="row" width={size.box}>{side(id + part + 'l', '│ ')}
    {label(id + part + '-name', part, COLS.label)}
    <Toggle id={id} sw={sw} room={size.inner - COLS.label} onPick={onPick} />{side(id + part + 'r', ' │')}</Box>
}

// The top border: the corner, the name bold in its colour, what the runner runs in grey, then the border to the corner
function Top({ id, name, runs, width }: { id: string; name: string; runs: string; width: number }) {
  const head = '╭─ '
  const what = ' · ' + runs + ' '
  const room = width - columns(head) - columns(name) - 2
  const said = columns(what) <= room ? what : ' '                 // too narrow for the jobs: the name alone
  const fill = Math.max(1, room - columns(said) + 1)
  return <Line key={id + 'top'} width={width} segs={[{ t: head, d: true }, { t: name, b: true, c: 'permission' }, { t: said, d: true },
    { t: '─'.repeat(fill) + '╮', d: true }]} />
}

export function SettingsBox({ lane, d, id, name, runs, onSet, width = BOX }: { lane: Lane; d: BoardData; id: string; name: string; runs: string;
  width?: number; onSet: (lane: Lane, part: Part, value?: string) => void }) {
  const { Box } = drawing().el
  const onPick: OnPick = (part, value) => onSet(lane, part, value)
  const lines = linesOf(lane, d)
  const size: Size = { box: width, inner: width - 4 }
  const build = lines.find((l) => l.stage === 'build')!
  return <Box key={id + 'box'} flexDirection="column" width={width}>
    <Top id={id} name={name} runs={runs} width={width} />
    {lines.map((line) => <Stage id={id + line.stage + '-'} line={line} onPick={onPick} size={size} />)}
    <Line key={id + 'rule'} width={width} segs={[{ t: '│ ' + '┄'.repeat(size.inner) + ' │', d: true }]} />
    <Source id={id} lane={lane} d={d} onPick={onPick} size={size} />
    <Switched id={id} line={build} part="workflows" onPick={onPick} size={size} />
    <Line key={id + 'bottom'} width={width} segs={[{ t: '╰' + '─'.repeat(width - 2) + '╯', d: true }]} />
  </Box>
}
