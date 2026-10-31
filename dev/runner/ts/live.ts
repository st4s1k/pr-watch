// Turns a headless Claude session's stream (claude -p --output-format stream-json --verbose) into one readable line
// per step, on the screen and in state/live.log, and writes the session's final answer to the file given (its session
// id in <file>.sid, for run-queue.sh to resume it; its own steps in <file>.live, for the dev board's Watch; the model
// it runs on and its effort, from Claude Code's init event, in <file>.model and <file>.effort, for the board's
// "default (Opus 5.5)" and "default (xhigh)"):
//
//     claude -p ... --output-format stream-json --verbose | run-queue.sh live <answer file> <label>
//
//   00:31 read   WORK.md
//   00:32 run    TEST_JOBS=4 tests/run.sh test_sessions
//   00:34 edit   skills/pr-review/SKILL.md
//   00:35 note   The skill now says to use Glob for the tickets folder…
//
// An Antigravity stream (agy -p --output-format stream-json: init, step_update and a last result event, told from
// Claude's by their shape) gives the same: its conversation id in .sid, a step line per tool call, the answer and its
// tokens in <file>.tokens (the sum of the steps' so far, the result's total at the end).
//
// Pure: what each event says; tools/live.mjs reads the stream and writes the files.
import { pyJson, pyStr, splitlines, words } from './pyform.ts'
import { cut } from './queuefile.ts'

export const KIND: Record<string, string> = { Read: 'read', Edit: 'edit', Write: 'write', MultiEdit: 'edit', Bash: 'run',
  Grep: 'search', Glob: 'find', Agent: 'agent', Task: 'agent', TodoWrite: 'plan', WebFetch: 'fetch' }
const FILES = ['Read', 'Edit', 'Write', 'MultiEdit']

type Given = Record<string, unknown>
const text = (v: unknown) => (v === undefined || v === null ? '' : pyStr(v))

// Its words on one line, cut at <size> characters with "…"
export function short(said: unknown, size = 150) {
  const t = [...words(said ? pyStr(said) : '')]
  return t.length <= size ? t.join('') : t.slice(0, size - 1).join('') + '…'
}

// What a tool works on: a file (its path from the folder that holds the clone: pr-watch-work/dev/..., pr-watch/dev/...),
// a command's description, a search, an agent's task; <parent>: the folder that holds the clone
export function what(tool: string, given: Given, parent: string) {
  if (FILES.includes(tool)) return text(given.file_path).replaceAll(parent + '/', '')
  if (tool === 'Bash') return text(given.description) || text(given.command)
  if (tool === 'Grep' || tool === 'Glob') return `${text(given.pattern)} ${text(given.path || '')}`.trim()
  if (tool === 'Agent' || tool === 'Task') return text(given.description) || cut(text(given.prompt), 80)
  return cut(pyJson(given), 120)
}

// A tool's word: its own (KIND), else its name, small, its first 6 letters
export const kindOf = (name: unknown) =>
  (typeof name === 'string' && Object.hasOwn(KIND, name) ? KIND[name]! : cut(text(name ?? 'tool').toLowerCase(), 6))

// A step's line: "00:31 read   WORK.md"
export const stepLine = (at: string, kind: string, said: unknown) => `${at} ${kind.padEnd(6)} ${short(said)}`

// The steps of an assistant event: each tool it calls, each thing it says
export function stepsOf(event: Record<string, unknown>, parent: string): [string, unknown][] {
  const message = event.message && typeof event.message === 'object' ? (event.message as Given) : {}
  const blocks = Array.isArray(message.content) ? message.content : []
  const steps: [string, unknown][] = []
  for (const b of blocks) {
    if (!b || typeof b !== 'object') continue
    const block = b as Given
    if (block.type === 'tool_use') {
      const input = block.input && typeof block.input === 'object' ? (block.input as Given) : {}
      steps.push([kindOf(block.name), what(text(block.name), input, parent)])
    } else if (block.type === 'text' && text(block.text).trim()) steps.push(['note', block.text])
  }
  return steps
}

// agy's tools by their words (a tool it has and this does not know: its first 6 letters, as kindOf)
export const AGY_KIND: Record<string, string> = { run_command: 'run', view_file: 'read', read_file: 'read', list_dir: 'read',
  replace_file_content: 'edit', multi_replace_file_content: 'edit', write_to_file: 'edit', sed_file: 'edit',
  grep_search: 'search', find_by_name: 'find' }
const AGY_WHAT = ['CommandLine', 'Path', 'AbsolutePath', 'TargetFile', 'File', 'Query', 'Pattern']   // what a call works on

// An Antigravity event told from Claude's: it has "event" and no "type"
export const isAgy = (event: Record<string, unknown>) => typeof event.event === 'string' && event.type === undefined

// The step of a step_update event: a tool call when it starts (it comes again when it is done), else none
export function agyStep(event: Record<string, unknown>, parent: string): [string, string] | null {
  const u = event.step_update && typeof event.step_update === 'object' ? (event.step_update as Given) : {}
  if (u.step_type !== 'tool' || u.state !== 'ACTIVE') return null
  const info = u.tool_info && typeof u.tool_info === 'object' ? (u.tool_info as Given) : {}
  const given = info.parameters && typeof info.parameters === 'object' ? (info.parameters as Given) : {}
  const name = text(u.tool_name)
  const key = AGY_WHAT.find((k) => given[k])
  return [Object.hasOwn(AGY_KIND, name) ? AGY_KIND[name]! : cut(name.toLowerCase(), 6),
    key ? text(given[key]).replace('file://', '').replaceAll(parent + '/', '') : cut(pyJson(given), 120)]
}

// The answer's last line, for the end step; "no answer" when it has none
export const lastLine = (answer: string) => (answer.trim() ? splitlines(answer.trim()).at(-1)! : 'no answer')
