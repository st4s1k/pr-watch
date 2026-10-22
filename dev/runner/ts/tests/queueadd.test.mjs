// queue-add (runner/ts/tools/queue-add.mjs, its pure parts queueadd.ts and stringscrub.ts) in made-up clones: a failing
// test's item goes to the tests runner's inbox alone, said as "tests place N of M" (the maintainer, 2026-10-21: "I
// basically want to take the tests from the bug runner queue and put them in a separate runner"); a bug with no lane to
// the bug runner's; a tools item is one file in dev/queue/tools/ (branch `queue`) with its Queued line, at the place
// the rule gives it; a lane that is none of the four, a title already there, an item with no tag or a number first is
// refused; an error item names its record; the strings check's words are put out. Nothing real is read or written:
// the tool runs in a node of its own on the temp folders (PR_WATCH_TOOLS, PR_WATCH_REPO, PR_WATCH_WORK). Run:
//   node --test runner/ts/tests/queueadd.test.mjs
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { existsSync, mkdirSync, readdirSync, readFileSync, realpathSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { test } from 'node:test'
import { placeLine, withRecord } from '../queueadd.ts'
import { said, scrub, stringsPattern } from '../stringscrub.ts'
import { envOf, git, item, queueClone } from './queuekit.mjs'
import { tempDir } from './tempdir.mjs'

const CLI = fileURLToPath(new URL('../cli.mjs', import.meta.url))
const HOME = '/Users/' + 'sgirl' + 'ea'               // written in pieces: the strings check reads this file too
const REPO = 'acme' + '-api'
const STRINGS = 'git grep $mode -n -i -E "s[g]irlea|n[x]t-api|(^|[^0-9])5[0]1([^0-9]|$)" -- . && exit 1\n'
const TESTS_ITEM = '**tests.test_a.A.test_one fails on v1.2.3.** *(S · bug)* Found by the tests job on release v1.2.3.\n'
const OTHER = '**tests.test_b.B.test_two fails on v1.2.3.** *(S · bug)* Found by the tests job on release v1.2.3.\n'

// A made-up clone: WORK.md with an empty Queue and Bugs, dev/tests-work.md, tests/strings.sh, committed; its build
// folder work/dev a clone of it; its tools root clone/dev with state/queue.log
function clone(it) {
  const tmp = realpathSync(tempDir(it, 'queueadd'))
  const repo = join(tmp, 'clone')
  const tools = join(repo, 'dev')
  mkdirSync(join(tools, 'state'), { recursive: true })
  mkdirSync(join(repo, 'tests'))
  writeFileSync(join(repo, 'WORK.md'), '## Queue (in order)\n\n## Bugs (in order)\n\n')
  writeFileSync(join(tools, 'tests-work.md'), '# Tests\n\n## Queue (in order)\n\n')
  writeFileSync(join(repo, 'tests', 'strings.sh'), STRINGS)
  writeFileSync(join(repo, '.gitignore'), 'dev/state/\ndev/inbox/\n')
  writeFileSync(join(tools, 'state', 'queue.log'), '')
  git(repo, 'init', '-q', '-b', 'main')
  git(repo, 'add', '-A')
  git(repo, 'commit', '-q', '-m', 'start')
  const work = join(tmp, 'work')
  mkdirSync(work)
  spawnSync('git', ['clone', '-q', repo, join(work, 'dev')])
  const k = {
    tmp, repo, tools, work,
    add: (name, text, ...flags) => {
      const src = join(tmp, 'item.txt')
      writeFileSync(src, text)
      return spawnSync(process.execPath, ['--no-warnings', CLI, 'queue-add', name, src, ...flags],
        { encoding: 'utf8', env: envOf(tools, { PR_WATCH_WORK: work }) })
    },
    files: (...inbox) => {
      const where = join(tools, 'inbox', ...inbox)
      return existsSync(where) ? readdirSync(where).filter((n) => n.endsWith('.item')).sort() : []
    },
  }
  return k
}

test("a failing test's item goes to inbox/tests alone, said as tests place, the second counting the first", (it) => {
  const k = clone(it)
  const ran = k.add('bug-a', TESTS_ITEM, '--lane', 'tests')
  assert.equal(ran.status, 0, ran.stderr)
  assert.match(ran.stdout, /^tests place 1 of 1: after '\(top\)', before '\(end\)'\n/)
  assert.deepEqual([k.files('tests'), k.files('bugs'), k.files()], [['01-bug-a.item'], [], []])
  assert.match(k.add('bug-b', OTHER, '--force', '--lane', 'tests').stdout, /tests place 2 of 2/)
  assert.deepEqual(k.files('tests'), ['01-bug-a.item', '02-bug-b.item'])
  const plain = k.add('bug-c', TESTS_ITEM)          // with no lane: the bug runner's, as before
  assert.equal(plain.status, 0, plain.stderr)
  assert.deepEqual(k.files('bugs'), ['01-bug-c.item'])
})

test('a queue with no tests file is empty', (it) => {
  const k = clone(it)
  git(k.repo, 'rm', '-q', 'dev/tests-work.md')
  git(k.repo, 'commit', '-q', '-m', 'gone')
  git(join(k.work, 'dev'), 'pull', '-q')
  const ran = k.add('bug-a', TESTS_ITEM, '--lane', 'tests')
  assert.equal(ran.status, 0, ran.stderr)
  assert.match(ran.stdout, /tests place 1 of 1/)
})

test('a pending item at or after the new place moves one down; the item being built and a removal are not counted', (it) => {
  const k = clone(it)
  writeFileSync(join(k.repo, 'WORK.md'), '## Queue (in order)\n\n## Bugs (in order)\n\n1. **Being built.** *(S · bug)* x\n' +
    '2. **Removed.** *(S · bug)* x\n3. **Big.** *(L · bug)* x\n')
  git(k.repo, 'commit', '-q', '-am', 'bugs')
  git(join(k.work, 'dev'), 'pull', '-q')
  writeFileSync(join(k.tools, 'state', 'queue.log'), '2026-10-23 09:00 [bugs] start: Being built.\n')
  mkdirSync(join(k.tools, 'inbox', 'bugs'), { recursive: true })
  writeFileSync(join(k.tools, 'inbox', 'bugs', 'remove-x.txt'), 'Removed\n')
  writeFileSync(join(k.tools, 'inbox', 'bugs', '02-later.item'), '**Later.** *(L · bug)* x\n')
  const ran = k.add('urgent', '**Urgent.** *(M · bug)* x\nPinned: first\n')
  assert.match(ran.stdout, /^bugs place 1 of 3: after '\(top\)', before 'Big\.'\n/)
  assert.deepEqual(k.files('bugs'), ['01-urgent.item', '03-later.item'])
})

test('a numbered item, one with no tag, and an unconfirmed visible one are refused with why, and nothing is written', (it) => {
  const k = clone(it)
  const numbered = k.add('numbered', '1. **A numbered one.** *(S · bug)* Text.\n')
  assert.equal(numbered.status, 1)
  assert.match(numbered.stderr, /^not queued: its first line starts with a number; begin it with its bold title/)
  const untagged = k.add('x', '**No tag.** Words.\n', '--force')
  assert.equal(untagged.status, 1)
  assert.match(untagged.stderr, /^no \*\(size · kind\)\* tag in: \*\*No tag\.\*\* Words\./)
  const unconfirmed = k.add('y', '**A new look.** *(S · feature)* Words.\n')
  assert.equal(unconfirmed.status, 1)
  assert.match(unconfirmed.stderr, /^not queued: a visible or behavioural item needs the maintainer's yes first/)
  const lane = k.add('z', TESTS_ITEM, '--lane', 'nonsense')
  assert.equal(lane.status, 2)
  assert.equal(lane.stderr, "queue-add: --lane 'nonsense' is none of app, bugs, tools, tests\n")
  assert.ok(!existsSync(join(k.tools, 'inbox')))
})

test('an item lands with the strings check\'s words put out of it, said; an error item names its record', (it) => {
  const k = clone(it)
  const ran = k.add('error-1247a2c96ec2', `- **A path ${HOME}/Workspace/x is named.** *(S · bug)* And ${REPO} fails.\n`)
  assert.equal(ran.status, 0, ran.stderr)
  assert.match(ran.stdout, /^scrubbed 2 personal or company strings \(tests\/run\.sh's check\)\nbugs place 1 of 1/)
  assert.equal(readFileSync(join(k.tools, 'inbox', 'bugs', '01-error-1247a2c96ec2.item'), 'utf8'),
    '**A path ~/Workspace/x is named.** *(S · bug)* And team-repo fails.\nError record: 1247a2c96ec2.\n')
})

test('the strings check\'s words: a home path as ~, a team repo as team-repo, a number as …; none without the check', () => {
  const pattern = stringsPattern(STRINGS)
  assert.deepEqual(scrub(`Saw ${HOME}/Workspace/x and ${REPO} fail on port 5` + '01.', pattern),
    ['Saw ~/Workspace/x and team-repo fail on port ….', 3])
  assert.deepEqual(scrub('All plain.', pattern), ['All plain.', 0])
  assert.deepEqual(scrub(`${HOME}/x`, stringsPattern('')), [`${HOME}/x`, 0])
  assert.equal(said(1), "scrubbed 1 personal or company string (tests/run.sh's check)")
  assert.equal(said(0), '')
})

test('an error item gets its record once; others stay as written', () => {
  const text = '**A pass is refused a read.** *(S · bug)*\nWhat the record says.'
  assert.equal(withRecord('error-1247a2c96ec2', text), text + '\nError record: 1247a2c96ec2.')
  const named = text + ' Errors records 1247a2c96ec2 (2026-10-16).'
  assert.equal(withRecord('error-1247a2c96ec2', named), named)
  assert.ok(withRecord('error-1247a2c96ec2', text + ' 1247a2c96ec2f.').endsWith('Error record: 1247a2c96ec2.'))   // a longer id
  assert.equal(withRecord('tmux-long', text), text)
})

test("the place line quotes each neighbour's title as Python's repr did", () => {
  assert.equal(placeLine('tools ', 2, ['**A "quoted" one.** x', "**The maintainer's.** x"]),
    'tools place 2 of 3: after \'A "quoted" one.\', before "The maintainer\'s."')
  assert.equal(placeLine('', 1, []), "place 1 of 1: after '(top)', before '(end)'")
})

test('a tools item is one file in the queue folder with a Queued line, at the rule\'s place, on origin; main never moves', (t) => {
  const k = queueClone(t)
  const add = (name, text, ...flags) => k.run('queue-add', [name, k.write('item.txt', text), ...flags])
  const main = git(k.origin, 'rev-parse', 'main')
  const first = add('big', item('A big one.', 'L', 'feature', 'Confirmed: the maintainer, 2026-10-22: "yes".\n'), '--lane', 'tools')
  assert.equal(first.status, 0, first.stderr)
  assert.match(first.stdout, /^tools place 1 of 1: after '\(top\)', before '\(end\)'\nwrote dev\/queue\/tools\/big\.item\n$/)
  assert.match(k.read(k.tools, 'queue', 'tools', 'big.item'), /\nQueued: \d{4}-\d\d-\d\d \d\d:\d\d\n$/)
  assert.match(add('small', item('A small one.'), '--lane', 'tools').stdout, /tools place 1 of 2: after '\(top\)', before 'A big one\.'/)
  assert.deepEqual(k.onOrigin(), ['big.item', 'small.item'])
  assert.ok(!existsSync(join(k.tools, 'inbox')))
  const twice = add('again', item('A small one.'), '--lane', 'tools')
  assert.equal(twice.status, 1)
  assert.match(twice.stderr, /not queued: already queued as small\.item/)
  const dry = add('dry', item('Dry.'), '--lane', 'tools', '--dry-run')
  assert.match(dry.stdout, /tools place 2 of 3: after 'A small one\.'/)
  const dashed = add('dashed', '- ' + item('Dashed one.'), '--lane', 'tools')
  assert.equal(dashed.status, 0, dashed.stderr)
  assert.ok(k.read(k.tools, 'queue', 'tools', 'dashed.item').startsWith('**Dashed one.**'))
  assert.deepEqual(k.folder(), ['big.item', 'dashed.item', 'small.item'])
  assert.equal(git(k.origin, 'rev-parse', 'main'), main)
})
