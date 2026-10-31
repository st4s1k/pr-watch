// /progress outside the board (run-queue.sh progress, for the progress skill): the Rust program board-window progress, built
// first, runs with the tools folder and these arguments, and its exit status comes back; a typo says how and reads nothing; a
// build that fails says its last error line and the program there is runs. The lines themselves: board-window/tests/progress.rs.
// Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join } from 'node:path'
import { test } from 'node:test'
import { fileURLToPath } from 'node:url'
import { boardRead, OLD, PROGRESS_MARK, programOf } from '../boardread.mjs'
import { main } from '../tools/progress.mjs'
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

// A tools folder whose board-window/target/release/board-window is <script> (what it was asked is kept beside it)
function folder(script) {
  const t = mkdtempSync(join(tmpdir(), 'progress.'))
  if (script !== null) {
    mkdirSync(join(t, 'board-window', 'target', 'release'), { recursive: true })
    writeFileSync(programOf(t), `#!/bin/sh\n# ${PROGRESS_MARK}\necho "$@" > "$(dirname "$0")/asked"\n${script}\n`)
    chmodSync(programOf(t), 0o755)
  }
  return t
}
const built = () => ({ status: 0, stderr: '' })

test("the program gets 'progress', the tools folder and the arguments; its status is the tool's", () => {
  const t = folder('exit 3')
  try {
    assert.equal(main(['--peek', '--all'], t, spawnSync, built), 3)
    assert.equal(readFileSync(join(dirname(programOf(t)), 'asked'), 'utf8').trim(), `progress ${t} --peek --all`)
  } finally {
    rmSync(t, { recursive: true })
  }
})

test('a build that fails says its last error line, and the program there is runs; with none, it ends with 1', () => {
  const said = []
  const was = console.error
  console.error = (line) => said.push(line)
  const broke = () => ({ status: 101, stderr: 'warning: x\nerror[E0425]: cannot find value `a`\n  --> src/a.rs:1:1\n' })
  const t = folder('exit 0')
  const none = folder(null)
  try {
    assert.equal(main([], t, spawnSync, broke), 0)
    assert.deepEqual(said, ['error[E0425]: cannot find value `a`'])
    said.length = 0
    assert.equal(main([], none, spawnSync, broke), 1)
    assert.deepEqual(said, ['error[E0425]: cannot find value `a`'])
    assert.ok(!existsSync(programOf(none)))
  } finally {
    console.error = was
    rmSync(t, { recursive: true })
    rmSync(none, { recursive: true })
  }
})

test('a program with no progress command is never run: run-queue.sh progress says so and ends with 1, a read says why', () => {
  const said = []
  const was = console.error
  console.error = (line) => said.push(line)
  const old = folder('exit 0')
  try {
    writeFileSync(programOf(old), '#!/bin/sh\necho "$@" > "$(dirname "$0")/asked"\n')   // an older build
    assert.equal(main([], old, spawnSync, built), 1)
    assert.deepEqual(said, [OLD])
    assert.deepEqual(boardRead(old), { why: OLD })
    assert.ok(!existsSync(join(dirname(programOf(old)), 'asked')), 'it was never run')
  } finally {
    console.error = was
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
