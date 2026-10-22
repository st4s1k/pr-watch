// Follows a runner's Claude session live, in a terminal window of its own: the dev board's Session on an In flight
// card, or a click on a runner's name in Sessions, opens one (the maintainer, 2026-10-13: "a [ Session ] button for
// inflight that opens a terminal window that I can watch, how it thinks, what it does"). Its transcript is found from
// the session's pid (~/.claude/sessions/<pid>.json names it); what is there is shown first, then each step as it comes:
// its words, its thinking when the transcript keeps it (Claude Code mostly keeps it empty), each tool in one line (an
// edit with its change), each result cut after its first lines. Once the session's process is gone the window says so
// and stays until Enter. Ctrl+C or ⌘W close the window alone: it only reads the transcript, the session goes on.
//
//     run-queue.sh follow <pid> [<label>]      the window named "Session · <label> · pid <pid>"
//
//   18:31 claude  I will fix the read.
//   18:31 run     tests/run.sh test_x
//                 ok
//   18:32 edit    /w/a.py
//                 - a = 1
//                 + a = 2
//
// Pure: a transcript entry in lines; tools/follow.mjs finds the transcript, reads it as it grows and draws the window.
import { hm, iso } from '../../devboard/hooks/reader/clock.ts'
import { KIND } from './live.ts'              // the same words as the board's Watch
import { pyJson, pyStr } from './pyform.ts'
import { cut } from './queuefile.ts'

export const DIM = '\x1b[2m'
export const BOLD = '\x1b[1m'
export const CYAN = '\x1b[36m'
export const RED = '\x1b[31m'
export const END = '\x1b[0m'
export const PAD = ' '.repeat(14)                  // under the time and the word: "18:31 claude  "
export const RESULT_LINES = 6                      // a result's first lines; the rest counted
export const EDIT_LINES = 12                       // an edit's lines on each side
export const IDLE = 3.0                            // seconds with nothing new before the end is said

type Given = Record<string, unknown>
const text = (v: unknown) => (v === undefined || v === null ? '' : pyStr(v))
const record = (v: unknown): Given => (v && typeof v === 'object' && !Array.isArray(v) ? (v as Given) : {})
const rstripNl = (t: string) => t.replace(/\n+$/, '')

// The step's time, this Mac's: "18:31"; "" when the entry has none
export function clock(entry: Given) {
  const at = typeof entry.timestamp === 'string' ? iso(entry.timestamp) : null
  return at ? hm(at) : ''
}

// Lines of <said>: the first after the time and the word, the rest under it
export function block(at: string, word: string, said: string, colour = '') {
  const rows = rstripNl(said).split('\n')
  const close = colour ? END : ''
  const first = at.padEnd(5) + ' ' + word.padEnd(7) + ' '
  return [first + colour + rows[0] + close, ...rows.slice(1).map((r) => PAD + colour + r + close)]
}

const more = (n: number) => PAD + DIM + `… ${n} more lines` + END

// A tool's line: its word (live's) and what it works on; an edit with its change
export function tool(at: string, name: string, args: Given) {
  const word = Object.hasOwn(KIND, name) ? KIND[name]! : cut(name.toLowerCase(), 7)
  if (name === 'Bash') return block(at, word, text(args.command), BOLD)
  if (['Read', 'Write', 'Edit', 'MultiEdit', 'NotebookEdit'].includes(name)) {
    const lines = block(at, word, text('file_path' in args ? args.file_path : args.notebook_path), BOLD)
    if (name === 'Edit') {
      for (const [sign, said] of [['- ', text(args.old_string)], ['+ ', text(args.new_string)]] as const) {
        const rows = said.split('\n')
        lines.push(...rows.slice(0, EDIT_LINES).map((r) => PAD + (sign === '- ' ? RED : CYAN) + sign + r + END))
        if (rows.length > EDIT_LINES) lines.push(more(rows.length - EDIT_LINES))
      }
    }
    if (name === 'Write') lines[lines.length - 1] += DIM + ` (${text(args.content).split('\n').length} lines)` + END
    return lines
  }
  const what = args.pattern || args.description || args.url || args.query || ''
  return block(at, word, what ? text(what) : cut(pyJson(args), 200), BOLD)
}

// A result's first lines, dim (an error red, led by ✕), and how many more
export function result(content: unknown, error: unknown) {
  const said = typeof content === 'string' ? content : (Array.isArray(content) ? content : []).map(record)
    .filter((c) => c.type === 'text').map((c) => text(c.text)).join('\n')
  const rows = said.trim() ? rstripNl(said).split('\n') : []
  if (error) {
    const red = rows.slice(0, RESULT_LINES).map((r) => PAD + RED + '✕ ' + r + END)
    return red.length ? red : [PAD + RED + '✕' + END]
  }
  const lines = rows.slice(0, RESULT_LINES).map((r) => PAD + DIM + r + END)
  if (rows.length > RESULT_LINES) lines.push(more(rows.length - RESULT_LINES))
  return lines
}

// One transcript entry in lines: the prompt (one line), Claude's words and thinking, each tool and each result
export function linesOf(entry: Given): string[] {
  const content = record(entry.message).content
  const at = clock(entry)
  if (entry.type === 'user' && typeof content === 'string') {
    const rows = rstripNl(content).split('\n')
    return [at.padEnd(5) + ' prompt  ' + rows[0] + DIM + ` (${rows.length} lines)` + END]
  }
  const out: string[] = []
  for (const p of Array.isArray(content) ? content : []) {
    const part = record(p)
    if (part.type === 'text' && text(part.text).trim()) out.push(...block(at, 'claude', text(part.text), CYAN))
    else if (part.type === 'thinking' && text(part.thinking).trim()) out.push(...block(at, 'think', text(part.thinking), DIM))
    else if (part.type === 'tool_use') out.push(...tool(at, text(part.name), record(part.input)))
    else if (part.type === 'tool_result') out.push(...result(part.content, part.is_error))
  }
  return out
}

// The window's title, set by the terminal's own escape (OSC 0): "Session · build · pid 97811"
export const title = (pid: string, label: string) => '\x1b]0;Session · ' + (label ? label + ' · ' : '') + 'pid ' + pid + '\x07'
