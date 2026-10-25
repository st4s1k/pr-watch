// What the SETTINGS card draws a runner from: its plan and build lines' dropdown values, its workflows switch and its
// source radio (SessionSettings.tsx narrow, SettingsBox.tsx wide), and a switch drawn as a button
import type { BoardData, RunStage, Source } from '../model.ts'
import { drawing } from '../ui/context.ts'
import { Words } from '../ui/Words.tsx'
import { inEffect, options, shown, SOURCES, STAGES, type Lane, type Part } from '../settings.ts'

export type OnPick = (part: Part, value?: string) => void
export type Pick = { part: Part; label: 'model' | 'effort'; value: string; options: ReturnType<typeof options> }
export type Switch = { part: 'workflows'; on: boolean }
export type Stageline = { stage: RunStage; picks: Pick[]; switches: Switch[] }

// A runner's two lines: the plan line's dropdowns, the build line's dropdowns and its workflows switch
export function linesOf(lane: Lane, d: BoardData): Stageline[] {
  const s = shown(d)[lane]
  return STAGES.map((stage) => ({ stage,
    switches: stage === 'build' ? [{ part: 'workflows', on: s.workflows }] as Switch[] : [],
    picks: (['model', 'effort'] as const).map((label) => ({ part: `${stage}.${label}` as Part, label, value: s[stage][label],
      options: options(label, label === 'model' ? d.model_versions || {} : {}, s[stage][label], (label === 'model' ? d.default_model : d.default_effort)?.[lane] || '') })) }))
}

// A switch: "○ off" grey, "● on" green; wide, in a column of `room`; narrow, its name first
export function Toggle({ id, sw, room, onPick }: { id: string; sw: Switch; room?: number; onPick: OnPick }) {
  const { Box, Button } = drawing().el
  const mark = sw.on ? '● on' : '○ off'
  const label = room ? mark : sw.part + ' ' + mark
  const tone = sw.on ? 'success' : 'inactive'
  const button = <Button key={id + sw.part} plain label={label} onPress={() => onPick(sw.part)}><Words seg={{ t: label, c: tone }} /></Button>
  return room ? <Box key={id + sw.part + '-col'} width={room} flexShrink={0}>{button}</Box> : button
}

const WORDS: Record<Source, string> = { subscription: 'subscription', api: 'API credit', cloud: 'cloud' }

// A runner's pick, and what it really runs on while the pick's master switch is off
export function sourceOf(lane: Lane, d: BoardData): { picked: Source; inEffect: Source } {
  const picked = shown(d)[lane].source
  return { picked, inEffect: inEffect(picked, !!d.api_credit, !!d.cloud_on) }
}

// The source radio: "○ subscription  ● API credit  ○ cloud", one picked (the maintainer, 2026-10-25: "make sure it works
// like a radio button"); the pick dim, with " · off for all: subscription" after it, while its master switch is off: on the
// same line when `room` fits it, else on the next
export function SourceRadio({ id, lane, d, onPick, room }: { id: string; lane: Lane; d: BoardData; onPick: OnPick; room?: number }) {
  const { Box, Button } = drawing().el
  const { picked, inEffect: really } = sourceOf(lane, d)
  const marks = SOURCES.map((value) => (value === picked ? '● ' : '○ ') + WORDS[value])
  const buttons = SOURCES.map((value, i) => {
    const tone = value === picked && really === picked ? 'success' : 'inactive'
    return <Box key={id + 'source-' + value + '-col'} flexDirection="row">
      {i > 0 && <Box key={id + 'source-' + value + '-gap'} width={2} flexShrink={0}>{null}</Box>}
      <Button key={id + 'source-' + value} plain label={marks[i]!} onPress={() => onPick('source', value)}><Words seg={{ t: marks[i]!, c: tone }} /></Button></Box>
  })
  const said = ' · off for all: ' + really
  const beside = room === undefined || room >= marks.join('  ').length + said.length
  const note = really === picked ? null : <Words seg={{ t: beside ? said : said.slice(3), d: true }} />   // on its own line, no dot
  return <Box key={id + 'source'} flexDirection={beside ? 'row' : 'column'}>
    <Box key={id + 'source-radio'} flexDirection="row">{buttons}</Box>{note}</Box>
}
