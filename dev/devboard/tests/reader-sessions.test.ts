// The other Claude Code sessions in pr-watch's development folders come from Claude Code's own session records
// (~/.claude/sessions/<pid>.json), each while its process runs: `claude agents --json` is off where Claude Code's
// disableAgentView setting is on, and the board listed none (the maintainer, 2026-10-15: "also 0 busy", under a
// Sessions card with two busy runners and "None open")
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { filesOf } from '../hooks/reader/paths.ts'
import type { Proc } from '../hooks/reader/procs.ts'
import { sessions } from '../hooks/reader/sessions.ts'
import { fakeIo, HOME, REPO, WORK } from './world.ts'

const NOW = new Date(2026, 9, 15, 2, 0)
const record = (pid: number, cwd: string, status: string, minutes: number, name = 'pr-watch-' + pid) =>
  JSON.stringify({ pid, sessionId: 's' + pid, cwd, name, kind: 'interactive', status, startedAt: NOW.getTime() - minutes * 60000 })
const proc = (pid: number, command = 'claude', secs = 86400): Proc => ({ pid: String(pid), ppid: '1', secs, command })
const NONE = { bugs: new Set<string>(), testfix: new Set<string>(), tools: new Set<string>(), rust: new Set<string>() }

const files = (dir: string) => ({
  [dir + '/500.json']: record(500, REPO, 'busy', 30, 'pr-watch-dev'),
  [dir + '/503.json']: record(503, REPO + '/dev', 'idle', 90),
  [dir + '/502.json']: record(502, WORK + '/bugs', 'waiting', 5),
  [dir + '/600.json']: record(600, HOME + '/code/service-orders', 'busy', 10),   // elsewhere: counted only
  [dir + '/700.json']: record(700, REPO, 'idle', 400),                            // its process ended
  [dir + '/800.json']: record(800, REPO, 'idle', 400),                            // its pid now another program's
  [dir + '/900.json']: '{"pid": 9',                                               // half-written
})
const TABLE = [proc(500), proc(503), proc(502), proc(600), proc(800, '/usr/bin/vim notes.txt'), proc(900)]

test('the sessions in the development folders, from the session records whose process runs', async () => {
  const io = fakeIo({ files: files(HOME + '/.claude/sessions'), now: NOW })
  const got = await sessions(io, filesOf(io), TABLE, NONE, { store: {}, read: new Set() }, true)
  expect(got.other.map((s) => [s.name, s.state, s.minutes, s.folder])).toEqual([
    ['pr-watch-dev', 'busy', 30, '~/code/pr-watch'],
    ['pr-watch-503', 'idle', 90, '~/code/pr-watch/dev'],
    ['pr-watch-502', 'waiting', 5, '~/code/pr-watch-work/bugs'],
  ])
  expect(got.elsewhere).toBe(1)
  expect(got.away?.map((s) => [s.name, s.state, s.minutes, s.folder, s.pid, s.sid])).toEqual([   // listed under its fold
    ['pr-watch-600', 'busy', 10, '~/code/service-orders', '600', 's600']])
  expect(io.ran.filter((argv) => argv.includes('agents'))).toEqual([])
})

test('CLAUDE_CONFIG_DIR holds the records when set', async () => {
  const io = fakeIo({ files: files('/cfg/sessions'), env: { CLAUDE_CONFIG_DIR: '/cfg' }, now: NOW })
  expect((await sessions(io, filesOf(io), TABLE, NONE, { store: {}, read: new Set() }, true)).other.length).toBe(3)
})

test('no records folder: none listed', async () => {
  const io = fakeIo({ now: NOW })
  expect(await sessions(io, filesOf(io), TABLE, NONE, { store: {}, read: new Set() }, true)).toEqual({ own: [], other: [], elsewhere: 0, away: [] })
})

test('a pid whose claude started after its record is another session: neither listed nor counted', async () => {
  const io = fakeIo({ files: files(HOME + '/.claude/sessions'), now: NOW })
  const later = [proc(500, 'claude', 28 * 60), proc(503, 'claude', 91 * 60), proc(502, 'claude', 5 * 60 + 50), proc(600, 'claude', 60)]
  const got = await sessions(io, filesOf(io), later, NONE, { store: {}, read: new Set() }, true)
  expect([got.other.map((s) => s.pid), got.elsewhere]).toEqual([['503', '502'], 0])   // 500: 2 min after its record; 600: 9
})

test('a name Claude Code made up shows its first request\'s words; any other name stays', async () => {
  // the maintainer, 2026-10-15: "I want normal, descriptive names/suffixes" (over pr-watch-ef and pr-watch-e0)
  const dir = HOME + '/.claude/sessions'
  const rec = (pid: number, name: string, nameSource: string) => JSON.stringify({ pid, sessionId: 's' + pid, cwd: REPO, name, nameSource,
    status: 'idle', startedAt: NOW.getTime() - 60000 })
  const said = (content: unknown, extra = {}) => JSON.stringify({ type: 'user', message: { role: 'user', content }, ...extra })
  const transcript = [JSON.stringify({ type: 'summary' }), said('<command-name>/clear</command-name>'), said('Caveat: the messages below'),
    said('ignored, meta', { isMeta: true }), said([{ type: 'text', text: 'Fix the  flaky\n tests in the gate' }]), said('later words'), '{"cut']
  const io = fakeIo({ files: { [dir + '/41.json']: rec(41, 'pr-watch-e0', 'derived'), [dir + '/42.json']: rec(42, 'release-notes', 'user'),
    [dir + '/43.json']: rec(43, 'pr-watch-ef', 'derived'), [dir + '/44.json']: rec(44, 'pr-watch-44', ''),
    [dir + '/45.json']: JSON.stringify({ pid: 45, sessionId: 's45', cwd: REPO, name: 'no start', status: 'idle' }) }, now: NOW,
  runs: (argv) => (argv[0] === '/usr/bin/head' && argv.at(-1)!.endsWith('/s41.jsonl') ? transcript.join('\n') : undefined) })
  const got = await sessions(io, filesOf(io), [41, 42, 43, 44, 45].map((pid) => proc(pid)), NONE, { store: {}, read: new Set() }, true)
  expect(got.other.map((s) => [s.name, s.byHand])).toEqual([['Fix the flaky tests in the gate', false], ['release-notes', true], ['pr-watch-ef', false],
    ['pr-watch-44', false]])                                       // 44: no nameSource, its name stays; 45: no start, not live
  expect(io.ran.filter((argv) => argv[0] === '/usr/bin/head').map((argv) => argv.at(-1)))
    .toEqual([HOME + '/.claude/projects/' + REPO.replace(/[^a-zA-Z0-9]/g, '-') + '/s41.jsonl', HOME + '/.claude/projects/-Users-dev-code-pr-watch/s43.jsonl'])
})

test("a runner's `agy -p` session is listed as its own, as a `claude -p` one is", async () => {
  const io = fakeIo({ files: {}, now: NOW })
  const live = (pid: number): Proc => ({ pid: String(pid), ppid: '1', secs: 60, command: 'node /t/runner/ts/cli.mjs live /t/sessions/1-build.txt build' })
  const table = [live(10), { pid: '11', ppid: '1', secs: 60, command: 'agy -p # Who does what' }]
  const got = await sessions(io, filesOf(io), table, NONE, { store: {}, read: new Set() }, false)
  expect(got.own.map((s) => [s.label, s.pid])).toEqual([['build', '11']])
})
