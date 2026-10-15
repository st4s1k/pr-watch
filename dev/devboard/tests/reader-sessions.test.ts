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
const proc = (pid: number, command = 'claude'): Proc => ({ pid: String(pid), ppid: '1', secs: 60, command })
const NONE = { bugs: new Set<string>(), tools: new Set<string>() }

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
  expect(io.ran.filter((argv) => argv.includes('agents'))).toEqual([])
})

test('CLAUDE_CONFIG_DIR holds the records when set', async () => {
  const io = fakeIo({ files: files('/cfg/sessions'), env: { CLAUDE_CONFIG_DIR: '/cfg' }, now: NOW })
  expect((await sessions(io, filesOf(io), TABLE, NONE, { store: {}, read: new Set() }, true)).other.length).toBe(3)
})

test('no records folder: none listed', async () => {
  const io = fakeIo({ now: NOW })
  expect(await sessions(io, filesOf(io), TABLE, NONE, { store: {}, read: new Set() }, true)).toEqual({ own: [], other: [], elsewhere: 0 })
})
