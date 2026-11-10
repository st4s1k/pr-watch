// Antigravity's pure part (runner/ts/agy.ts): the model id, the arguments, the refusal and its time, the session line's
// tokens. The refusal's words are a real one (2026-10-30, tests/fixtures/agy-refused-stderr.txt).
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { test } from 'node:test'
import { AGY_GOES_ON, agyArgs, agyModel, poolsOf, quotaOf, refusalLine, refusalUntil, refused, tokensLine } from '../agy.ts'
import { RETRY } from '../session.ts'

const NOW = new Date(Date.UTC(2026, 9, 30, 18, 0, 0))
const at = (s) => Math.round(NOW.getTime() / 1000) + s
const real = readFileSync(new URL('./fixtures/agy-refused-stderr.txt', import.meta.url), 'utf8')

test('the model id: opus is Opus, fable Fable, any other Sonnet; the effort in the id, nothing above high', () => {
  for (const [model, family] of [['opus', 'opus'], ['sonnet', 'sonnet'], ['haiku', 'sonnet'], ['', 'sonnet']]) {
    for (const [effort, id] of [['low', 'low'], ['medium', 'medium'], ['high', 'high'], ['xhigh', 'high'], ['max', 'high'], ['', 'high']]) {
      assert.equal(agyModel({ model, effort, flows: '' }), `claude-${family}-5-5-${id}`)
    }
  }
  assert.equal(agyModel({ model: 'fable', effort: 'high', flows: '' }), 'claude-fable-5-2-high')
  assert.equal(agyModel(RETRY), 'claude-opus-5-5-high')
})

test('the arguments: no approvals, no slash commands, the stream; a go on adds the conversation', () => {
  const s = { model: 'sonnet', effort: 'low', flows: '' }
  const first = ['-p', 'Do it.', '--dangerously-skip-permissions', '--disable-slash-commands', '--output-format', 'stream-json',
    '--model', 'claude-sonnet-5-5-low']
  assert.deepEqual(agyArgs('Do it.', '', s), first)
  assert.deepEqual(agyArgs('Go on.', 'c-1', s), ['-p', 'Go on.', '--conversation', 'c-1', ...first.slice(2)])
})

test('a refusal is an AGY_ERROR line or a sign-in line; a network error, a Claude limit or a READY is none', () => {
  assert.ok(refused(real))
  assert.ok(refused('some noise\nAGY_ERROR: {"status":"UNAVAILABLE"}\n'))
  assert.ok(refused('Please sign in to Antigravity first\n'))
  assert.ok(!refused('getaddrinfo ENOTFOUND api.example.com\n'))
  assert.ok(!refused("You've hit your usage limit · resets 9pm\n"))
  assert.ok(!refused('READY abc1234 build\n'))
  assert.ok(!refused('redesigning the cache\nauthentication cached\nblog in progress\n'))   // words that only contain one
  assert.ok(!refused('AGY_ERROR: {"x":1}\n' + 'a\nb\nc\nd\ne\n'))             // not among the last 5 lines
  assert.equal(refusalLine(real).startsWith('AGY_ERROR:'), true)
})

test('the time of a refusal: the wait it names, a clock time, else 5 hours', () => {
  assert.equal(refusalUntil('Individual quota reached. Resets in 2h49m28s.', NOW), at(2 * 3600 + 49 * 60 + 28))
  assert.equal(refusalUntil('quota reached, retry in 2h 30m', NOW), at(2.5 * 3600))
  assert.equal(refusalUntil('try again after 3h58m', NOW), at(3 * 3600 + 58 * 60))
  const clock = new Date(refusalUntil('quota reached, resets 21:40', NOW) * 1000)       // the next 21:40 on this Mac's clock
  assert.deepEqual([clock.getHours(), clock.getMinutes()], [21, 40])
  assert.ok(clock > NOW && clock - NOW <= 24 * 3600 * 1000)
  assert.equal(refusalUntil('AGY_ERROR: {"status":"UNKNOWN"}', NOW), at(5 * 3600))
  assert.equal(refusalUntil('retry in 500ms', NOW), at(5 * 3600))             // milliseconds are no minutes
  assert.equal(refusalUntil(refusalLine(real), NOW), at(2 * 3600 + 49 * 60 + 28))
})

test('the words of a session that stopped partway, the tokens of its line', () => {
  assert.match(AGY_GOES_ON, /^A first session stopped partway: look at the folder's state, then go on\.$/)
  assert.equal(tokensLine(8562), 'Antigravity 8.6k tokens')
  assert.equal(tokensLine(950), 'Antigravity 950 tokens')
})

test('the Gemini pool rests apart from the Claude one', async (it) => {
  const { existsSync, writeFileSync } = await import('node:fs')
  const { join } = await import('node:path')
  const { agyReady, rest } = await import('../antigravity.mjs')
  const { tempDir } = await import('./tempdir.mjs')
  const dir = tempDir(it, 'agy')
  writeFileSync(join(dir, 'antigravity.on'), 'x')
  const now = new Date()
  rest(dir, Math.round(now.getTime() / 1000) + 3600, now, 'gemini')
  assert.deepEqual([agyReady(dir, now, 'gemini'), agyReady(dir, now, 'flash'), agyReady(dir, now, 'claude')], [false, true, true])
  rest(dir, Math.round(now.getTime() / 1000) + 3600, now, 'flash')
  assert.deepEqual([agyReady(dir, now, 'flash'), existsSync(join(dir, 'antigravity-flash-until'))], [false, true])
})

test('build and fix try the Claude pool then the Gemini pool on Argon (the lane effort, nothing above high); the rest Claude only', () => {
  for (const l of ['build', 'fix']) assert.deepEqual(poolsOf(l), ['claude', 'gemini'])
  for (const l of ['plan', 'groom', 'doctor', 'triage', 'docs', 'docsweep']) assert.deepEqual(poolsOf(l, { model: 'sonnet', effort: '', flows: '' }), ['claude'])
  for (const l of ['docsweep', 'triage']) assert.deepEqual(poolsOf(l, { model: 'gemini-3.8-flash', effort: '', flows: '' }), ['flash'])
  assert.deepEqual(poolsOf('groom', { model: 'gemini-3.8-flash', effort: '', flows: '' }), ['claude'])
  assert.equal(agyModel({ model: 'gemini-3.8-flash', effort: 'max', flows: '' }, 'flash'), 'gemini-3.8-flash-high')
  assert.equal(agyModel({ model: 'gemini-3.8-flash', effort: 'max', flows: '' }, 'gemini'), 'gemini-4-argon-high')   // Argon's pool is always Argon
  for (const [effort, id] of [['low', 'low'], ['medium', 'medium'], ['high', 'high'], ['max', 'high'], ['', 'high']]) {
    assert.equal(agyModel({ model: 'opus', effort, flows: '' }, 'gemini'), `gemini-4-argon-${id}`)
  }
})

test('the last quota read: the pool\'s limit with least left; disabled, old or none reads give null (2026-11-04)', () => {
  const out = 'Claude and GPT models\tWeekly Limit Remaining\t0%\t2026-11-06T16:41:42Z\nClaude and GPT models\tFive Hour Limit Remaining\tdisabled\t\n'
    + 'Gemini 4 Argon\tGemini 4 Argon Weekly Limit\t5%\t2026-11-11T00:17:49Z\n'
  const now = new Date('2026-11-04T03:45:00Z')
  const read = (at, o = out) => JSON.stringify({ at: Date.parse(at) / 1000, ok: true, out: o })
  assert.deepEqual(quotaOf(read('2026-11-04T03:43:00Z'), 'gemini', now), { percent: 5, of: 'the week', until: Date.parse('2026-11-11T00:17:49Z') / 1000 })
  assert.equal(quotaOf(read('2026-11-04T03:43:00Z'), 'claude', now)?.percent, 0)
  assert.equal(quotaOf(read('2026-11-04T03:25:00Z'), 'gemini', now), null)                        // 20 minutes old
  assert.equal(quotaOf(read('2026-11-04T03:43:00Z', 'Gemini 4 Argon\tx Weekly Limit\tdisabled\t\n'), 'gemini', now), null)
  assert.equal(quotaOf('', 'gemini', now), null)
  const flash = out + 'Gemini Models\tWeekly Limit Remaining\t98%\t2026-11-11T00:00:00Z\nGemini Models\tFive Hour Limit Remaining\t99%\t2026-11-04T08:00:00Z\n'
  assert.equal(quotaOf(read('2026-11-04T03:43:00Z', flash), 'flash', now)?.percent, 98)   // Flash has its own family; Argon at 5 % does not hold it (2026-11-08)
  assert.equal(quotaOf(read('2026-11-04T03:43:00Z', flash), 'gemini', now)?.percent, 5)
})

test('a wait until Wed 11 Nov 02:17 ends at Sat 7 Nov 02:49 when the quota read shows Argon at 100 % left; a spent pool keeps its wait', async (it) => {
  const { existsSync, utimesSync, writeFileSync } = await import('node:fs')
  const { join } = await import('node:path')
  const { agyReady } = await import('../antigravity.mjs')
  const { tempDir } = await import('./tempdir.mjs')
  const dir = tempDir(it, 'agy-stale')
  const secs = (stamp) => Date.parse(stamp) / 1000
  const now = new Date('2026-11-07T02:49:00Z')
  writeFileSync(join(dir, 'antigravity.on'), 'x')
  for (const name of ['antigravity-gemini-until', 'antigravity-until']) {
    writeFileSync(join(dir, name), `${secs('2026-11-11T02:17:00Z')}\n`)
    utimesSync(join(dir, name), secs('2026-11-06T13:36:00Z'), secs('2026-11-06T13:36:00Z'))
  }
  const out = 'Claude and GPT models\tWeekly Limit Remaining\t0%\t2026-11-13T16:41:42Z\n'
    + 'Gemini 4 Argon\tGemini 4 Argon Weekly Limit\t100%\t2026-11-14T00:54:15Z\n'
  writeFileSync(join(dir, '.progress-quota.json'), JSON.stringify({ at: secs('2026-11-07T02:48:00Z'), ok: true, out }))
  assert.deepEqual([agyReady(dir, now, 'gemini'), agyReady(dir, now, 'claude')], [true, false])
  assert.deepEqual([existsSync(join(dir, 'antigravity-gemini-until')), existsSync(join(dir, 'antigravity-until'))], [false, true])
})

test('a wait written after the quota read stays, and so does one under an old read', async (it) => {
  const { utimesSync, writeFileSync } = await import('node:fs')
  const { join } = await import('node:path')
  const { agyReady } = await import('../antigravity.mjs')
  const { tempDir } = await import('./tempdir.mjs')
  const dir = tempDir(it, 'agy-stale2')
  const secs = (stamp) => Date.parse(stamp) / 1000
  writeFileSync(join(dir, 'antigravity.on'), 'x')
  const argon = 'Gemini 4 Argon\tGemini 4 Argon Weekly Limit\t100%\t2026-11-14T00:54:15Z\n'
  const wait = (written) => {
    writeFileSync(join(dir, 'antigravity-gemini-until'), `${secs('2026-11-11T02:17:00Z')}\n`)
    utimesSync(join(dir, 'antigravity-gemini-until'), secs(written), secs(written))
  }
  writeFileSync(join(dir, '.progress-quota.json'), JSON.stringify({ at: secs('2026-11-07T02:48:00Z'), ok: true, out: argon }))
  wait('2026-11-07T02:48:30Z')                                              // the refusal came after the read
  assert.equal(agyReady(dir, new Date('2026-11-07T02:49:00Z'), 'gemini'), false)
  wait('2026-11-06T13:36:00Z')                                              // the read is 20 minutes old by now
  assert.equal(agyReady(dir, new Date('2026-11-07T03:08:00Z'), 'gemini'), false)
})
