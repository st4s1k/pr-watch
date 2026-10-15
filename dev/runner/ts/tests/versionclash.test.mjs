// A tools item's rebase on main whose only clash is the board's version line (runner/ts/versionclash.ts), settled for
// real in a temp repo (clashworld.mjs): main's version bumped as the item bumped its own (minor, patch, once per
// commit), the item's other plugin.json change kept; the description clashing too, or another file: given up as
// before. Run by node's own test runner (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { test } from 'node:test'
import { clashWorld } from '../clashworld.mjs'
import { bumped, bumpOf, PLUGIN, rebaseSettled, SETTLES } from '../versionclash.ts'
import { tempDir } from './tempdir.mjs'

Object.assign(process.env, { GIT_CONFIG_GLOBAL: '/dev/null', GIT_CONFIG_NOSYSTEM: '1', GIT_AUTHOR_NAME: 't',
  GIT_AUTHOR_EMAIL: 't@t', GIT_COMMITTER_NAME: 't', GIT_COMMITTER_EMAIL: 't@t' })   // none of the Mac's git settings

const P = `dev/${PLUGIN}`                           // from the repo's root
const board = (version, about = 'The board.') =>   // the board's plugin.json
  `{\n  "name": "devboard",\n  "version": "${version}",\n  "description": "${about}"\n}\n`

// A repo whose main bumps the board to <onMain> and the item, on its own branch from the same start, to each of
// <bumps>, a commit each; <about>: the description main and the item give it. Checked out on the item
function clashing(it, start, onMain, bumps, about = {}) {
  const wt = tempDir(it, 'versionclash')
  const git = (...args) => {
    const ran = spawnSync('git', ['-C', wt, ...args], { encoding: 'utf8' })
    assert.equal(ran.status, 0, ran.stderr)
    return ran.stdout.trim()
  }
  const commit = (files, message) => {
    for (const [path, text] of Object.entries(files)) {
      mkdirSync(dirname(join(wt, path)), { recursive: true })
      writeFileSync(join(wt, path), text)
    }
    git('add', '-A')
    git('commit', '-q', '-m', message)
  }
  git('init', '-q', '-b', 'main')
  commit({ [P]: board(start), 'app/x.py': 'x\n' }, 'start')
  git('checkout', '-q', '-b', 'item')
  bumps.forEach((v, i) => commit({ [P]: board(v, about.item), [`dev/runner/new${i}.ts`]: `${i}\n`,
    ...about.files }, `item ${i}`))
  git('checkout', '-q', 'main')
  commit({ [P]: board(onMain, about.main), 'dev/README.md': 'read\n', ...about.mainFiles }, 'main')
  git('checkout', '-q', 'item')
  const said = []
  const w = clashWorld(wt, join(wt, 'dev'), 'main', (line) => said.push(line))
  return { wt, git, said, w, board: () => readFileSync(join(wt, P), 'utf8') }
}

const settledOn = (r) => {                          // rebased on main, the item's commits on it, nothing left over
  assert.equal(spawnSync('git', ['-C', r.wt, 'merge-base', '--is-ancestor', 'main', 'HEAD']).status, 0)
  assert.equal(r.git('status', '--porcelain'), '')
  assert.ok(existsSync(join(r.wt, 'dev/runner/new0.ts')) && existsSync(join(r.wt, 'dev/README.md')))
}

test('the bump an item made: minor, patch or major; none when it bumped nothing or a version is not x.y.z', () => {
  assert.equal(bumpOf('1.40.1', '1.41.0'), 1)
  assert.equal(bumpOf('1.40.1', '1.40.2'), 2)
  assert.equal(bumpOf('1.40.1', '2.0.0'), 0)
  assert.equal(bumpOf('1.41.0', '1.40.1'), -1)
  assert.equal(bumpOf('1.40.1', '1.40.1'), -1)
  assert.equal(bumpOf('', '1.0.0'), -1)
  assert.equal(bumpOf('1.0', '1.1'), -1)
  assert.equal(bumped('1.42.0', 1), '1.43.0')
  assert.equal(bumped('1.42.0', 2), '1.42.1')
  assert.equal(bumped('1.42.3', 0), '2.0.0')
})

test('only the version clashes (main 1.42.0, the item 1.40.1 → 1.41.0): it lands as 1.43.0', (it) => {
  const r = clashing(it, '1.40.1', '1.42.0', ['1.41.0'])
  assert.equal(rebaseSettled(r.w), null)
  assert.equal(r.board(), board('1.43.0'))
  settledOn(r)
  assert.equal(r.git('log', '-1', '--format=%s'), 'item 0')   // the item's own message
  assert.deepEqual(r.said, ["  only the board's version clashed with main: 1.42.0 bumped to 1.43.0, as the item " +
    'bumped its own'])
})

test('a patch bump on the item gives 1.42.1; a second commit bumping again settles again', (it) => {
  const r = clashing(it, '1.40.1', '1.42.0', ['1.40.2'])
  assert.equal(rebaseSettled(r.w), null)
  assert.equal(r.board(), board('1.42.1'))
  const two = clashing(it, '1.40.1', '1.42.0', ['1.41.0', '1.41.1'])
  assert.equal(rebaseSettled(two.w), null)
  assert.equal(two.board(), board('1.43.1'))
  settledOn(two)
  assert.equal(two.said.length, 2)
})

test("the item's own change to another line of plugin.json is kept", (it) => {
  const r = clashing(it, '1.40.1', '1.42.0', ['1.41.0'], { item: 'The item says more.' })
  assert.equal(rebaseSettled(r.w), null)
  assert.equal(r.board(), board('1.43.0', 'The item says more.'))
})

test('the description clashes too: given up as now, the item back on its own commit', (it) => {
  const r = clashing(it, '1.40.1', '1.42.0', ['1.41.0'], { main: 'Main says.', item: 'The item says.' })
  assert.deepEqual(rebaseSettled(r.w), [PLUGIN])
  assert.equal(r.board(), board('1.41.0', 'The item says.'))
  assert.equal(r.git('status', '--porcelain'), '')
  assert.equal(r.git('log', '-1', '--format=%s'), 'item 0')
  assert.deepEqual(r.said, [])
})

test("another file clashes too, pr-watch's own named from the tools root: given up as now", (it) => {
  const r = clashing(it, '1.40.1', '1.42.0', ['1.41.0'], { files: { 'app/x.py': 'item\n' },
    mainFiles: { 'app/x.py': 'main\n' } })
  assert.deepEqual(rebaseSettled(r.w)?.sort(), ['../app/x.py', PLUGIN])
  assert.equal(r.git('log', '-1', '--format=%s'), 'item 0')
})

test('a rebase that stops on the version over and over is given up', () => {
  const steps = []
  const stages = [board('1.40.1'), board('1.42.0'), board('1.41.0')]
  const w = { rebaseOnMain: () => [PLUGIN], stages: () => stages, merge: (b, m, i) => i, say: () => {},
    settle: () => (steps.push('settle'), [PLUGIN]), giveUp: () => steps.push('give up') }
  assert.deepEqual(rebaseSettled(w), [PLUGIN])
  assert.equal(steps.length, SETTLES + 1)
  assert.equal(steps.at(-1), 'give up')
})
