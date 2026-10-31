// A runner session's stream as live turns it into steps (runner/ts/live.ts, tools/live.mjs): one line per step, on the
// screen, in live.log and beside the answer (<answer>.live), its session id (.sid), the model and effort of Claude
// Code's init event (.model, .effort: the board's "default (Opus 5.5)", hooks/reader/defaultmodel.ts) and its final
// answer; and its command line as the board and the watchdog find a runner session by (reader/procs.ts). A temp
// folder, a made-up stream: nothing real is read. Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { existsSync, readFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { test } from 'node:test'
import { labels, sessionsIn } from '../../../devboard/hooks/reader/procs.ts'
import { follow } from '../tools/live.mjs'
import { tempDir } from './tempdir.mjs'

const said = (...blocks) => JSON.stringify({ type: 'assistant', session_id: 's1', message: { content: blocks } })
const STREAM = [
  JSON.stringify({ type: 'system', subtype: 'init', session_id: 's1', model: 'claude-opus-5-5', effort: 'xhigh' }),
  'not json',
  said({ type: 'text', text: '  I will   fix\n the read. ' }, { type: 'tool_use', name: 'Read', input: { file_path: '/w/pr-watch/dev/a.py' } }),
  said({ type: 'tool_use', name: 'Bash', input: { command: 'ls -la', description: 'List files' } },
    { type: 'tool_use', name: 'Grep', input: { pattern: 'foo', path: '/x' } }, { type: 'tool_use', name: 'NotebookEditor', input: { a: 1 } }),
  said({ type: 'text', text: 'x'.repeat(200) }),
  JSON.stringify({ type: 'result', result: 'Done.\n\nREADY abc build\n', session_id: 's1' }),
]

test("each step in one line, beside the answer and in live.log; the session id, the init event's model and effort, the answer", async (it) => {
  const d = tempDir(it, 'live')
  const answer = join(d, '20261007-010000-build.txt')
  const screen = []
  await follow(STREAM, answer, 'build', { live: join(d, 'live.log'), parent: '/w', print: (l) => screen.push(l),
    clock: () => new Date(2026, 9, 7, 0, 31) })
  const steps = ['00:31 start  build session', '00:31 note   I will fix the read.', '00:31 read   pr-watch/dev/a.py',
    '00:31 run    List files', '00:31 search foo /x', '00:31 notebo {"a": 1}', `00:31 note   ${'x'.repeat(149)}…`,
    '00:31 end    READY abc build']
  assert.deepEqual(screen, steps)
  assert.equal(readFileSync(answer + '.live', 'utf8'), steps.join('\n') + '\n')
  assert.equal(readFileSync(join(d, 'live.log'), 'utf8'), steps.join('\n') + '\n')
  assert.deepEqual(['.sid', '.model', '.effort', ''].map((x) => readFileSync(answer + x, 'utf8')),
    ['s1\n', 'claude-opus-5-5\n', 'xhigh\n', 'Done.\n\nREADY abc build\n\n'])
})

test('a stream with no result: an empty answer, the end says so', async (it) => {
  const d = tempDir(it, 'live')
  const answer = join(d, 'x-fix.txt')
  const screen = []
  await follow([], answer, 'fix', { live: join(d, 'live.log'), parent: '/w', print: (l) => screen.push(l) })
  assert.equal(readFileSync(answer, 'utf8'), '\n')
  assert.match(screen.at(-1), /^\d\d:\d\d end {4}no answer$/)
})

test("live's command line names the session for the board and the watchdog: its answer file and its label", () => {
  const table = [{ pid: '102', ppid: '101', secs: 60, command: '/opt/homebrew/bin/node --no-warnings /t/runner/ts/cli.mjs live /t/sessions/1-build.txt build' },
    { pid: '103', ppid: '101', secs: 60, command: 'claude -p # Who does what' }]
  assert.deepEqual([...labels(table)], [['101', 'build']])
  assert.deepEqual(sessionsIn(table, new Set(['102'])), [{ answer: '/t/sessions/1-build.txt', label: 'build' }])
})

test("an Antigravity stream (a real one, 2026-10-30): a step line per tool, its conversation id, the answer and its tokens", async (it) => {
  const d = tempDir(it, 'live')
  const answer = join(d, 'x-build.txt')
  const screen = []
  const lines = readFileSync(new URL('./fixtures/agy-stream.jsonl', import.meta.url), 'utf8').split('\n')
  await follow(lines, answer, 'build', { live: join(d, 'live.log'), parent: dirname(JSON.parse(lines[0]).init.cwd),
    print: (l) => screen.push(l), clock: () => new Date(2026, 9, 30, 20, 0) })
  assert.deepEqual(screen, ['20:00 start  build session', '20:00 run    echo hi', '20:00 read   dev/README.md',
    '20:00 end    ready'])
  assert.equal(readFileSync(answer + '.sid', 'utf8'), JSON.parse(lines[0]).conversation_id + '\n')
  const result = JSON.parse(lines.filter(Boolean).at(-1)).result
  assert.equal(readFileSync(answer, 'utf8'), result.response + '\n')
  assert.equal(readFileSync(answer + '.tokens', 'utf8'), result.usage.total_tokens + '\n')
})

test("an Antigravity refusal (a real one) is a stream with an empty answer and no tokens line needed", async (it) => {
  const d = tempDir(it, 'live')
  const answer = join(d, 'x-build.txt')
  const lines = readFileSync(new URL('./fixtures/agy-refused.jsonl', import.meta.url), 'utf8').split('\n')
  await follow(lines, answer, 'build', { live: join(d, 'live.log'), parent: '/w', print: () => {} })
  assert.equal(readFileSync(answer, 'utf8'), '\n')
  assert.equal(readFileSync(answer + '.sid', 'utf8'), JSON.parse(lines[0]).conversation_id + '\n')
})

test("an Antigravity stream's tokens grow with each step: the board's row says what it cost so far", async (it) => {
  const d = tempDir(it, 'live')
  const answer = join(d, 'x-build.txt')
  const lines = readFileSync(new URL('./fixtures/agy-stream.jsonl', import.meta.url), 'utf8').split('\n').filter(Boolean)
  const seen = []                                     // .tokens after each line was taken, each new value once
  async function* stream() {
    for (const line of lines) {
      yield line
      const now = existsSync(answer + '.tokens') ? readFileSync(answer + '.tokens', 'utf8').trim() : null
      if (seen.at(-1) !== now) seen.push(now)
    }
  }
  await follow(stream(), answer, 'build', { live: join(d, 'live.log'), parent: dirname(JSON.parse(lines[0]).init.cwd), print: () => {} })
  assert.deepEqual(seen, ['0', '9408', '18953', '28638'])           // the steps sum to the result's total
  assert.equal(readFileSync(answer + '.tokens', 'utf8'), '28638\n')
})
