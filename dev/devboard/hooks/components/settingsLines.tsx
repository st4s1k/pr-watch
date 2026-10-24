// What the SETTINGS card draws a runner from: its plan and build lines' dropdown values and its two switches
// (SessionSettings.tsx narrow, SettingsBox.tsx wide), and a switch drawn as a button
import type { BoardData, RunStage } from '../model.ts'
import { drawing } from '../ui/context.ts'
import { Words } from '../ui/Words.tsx'
import { options, shown, STAGES, type Lane, type Part } from '../settings.ts'

export type OnPick = (part: Part, value?: string) => void
export type Pick = { part: Part; label: 'model' | 'effort'; value: string; options: ReturnType<typeof options> }
export type Switch = { part: 'workflows' | 'cloud'; on: boolean }
export type Stageline = { stage: RunStage; picks: Pick[]; switches: Switch[] }

// A runner's two lines: the plan line's dropdowns, the build line's dropdowns and its two switches
export function linesOf(lane: Lane, d: BoardData): Stageline[] {
  const s = shown(d)[lane]
  return STAGES.map((stage) => ({ stage,
    switches: stage === 'build' ? [{ part: 'workflows', on: s.workflows }, { part: 'cloud', on: s.cloud }] as Switch[] : [],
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
