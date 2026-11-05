// devboard/check.sh's verdict, which the tools runner lands an item on: every part runs unless some are named; a
// failed type check names the TypeScript version and fails the run, a failed runner test too; tsc is updated once a
// day when online, before the checks and never during one; the window's tests run by cargo; a test part that leaves a process or a folder in its temp
// folder fails the run, the process stopped, the folder deleted (node's compile cache aside); a clone with no
// .claude-plugin/types gets the repo's copy. Runs a copy of check.sh in a temp folder with made-up npm, tsc, claude
// and node first on PATH, which log each call: nothing real is installed or run. It was devboard/tests/test_check.py.
// Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { cpSync, existsSync, mkdirSync, mkdtempSync, readdirSync, realpathSync, rmSync, statSync, utimesSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { test } from 'node:test'
import { cleanEnv, read, TOOLS, write } from './homekit.mjs'

// npm: "view" says LATEST (or fails offline), "install" makes tsc that version; tsc: its version, or a type error;
// node: it runs .ts files (find_node asks), RUNNER_FAILS fails, LEAVE leaves two processes going in the part's temp
// folder (one works in it, one names it), LEAVE_DIR a folder there
const FAKE = {
  npm: `#!/bin/bash
echo "npm $*" >> "$CALLS"
case "$1" in
  view) [ -n "\${OFFLINE:-}" ] && exit 1; echo "$LATEST" ;;
  install) echo "\${3#typescript@}" > "$BIN/version" ;;
esac
`,
  tsc: `#!/bin/bash
echo "tsc $*" >> "$CALLS"
[ "$1" = --version ] && { echo "Version $(cat "$BIN/version")"; exit 0; }
[ -n "\${TYPE_ERROR:-}" ] && { echo "hooks/x.ts(1,1): error TS2322: no"; exit 1; }
exit 0
`,
  claude: '#!/bin/bash\necho "claude $*" >> "$CALLS"\n',
  cargo: '#!/bin/bash\necho "cargo $*" >> "$CALLS"\n',
  node: `#!/bin/bash
[ "$1" = -p ] && { echo strip; exit 0; }
echo "node $*" >> "$CALLS"
if [ -n "\${LEAVE:-}" ]; then
  (cd "$TMPDIR" && exec sleep 60) >/dev/null 2>&1 &
  echo $! >> "$LEAVE"
  "$REAL_NODE" -e 'setTimeout(() => {}, 60000)' "$TMPDIR/loop" >/dev/null 2>&1 &
  echo $! >> "$LEAVE"
fi
[ -n "\${LEAVE_DIR:-}" ] && { mkdir "$TMPDIR/left-x"; : > "$TMPDIR/left-x/state.json"; }
[ -n "\${NODE_CACHE:-}" ] && { mkdir "$TMPDIR/node-compile-cache"; : > "$TMPDIR/node-compile-cache/x"; }
[ -z "\${RUNNER_FAILS:-}" ]
`,
}

const alive = (pid) => {
  try {
    return process.kill(pid, 0)
  } catch {
    return false
  }
}

// A repo whose dev/ has check.sh, leftovers.sh and runner/ts.sh, an empty runner test, the strings check made up;
// the fakes in its bin/; the run's own TMPDIR. <it>: the test
function made(it) {
  const top = realpathSync(mkdtempSync(join(tmpdir(), 'check.')))
  const c = { top, root: join(top, 'dev'), bin: join(top, 'dev', 'bin'), tmp: join(top, 'tmp'), pids: [] }
  it.after(() => {
    for (const pid of c.pids) if (alive(pid)) process.kill(pid, 'SIGKILL')
    rmSync(top, { recursive: true, force: true })
  })
  write(join(top, 'tests', 'strings.sh'), '#!/bin/sh\nexit 0\n', 0o755)
  for (const f of ['check.sh', 'leftovers.sh']) cpSync(join(TOOLS, 'devboard', f), join(c.root, 'devboard', f))
  write(join(c.root, 'devboard', 'tests', 'test_ok.py'), 'import unittest\n\n\nclass Ok(unittest.TestCase):\n' +
    '    def test_ok(self):\n        pass\n')            // the readers' kept tests, made up
  write(join(c.root, 'specs', 'ts-kept.txt'), '')
  cpSync(join(TOOLS, 'runner', 'ts.sh'), join(c.root, 'runner', 'ts.sh'))
  c.runnerTest = join(c.root, 'runner', 'ts', 'tests', 'a.test.mjs')
  write(c.runnerTest, '')
  for (const [name, text] of Object.entries(FAKE)) write(join(c.bin, name), text, 0o755)
  write(join(c.bin, 'version'), '7.0.2\n')
  mkdirSync(c.tmp)
  c.calls = join(c.root, 'calls.log')
  c.mark = join(c.root, 'state', '.tsc-updated')
  c.board = join(c.root, 'devboard')
  // check.sh <args>: its exit status, what it said, the calls the fakes logged (each run's afresh)
  c.run = (args, env = {}) => {
    rmSync(c.calls, { force: true })
    const r = spawnSync('/bin/bash', [join(c.board, 'check.sh'), ...args], { encoding: 'utf8', env: { ...cleanEnv(),
      PATH: `${c.bin}:${process.env.PATH}`, BIN: c.bin, CALLS: c.calls, LATEST: '7.0.2', TMPDIR: c.tmp,
      REAL_NODE: process.execPath, CARGO: join(c.bin, 'cargo'), ...env } })
    return { code: r.status, out: r.stdout + r.stderr, calls: read(c.calls).split('\n').filter(Boolean) }
  }
  return c
}

test('every part runs unless some are named, --no-update never looks; a failed type check or runner test fails the run',
  (it) => {
    const c = made(it)
    let r = c.run(['--no-update'])
    assert.equal(r.code, 0, r.out)
    assert.deepEqual(r.calls.filter((l) => !l.startsWith('tsc --version')), [`claude plugin test ${c.board}`,
      `claude plugin test ${c.root}/settle-mod`, `tsc -p ${c.board} --noEmit`, `claude plugin validate ${c.board}`,
      `claude plugin validate ${c.root}/settle-mod`, `node --no-warnings --test ${c.runnerTest}`,
      `cargo nextest run --manifest-path ${c.root}/board-window/Cargo.toml`,
      `cargo test --doc --manifest-path ${c.root}/board-window/Cargo.toml`])
    assert.ok(r.out.includes('ok    readers') && r.out.includes('ALL BOARD CHECKS PASSED (TypeScript 7.0.2)'), r.out)
    r = c.run(['--no-update', 'runner'])
    assert.deepEqual(r.calls, [`node --no-warnings --test ${c.runnerTest}`, 'tsc --version'])
    r = c.run(['--no-update', 'types'], { TYPE_ERROR: '1' })
    assert.equal(r.code, 1)
    assert.ok(r.out.includes('FAIL  types (TypeScript 7.0.2)') && r.out.includes('error TS2322'), r.out)
    assert.ok(r.out.includes('FAILED: types'))
    r = c.run(['--no-update', 'runner'], { RUNNER_FAILS: '1' })
    assert.equal(r.code, 1)
    assert.ok(r.out.includes('FAIL  runner') && r.out.includes('FAILED: runner'), r.out)
  })

test('tsc: a newer release installed before the checks, once a day; offline nothing fetched and the checks run', (it) => {
  const c = made(it)
  let r = c.run(['types'], { OFFLINE: '1' })
  assert.equal(r.code, 0, r.out)
  assert.ok(!r.calls.some((l) => l.startsWith('npm install')) && !existsSync(c.mark))   // the next run tries again
  assert.ok(r.calls.some((l) => l.startsWith('tsc -p')))
  r = c.run(['types'], { LATEST: '7.1.0' })
  assert.ok(r.out.includes('tsc updated: 7.0.2 -> 7.1.0'), r.out)
  assert.ok(r.calls.indexOf('npm install -g typescript@7.1.0 --silent') < r.calls.indexOf(`tsc -p ${c.board} --noEmit`))
  assert.ok(r.out.includes('ALL BOARD CHECKS PASSED (TypeScript 7.1.0)'))
  r = c.run(['types'], { LATEST: '7.2.0' })        // the same day: no look at npm
  assert.ok(!r.calls.some((l) => l.startsWith('npm')))
  const old = Date.now() / 1000 - 2 * 86400
  utimesSync(c.mark, old, old)
  r = c.run(['types'], { LATEST: '7.1.0' })        // a day later: it looks; the same version installs nothing
  assert.ok(r.calls.includes('npm view typescript version --fetch-timeout=10000 --fetch-retries=0'))
  assert.ok(!r.calls.some((l) => l.startsWith('npm install')))
  assert.ok(statSync(c.mark).mtimeMs / 1000 > old + 86400)
})

test('a folder a test part leaves fails the run, named with what is in it; node\'s compile cache does not', (it) => {
  const c = made(it)
  let r = c.run(['--no-update', 'runner'], { LEAVE_DIR: '1' })
  assert.equal(r.code, 1, r.out)
  assert.ok(r.out.includes('ok    runner'))         // the tests themselves passed
  assert.ok(r.out.includes('FAIL  runner left behind'))
  assert.match(r.out, /\n {6}left in its temp folder: left-x \(state\.json\)\n/)
  assert.ok(r.out.includes('FAILED: runner-left-behind'))
  assert.deepEqual(readdirSync(c.tmp), [])           // deleted all the same
  r = c.run(['--no-update', 'runner'], { NODE_CACHE: '1' })
  assert.equal(r.code, 0, r.out)
  assert.ok(!r.out.includes('left behind'))
  assert.deepEqual(readdirSync(c.tmp), [])
})

test('a process a test part leaves fails the run and is stopped', (it) => {
  const c = made(it)
  const pids = join(c.root, 'left.pids')
  const r = c.run(['--no-update', 'runner'], { LEAVE: pids })
  c.pids.push(...read(pids).split(/\s+/).filter(Boolean).map(Number))
  assert.equal(r.code, 1, r.out)
  assert.ok(r.out.includes('FAIL  runner left behind'))
  assert.ok(r.out.includes('      a process, stopped now: sleep 60\n'), r.out)   // it works in the folder
  assert.match(r.out, /a process, stopped now: node -e setTimeout\(\(\) => \{\}, 60000\) \S+\/devboard-check\.\w+\/runner\/loop\n/)
  assert.ok(r.out.includes('FAILED: runner-left-behind'))
  assert.deepEqual(c.pids.filter(alive), [])
  assert.deepEqual(readdirSync(c.tmp), [])
})

test('a clone with no .claude-plugin/types gets the repo\'s copy, said; types Claude Code wrote are left', (it) => {
  const c = made(it)
  write(join(c.board, 'plugin-types', 'tsconfig.json'), '{}\n')
  write(join(c.board, 'plugin-types', 'claude-code', 'index.d.ts'), '// Written by Claude Code 2.1.296.\n')
  const types = join(c.board, '.claude-plugin', 'types')
  let r = c.run(['--no-update', 'types'])
  assert.equal(r.code, 0, r.out)
  assert.ok(existsSync(join(types, 'claude-code', 'index.d.ts')))
  assert.equal(read(join(types, '.gitignore')), '*\n')
  assert.ok(r.out.includes("types: none from Claude Code here; the repo's copy, from Claude Code 2.1.296"), r.out)
  rmSync(types, { recursive: true })
  write(join(types, 'tsconfig.json'), 'mine\n')
  r = c.run(['--no-update', 'types'])
  assert.equal(r.code, 0, r.out)
  assert.ok(!r.out.includes("the repo's copy"))
  assert.deepEqual(readdirSync(types), ['tsconfig.json'])
  assert.equal(read(join(types, 'tsconfig.json')), 'mine\n')
})
