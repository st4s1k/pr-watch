// /progress outside the board (run-queue.sh progress, for the progress skill): node hands its words to the Rust program
// (prw-dev run progress, runner/ts/rusttool.mjs); a typo says how and reads nothing; the runner's read of the board (boardread.mjs)
// says why when the program is old or fails. The lines themselves: board-window/tests/progress.rs.
// Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { chmodSync, existsSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join } from 'node:path'
import { test } from 'node:test'
import { fileURLToPath } from 'node:url'
import { boardRead, OLD, PROGRESS_MARK, programOf } from '../boardread.mjs'
import { caseWorld, program, withEnv } from './boardkit.mjs'

const CLI = fileURLToPath(new URL('../cli.mjs', import.meta.url))

test("a typo gives the Rust program's usage line and exit 2, with nothing read", () => {
  program()
  for (const args of [['--peak'], ['stray']]) {
    const r = spawnSync(process.execPath, ['--no-warnings', CLI, 'progress', ...args], { encoding: 'utf8' })
    assert.deepEqual([r.status, r.stdout], [2, ''], args.join(' '))
    assert.match(r.stderr, /^usage: run-queue\.sh progress \[--since ISO\|--all\] \[--peek\] \[--json\] \[--tests-job PATH\] \[--log PATH\] \[--gate PATH\]/)
  }
})

test("--json has the runner's names: the room case's queues, its bug build, the tools runner, the sessions", () => {
  program()
  const w = caseWorld('room')
  try {
    const { data: d, why } = withEnv(w.env, () => boardRead(w.t))
    assert.equal(why, undefined)
    assert.equal(d.usage.week_unit, 1.4)
    assert.deepEqual([d.runner.running, d.building, d.queue.count], [true, null, 2])
    assert.deepEqual(d.bugs.building, { item: "Fix the stage line's circles", cost: 0.3 })
    assert.deepEqual(d.bugs.queue.next[0], { title: "Fix the stage line's circles", building: true, cost: 0.9, spent: 0.3 })
    assert.deepEqual(d.tools.runner, { running: false, state: 'off', item: '', stopped: null })
    assert.deepEqual(d.sessions.runner, [{ lane: 'bugs', label: 'build', cost: 0.3 }])
    assert.deepEqual(d.settings[''], { source: 'api' })
  } finally {
    rmSync(w.root, { recursive: true })
  }
})

// A tools folder whose board-window/target/release/prw-dev is <script> (what it was asked is kept beside it)
function folder(script) {
  const t = mkdtempSync(join(tmpdir(), 'progress.'))
  if (script !== null) {
    mkdirSync(join(t, 'board-window', 'target', 'release'), { recursive: true })
    writeFileSync(programOf(t), `#!/bin/sh\n# ${PROGRESS_MARK}\necho "$@" > "$(dirname "$0")/asked"\n${script}\n`)
    chmodSync(programOf(t), 0o755)
  }
  return t
}

test('a program with no progress command is never run for a read: it says why', () => {
  const old = folder('exit 0')
  try {
    writeFileSync(programOf(old), '#!/bin/sh\necho "$@" > "$(dirname "$0")/asked"\n')   // an older build
    assert.deepEqual(boardRead(old), { why: OLD })
    assert.ok(!existsSync(join(dirname(programOf(old)), 'asked')), 'it was never run')
  } finally {
    rmSync(old, { recursive: true })
  }
})

test("the last line of a program's errors is the reason, not cargo's hint after a panic", () => {
  const t = folder("echo \"thread 'main' panicked at src/a.rs:1:1:\" >&2; echo 'a file was odd' >&2; echo 'note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace' >&2; exit 101")
  try {
    assert.deepEqual(boardRead(t), { why: 'a file was odd' })
  } finally {
    rmSync(t, { recursive: true })
  }
})
