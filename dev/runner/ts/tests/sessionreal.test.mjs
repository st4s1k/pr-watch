// One Claude session run for real, the part alone (node runner/ts/cli.mjs session; session.ts, the real world in
// sessionworld.mjs) in a temp HOME (homekit.mjs) with a fake claude: its end file with its answer, its result and how it
// was cut (the usage limit, the network); claude's pid in its answer's .pid while it runs, claude and live side by side
// (the dev board's Pause, Stop and Watch find it so); its prompt after the charter, with the screen rule; its line in
// queue.log with what it ran on. The parts on made-up worlds: session.test.mjs and waits.test.mjs. It was
// devboard/tests/test_session.py.
// Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { readdirSync } from 'node:fs'
import { basename, join } from 'node:path'
import { test } from 'node:test'
import { afterCharter, home, read } from './homekit.mjs'

// The fake claude: its call with the pid files that name it and what runs beside it under the same parent; Claude
// Code's stream: the session id $SID (none when empty), the result $ANSWER (none when empty); $ERR on stderr
const CLAUDE = `
function extra() {
  const sessions = join(env.TOOLS, 'sessions')
  const named = readdirSync(sessions).filter((n) => n.endsWith('.pid') &&
    readFileSync(join(sessions, n), 'utf8').trim() === String(process.pid))
  const table = spawnSync('ps', ['-ax', '-o', 'ppid=,command='], { encoding: 'utf8' }).stdout.split('\\n')
  const beside = table.map((l) => l.trim()).filter((l) => l.split(/\\s+/)[0] === String(process.ppid))
    .map((l) => l.replace(/^\\d+\\s+/, ''))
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
  h.env.ANSWER = 'READY abc1234 build'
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
    assert.deepEqual([result, cut], ['READY abc1234 build', ''])
    assert.match(answer, new RegExp(`^${join(h.t, 'sessions')}/\\d{8}-\\d{6}-build\\.txt$`))
    const [call] = h.calls()
    assert.equal(call.argv[0], '-p')
    assert.ok(afterCharter(call.argv[1]).startsWith("Do the task.\n\nNothing on the maintainer's screen "))
    assert.equal(call.cwd, h.repo)
    assert.deepEqual(call.pidfiles, [basename(answer) + '.pid'])   // Pause and Stop end it by that pid
    assert.ok(call.beside.some((c) => / live \S+ build$/.test(c)), call.beside.join('\n'))
    assert.deepEqual(readdirSync(join(h.t, 'sessions')).filter((n) => n.endsWith('.pid')), [])   // gone after
    assert.match(h.log(), /  build session: READY abc1234 build · .* · opus · \w+ · workflows off\n/)
  })

test('the usage limit and the network are read from its end; no session id: not gone on with', async (it) => {
  const h = sessionHome(it)
  assert.deepEqual((await h.session('fix', 'x', { ANSWER: '', ERR: "You've hit your limit · resets 3pm" })).slice(1),
    ['', 'limited'])
  assert.ok(h.log().includes('  fix session: no result line (see '), h.log())
  assert.equal((await h.session('rebase', 'x', { ERR: 'getaddrinfo ENOTFOUND api.anthropic.com', SID: '' }))[2], 'offline')
  assert.equal(h.calls().length, 2)
})
