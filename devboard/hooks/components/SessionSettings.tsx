// The runners' session settings, a line each under the board's top (the maintainer, 2026-10-06: "I want to configure
// the claude model and effort from the devboard, for the sessions"): what the runner's sessions (builds, fixes,
// rebases, the watchdog's doctors, the errors loop's triage) and the bug runner's run on, each part a button that moves
// it on: the model through Claude Code's own list, the effort low to max, workflows on and off; "default" says which
// model it is ("default (Opus 5.5)": the maintainer, "devboard default should mention which default"; progress.py's
// default_model, known, not guessed). A session already running keeps its own; Watch says what it runs on
import type { BoardData } from '../model.ts'
import { pad } from '../text.ts'
import { BoardLine, Stack } from '../ui/layers.tsx'
import { shown, type Lane, type Part } from '../settings.ts'

type SessionSettingsProps = { data: BoardData; width: number; onSet: (lane: Lane, part: Part) => void }

const NAME: Record<Lane, [string, string]> = { '': ['runner', 'builds, fixes, rebases, doctors, triage'], bugs: ['bug runner', 'its builds, fixes, rebases'] }

export function SessionSettings({ data: d, width, onSet }: SessionSettingsProps) {
  const all = shown(d)
  return <Stack key="settings" width={width}>{(['', 'bugs'] as Lane[]).map((lane) => {
    const s = all[lane]
    const id = 'set-' + (lane || 'runner') + '-'
    const press = (part: Part) => () => onSet(lane, part)
    const model = s.model === 'default' ? 'default (' + (d.default_model?.[lane] || 'not known yet') + ')' : s.model
    return <BoardLine key={id + 'line'} width={width}
      segs={[{ t: pad(NAME[lane][0], 12), b: true, c: 'inactive' }, { t: NAME[lane][1] + ' run on', d: true }]}
      buttons={[{ key: id + 'model', label: model, onPress: press('model') }, { key: id + 'effort', label: s.effort, onPress: press('effort') },
        { key: id + 'workflows', label: 'workflows ' + (s.workflows ? 'on' : 'off'), onPress: press('workflows') }]} />
  })}</Stack>
}
