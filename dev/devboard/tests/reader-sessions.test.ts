// The runners' own sessions, listed from the process table next to their live: a `claude -p` and an `agy -p` one alike.
// The other Claude Code sessions, Clean up and the first words of a first request are the board window's own now
// (board-window/tests/sessions.rs).
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { filesOf } from '../hooks/reader/paths.ts'
import type { Proc } from '../hooks/reader/procs.ts'
import { sessions } from '../hooks/reader/sessions.ts'
import { fakeIo } from './world.ts'

const NONE = { bugs: new Set<string>(), testfix: new Set<string>(), tools: new Set<string>(), rust: new Set<string>() }

test("a runner's `agy -p` session is listed as its own, as a `claude -p` one is", async () => {
  const io = fakeIo({ files: {}, now: new Date(2026, 9, 15, 2, 0) })
  const live = (pid: number): Proc => ({ pid: String(pid), ppid: '1', secs: 60, command: 'node /t/runner/ts/cli.mjs live /t/sessions/1-build.txt build' })
  const table = [live(10), { pid: '11', ppid: '1', secs: 60, command: 'agy -p # Who does what' }]
  const got = await sessions(io, filesOf(io), table, NONE, { store: {}, read: new Set() })
  expect(got.own.map((s) => [s.label, s.pid])).toEqual([['build', '11']])
})
