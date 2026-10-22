// ship-docs on real git (runner/ts/shipdocsworld.mjs, builddiff.mjs): what the build adds, not committed yet, staged
// or not, is read; what the item before committed is not (an item is built on it while it is tested). Odd names and a
// git setting that changes the diff's names do not hide a line; a form feed is no line end; a font is no text. Then
// the tool itself (run-queue.sh ship-docs) on a build folder with the repo's own writing-std check. The checks' rules on a
// made-up folder: shipdocs.test.mjs. Run by node's own test runner:
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { copyFileSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { test } from 'node:test'
import { added } from '../builddiff.mjs'
import { handRefusal } from '../handcheck.ts'
import { shipDocsWorld } from '../shipdocsworld.mjs'
import { tempDir } from './tempdir.mjs'

const CLI = fileURLToPath(new URL('../cli.mjs', import.meta.url))
const CHECK = fileURLToPath(new URL('../../../../skills/writing-std/check.py', import.meta.url))   // the repo's own
const GIT = { ...process.env, GIT_AUTHOR_NAME: 't', GIT_AUTHOR_EMAIL: 't@t', GIT_COMMITTER_NAME: 't', GIT_COMMITTER_EMAIL: 't@t' }
const ROWS = '.row { display: flex; }\n.row .name { cursor: default; }\n'   // committed before the build
const PNG = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 0])

// A git folder that stands for ../pr-watch-work/dev, its base committed
function built(t, folder = 'dev') {
  const wt = join(tempDir(t, 'shipdocs'), 'pr-watch-work', folder)
  const write = (name, data) => {
    mkdirSync(dirname(join(wt, name)), { recursive: true })
    writeFileSync(join(wt, name), data)
  }
  const git = (...args) => assert.equal(spawnSync('git', ['-C', wt, ...args], { env: GIT }).status, 0, args.join(' '))
  write('dashboard/ui/rows/rows.css', ROWS)
  write('dashboard/vendor/xterm.css', '.xterm { cursor: text; }\n')
  mkdirSync(wt, { recursive: true })
  git('init', '-q')
  git('add', '-A')
  git('commit', '-qm', 'base')
  return { wt, write, git }
}

test('the lines a build adds: changed, new and staged files, odd names, a form feed; not a font, not a committed line', (t) => {
  const { wt, write, git } = built(t)
  write('dashboard/ui/my rows [2]/rows.css', '.a { color: red; }\n')
  write('dashboard/ui/old/old.css', '.old { cursor: pointer; }\n')   // the item before set the hand: committed
  git('add', '-A')
  git('commit', '-qm', 'the item before')
  write('dashboard/ui/rows/rows.css', ROWS + 'button { color: red; }\nbutton:hover { cursor: pointer; }\n')
  write('dashboard/ui/my rows [2]/rows.css', '.a { color: red; }\n.b { cursor: pointer; }\n')
  write('dashboard/ui/pick/pick.js', 'const css = `\n  .pick{cursor:pointer}\n`;\n')
  write('dashboard/index.html', '<style>\n.tile { CURSOR : Pointer; }\n</style>\n')
  git('add', 'dashboard/index.html')
  write('dashboard/ui/new/new.css', '.c {}\f\n.d { cursor: pointer; }\n')
  write('dashboard/fonts/face.woff2', Buffer.from('wOF2\0cursor: pointer\0'))
  write('dashboard/vendor/xterm.css', '.xterm .link { cursor: pointer; }\n')
  write('mockups/rows/extra.css', '.row { cursor: pointer; }\n')
  assert.equal(handRefusal(added(wt, 'dashboard/')).split('again:\n  ')[1], [
    'dashboard/index.html:2: .tile { CURSOR : Pointer; }',
    'dashboard/ui/my rows [2]/rows.css:2: .b { cursor: pointer; }',
    'dashboard/ui/new/new.css:2: .d { cursor: pointer; }',
    'dashboard/ui/pick/pick.js:2: .pick{cursor:pointer}',
    'dashboard/ui/rows/rows.css:4: button:hover { cursor: pointer; }'].join('\n  '))
})

test("a git setting that changes the diff's names does not hide a line; a build that adds no hand has none", (t) => {
  const { wt, write, git } = built(t)
  git('config', 'diff.noprefix', 'true')
  git('config', 'diff.renames', 'copies')
  write('dashboard/ui/rows/rows.css', ROWS + 'button { cursor: pointer; }\n')
  write('dashboard/ui/copy/rows.css', ROWS + 'a { cursor: pointer; }\n')
  git('add', '-A')
  assert.deepEqual(added(wt, 'dashboard/').map(([name, n]) => `${name}:${n}`).sort(),
    ['dashboard/ui/copy/rows.css:1', 'dashboard/ui/copy/rows.css:2', 'dashboard/ui/copy/rows.css:3', 'dashboard/ui/rows/rows.css:3'])
  const clean = built(t)
  clean.write('dashboard/ui/rows/rows.css', ROWS + '.row .grip { cursor: grab; }\n')
  assert.equal(handRefusal(added(clean.wt, 'dashboard/')), null)
})

test("the build's side-by-side pictures: new or staged tests/looks PNGs; not a text file, not one committed before", (t) => {
  const { wt, write, git } = built(t)
  write('tests/looks/rules.png', PNG)
  git('add', '-A')
  git('commit', '-qm', 'the item before')
  const w = shipDocsWorld(wt)
  assert.deepEqual(w.pictures(), [])
  write('tests/looks/b.png', PNG)
  write('tests/looks/a.png', 'not a picture')
  write('docs/using/shot.png', PNG)
  write('tests/looks/c.png', PNG)
  git('add', 'tests/looks/c.png')
  assert.deepEqual(w.pictures(), ['tests/looks/b.png', 'tests/looks/c.png'])
})

const WORK = '# Work\n\n## In progress\n\nNext: A feature.\nNext bug: A bug.\n\n## Bugs (in order)\n\n1. **A bug.** *(S · bug)* One.\n' +
  '2. **B bug.** *(S · bug)* Two.\n\n## Queue (in order)\n\n1. **A feature.** *(S · feature)* Stays.\n'
const CHANGELOG = '# Changelog\n\nThe intro.\n\n## v1.0.0\n\n### Old\n\n- **Fixed** Old.\n'

test('the tool: run-queue.sh ship-docs writes the section and the queue, or refuses with exit 1 and writes nothing', (t) => {
  const { wt, write, git } = built(t, 'bugs')
  write('WORK.md', WORK)
  write('CHANGELOG.md', CHANGELOG)
  mkdirSync(join(wt, 'skills', 'writing-std'), { recursive: true })
  copyFileSync(CHECK, join(wt, 'skills', 'writing-std', 'check.py'))
  git('add', '-A')
  git('commit', '-qm', 'docs')
  const run = (...args) => spawnSync(process.execPath, ['--no-warnings', CLI, 'ship-docs', wt, ...args], { encoding: 'utf8' })
  write('long.md', '### A fix\n\n- **Fixed** ' + Array(30).fill('word').join(' ') + '.\n')
  let ran = run('--changelog', join(wt, 'long.md'), '--remove', 'A bug.')
  assert.equal(ran.status, 1)
  assert.match(ran.stderr, /^ship-docs: write the changelog section to the writing-std skill/)
  assert.match(ran.stderr, /Split these sentences:/)
  assert.equal(readFileSync(join(wt, 'WORK.md'), 'utf8'), WORK)
  write('section.md', '### A fix\n\n- **Fixed** The count is right again.\n')
  ran = run('--changelog', join(wt, 'section.md'), '--remove', 'A bug.', '--in-progress', 'B bug.')
  assert.equal(ran.status, 0, ran.stderr)
  assert.equal(readFileSync(join(wt, 'CHANGELOG.md'), 'utf8'), CHANGELOG.replace('## v1.0.0',
    '## Unreleased\n\n### A fix\n\n- **Fixed** The count is right again.\n\n## v1.0.0'))
  assert.equal(readFileSync(join(wt, 'WORK.md'), 'utf8'), WORK.replace('Next bug: A bug.', 'Next bug: B bug.')
    .replace('1. **A bug.** *(S · bug)* One.\n2. ', '1. '))
})
