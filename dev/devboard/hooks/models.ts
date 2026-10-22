// The model rows of the runners' settings: the five rows /model shows, in its order, each with its version and its line
// (the maintainer, 2026-10-15: "the board's model lists show what /model shows: Default, Opus, Fable, Sonnet, Haiku,
// each with its version and its line"). The value of a row is its alias (opus, fable, sonnet, haiku, default), so
// run-queue.sh settings passes --model as before. A version and line read from the sessions or from Claude Code's own
// cache win over the table below; the table is the last word, never a guess made up. Pure, no $.
export type ModelRow = { value: string; name: string; version: string; line: string }
// What a read found, by alias: the version in words ("Sonnet 5.5"), and its line when it is known
export type Versions = Partial<Record<string, { version: string; line?: string }>>

export const MODEL_ROWS: ModelRow[] = [
  { value: 'default', name: 'Default (recommended)', version: 'Opus 5.5', line: 'Best for everyday, complex tasks' },
  { value: 'opus', name: 'Opus', version: 'Opus 5.5', line: 'Best for everyday, complex tasks' },
  { value: 'fable', name: 'Fable', version: 'Fable 5.1', line: 'Most capable for your hardest and longest-running tasks' },
  { value: 'sonnet', name: 'Sonnet', version: 'Sonnet 5.5', line: 'Efficient for routine tasks' },
  { value: 'haiku', name: 'Haiku', version: 'Haiku 5.5', line: 'Fastest for quick answers' },
]

// The five rows with what was read: each alias's version and line, else the table's. Default's version is the lane's
// default (`defaultVersion`, "Opus 5.5"), else Opus's; its line is that of the alias row with the same version
export function rowsOf(versions: Versions, defaultVersion = ''): ModelRow[] {
  const rows = MODEL_ROWS.filter((r) => r.value !== 'default').map((r) => {
    const found = versions[r.value]
    return { ...r, version: found?.version || r.version, line: found?.line || r.line }
  })
  const opus = rows.find((r) => r.value === 'opus')!
  const version = defaultVersion || versions.opus?.version || MODEL_ROWS[0]!.version
  const same = rows.find((r) => r.version === version)
  return [{ ...MODEL_ROWS[0]!, version, line: (same ?? opus).line }, ...rows]
}
