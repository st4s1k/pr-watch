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

// The answer's last line, for the end step; "no answer" when it has none
export const lastLine = (answer: string) => (answer.trim() ? splitlines(answer.trim()).at(-1)! : 'no answer')
