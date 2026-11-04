// One Claude session run for real, the part alone (node runner/ts/cli.mjs session; session.ts, the real world in
// sessionworld.mjs) in a temp HOME (homekit.mjs) with a fake claude: its end file with its answer, its result and how it
// was cut (the usage limit, the network); claude's pid in its answer's .pid while it runs, claude and live side by side
// (the dev board's Pause, Stop and Watch find it so); its prompt after the charter, with the screen rule; its line in
// queue.log with what it ran on. The parts on made-up worlds: session.test.mjs and waits.test.mjs. It was
// devboard/tests/test_session.py.
// Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { readdirSync, readFileSync } from 'node:fs'
import { basename, join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { test } from 'node:test'
import { afterCharter, home, read, write } from './homekit.mjs'

// The fake claude: its call with the pid files that name it and what runs beside it under the same parent; Claude
// Code's stream: the session id $SID (none when empty), the result $ANSWER (none when empty); $ERR on stderr
const CLAUDE = `
function extra() {
  const sessions = join(env.TOOLS, 'sessions')
  const named = readdirSync(sessions).filter((n) => n.endsWith('.pid') &&
    readFileSync(join(sessions, n), 'utf8').trim() === String(process.pid))
  let beside = []
  for (let i = 0; i < 300; i++) {   // under load live may not have started yet: look again for up to 30 s
    // the whole table: the Mac's can pass node's 1 MB default, cutting the newest processes, live among them
    const table = spawnSync('ps', ['-ax', '-o', 'ppid=,command='], { encoding: 'utf8', maxBuffer: 256 * 1024 * 1024 })
      .stdout.split('\\n')
    beside = table.map((l) => l.trim()).filter((l) => l.split(/\\s+/)[0] === String(process.ppid))
      .map((l) => l.replace(/^\\d+\\s+/, ''))
    if (beside.some((c) => / live \\S+ \\S+$/.test(c))) break
    Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, 100)
  }
  return { pidfiles: named, beside }
}
const sid = env.SID ?? 's1'
console.log(JSON.stringify({ type: 'system', subtype: 'init', ...(sid ? { session_id: sid } : {}) }))
if (env.ANSWER) console.log(JSON.stringify({ type: 'result', result: env.ANSWER, ...(sid ? { session_id: sid } : {}) }))
if (env.ERR) process.stderr.write(env.ERR + '\\n')
process.exit(0)
`

function sessionHome(it) {
  const h = home(it)
  h.claude(CLAUDE)
  h.env.ANSWER = 'READY - build'
  // The part session in ~/Workspace/pr-watch: its end file's three lines (its answer file, its result, how it was
  // cut: limited, offline)
  h.session = async (label, prompt = 'x', env = {}) => {
    const end = join(h.home, 'end')
    const r = await h.part(['session', label, h.repo, end, prompt], { env })
    assert.equal(r.code, 0, r.out + r.err + h.log() + h.errs())
    return [...read(end).split('\n'), '', ''].slice(0, 3)
  }
  return h
}

test('a session ends with its result and answer; its pid written while it runs, beside live; its prompt after the charter',
  async (it) => {
    const h = sessionHome(it)
    const [answer, result, cut] = await h.session('build', 'Do the task.')
    assert.deepEqual([result, cut], ['READY - build', ''])
    assert.match(answer, new RegExp(`^${join(h.t, 'sessions')}/\\d{8}-\\d{6}-build\\.txt$`))
    const [call] = h.calls()
    assert.equal(call.argv[0], '-p')
    assert.ok(afterCharter(call.argv[1]).startsWith("Do the task.\n\nNothing on the maintainer's screen "))
    assert.equal(call.cwd, h.repo)
    assert.deepEqual(call.pidfiles, [basename(answer) + '.pid'])   // Pause and Stop end it by that pid
    assert.ok(call.beside.some((c) => / live \S+ build$/.test(c)), call.beside.join('\n'))
    assert.deepEqual(readdirSync(join(h.t, 'sessions')).filter((n) => n.endsWith('.pid')), [])   // gone after
    assert.match(h.log(), /  build session: READY - build · .* · opus · \w+ · workflows off\n/)
  })

test('the usage limit and the network are read from its end; no session id: not gone on with', async (it) => {
  const h = sessionHome(it)
  assert.deepEqual((await h.session('fix', 'x', { ANSWER: '', ERR: "You've hit your limit · resets 3pm" })).slice(1),
    ['', 'limited'])
  assert.ok(h.log().includes('  fix session: no result line (see '), h.log())
  assert.equal((await h.session('rebase', 'x', { ERR: 'getaddrinfo ENOTFOUND api.anthropic.com', SID: '' }))[2], 'offline')
  assert.equal(h.calls().length, 2)
})

// The fake agy: its call with the pid files that name it; AGY_MODE: stream (a real stream, tests/fixtures/agy-stream.jsonl,
// its answer a READY line), refuse (a real refusal, 2026-10-30: its stream, its stderr, exit 3) or silence (no output)
const AGY = `
function extra() {
  const sessions = join(env.TOOLS, 'sessions')
  const named = readdirSync(sessions).filter((n) => n.endsWith('.pid') &&
    readFileSync(join(sessions, n), 'utf8').trim() === String(process.pid))
  return { pidfiles: named, stdin: readFileSync('/dev/stdin', 'utf8') }
}
const fixtures = env.AGY_FIXTURES
if (env.AGY_MODE === 'stream') {
  for (const line of readFileSync(join(fixtures, 'agy-stream.jsonl'), 'utf8').split('\\n').filter(Boolean)) {
    const event = JSON.parse(line)
    if (event.event === 'result') event.result.response = 'READY - build\\n'
    console.log(JSON.stringify(event))
  }
}
if (env.AGY_MODE === 'refuse') {
  process.stdout.write(readFileSync(join(fixtures, 'agy-refused.jsonl'), 'utf8'))
  process.stderr.write(readFileSync(join(fixtures, 'agy-refused-stderr.txt'), 'utf8'))
  process.exit(3)
}
process.exit(0)
`

function agyHome(it) {
  const h = sessionHome(it)
  h.agy(AGY)
  h.env.AGY_FIXTURES = fileURLToPath(new URL('./fixtures/', import.meta.url))
  write(h.state('sessions.json'), JSON.stringify({ '': { plan: { model: 'opus' }, build: { model: 'opus', effort: 'max' }, source: 'antigravity' } }))
  write(h.state('antigravity.on'), 'x')
  h.fixture = (name) => readFileSync(join(h.env.AGY_FIXTURES, name), 'utf8')
  return h
}

test('a session on Antigravity runs agy in the folder, its pid beside live, no input, its conversation id and answer kept', async (it) => {
  const h = agyHome(it)
  const [answer, result, cut] = await h.session('build', 'Do the task.', { AGY_MODE: 'stream' })
  assert.deepEqual([result, cut], ['READY - build', ''])
  const [call] = h.calls()
  assert.equal(call.bin, 'agy')
  assert.equal(call.cwd, h.repo)
  assert.deepEqual(call.argv.slice(2, 4), ['--dangerously-skip-permissions', '--disable-slash-commands'])
  assert.deepEqual(call.argv.slice(-2), ['--model', 'claude-opus-5-5-high'])
  assert.ok(call.argv[1].endsWith('\n\n' + read(join(h.t, 'runner', 'prompt-agy.md'))))   // the agy note after the task
  assert.equal(call.stdin, '')                                       // its input is /dev/null: nothing waits for a key
  assert.deepEqual(call.pidfiles, [basename(answer) + '.pid'])
  assert.equal(read(answer + '.sid').trim(), JSON.parse(h.fixture('agy-stream.jsonl').split('\n')[0]).conversation_id)
  assert.match(h.log(), /  build session: READY - build · Antigravity \d+(\.\dk)? tokens · opus · max · workflows off\n/)
})

test('Antigravity refused (its real words): the same task goes on Argon, then Claude, at once, the wait written, said once', async (it) => {
  const h = agyHome(it)
  const [, result] = await h.session('build', 'Do the task.', { AGY_MODE: 'refuse' })
  assert.equal(result, 'READY - build')                            // the fake claude answered
  const [first, second, third] = h.calls()
  assert.deepEqual([first.bin, second.bin, third.bin], ['agy', 'agy', undefined])   // Claude models, Argon, then Claude Code (e1a6c43aa)
  assert.deepEqual(second.argv.slice(-2), ['--model', 'gemini-4-argon-high'])
  assert.ok(third.argv[1].startsWith("A first session stopped partway: look at the folder's state, then go on.\n\n"))
  assert.ok(third.argv[1].includes('Do the task.') && !third.argv.includes('--resume'))
  const until = Number(read(h.state('antigravity-until')))
  assert.ok(until > Date.now() / 1000 + 2.5 * 3600 && until < Date.now() / 1000 + 3 * 3600, String(until))   // "Resets in 2h49m"
  assert.match(h.log(), /  Antigravity's Claude models refused: AGY_ERROR: .*Resets in 2h49m28s.* · back (at \d\d:\d\d|\w{3} \d{1,2} \w{3} \d\d:\d\d)\n/)
  assert.ok(!h.log().includes('cut off'))
})

test('Antigravity ending with nothing at all: Argon, then Claude, take the task at once, no wait written, a miss counted', async (it) => {
  const h = agyHome(it)
  const [, result] = await h.session('build', 'Do the task.', { AGY_MODE: 'silence' })
  assert.equal(result, 'READY - build')
  assert.deepEqual(h.calls().map((c) => c.bin), ['agy', 'agy', undefined])
  assert.deepEqual([h.there('antigravity-until'), read(h.state('antigravity-misses')).trim()], [false, '1'])
})
