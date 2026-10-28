// inbox-apply (runner/ts/tools/inbox-apply.mjs) on a made-up WORK.md and inbox in a temp repo: an item's "- " dropped
// and its Queued line written once; a removal and an item from the same moment go both or neither (2026-10-07); a
// removal not found holds its item; a file that breaks the apply fails alone; a file applied stays in the inbox, one
// refused goes to done/ at once; the strings check's words put out of an item (2026-10-19); a dropped item parked as cut
// (2026-10-24). Run:
//   node --test runner/ts/tests/inboxapply.test.mjs
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { existsSync, mkdirSync, readdirSync, readFileSync, utimesSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { test } from 'node:test'
import { tempDir } from './tempdir.mjs'

const CLI = fileURLToPath(new URL('../cli.mjs', import.meta.url))
const REPO = 'acme' + '-api'                         // written in pieces: the strings check reads this file too
const STRINGS = 'git grep $mode -n -i -E "s[g]irlea|n[x]t-api|(^|[^0-9])5[0]1([^0-9]|$)" -- . && exit 1\n'
const WORK = `# Work

## Waiting for the maintainer

- **A question.** Should it?
  More words.
- **Another question.** Or not?

## Bugs (in order)

1. **A big bug.** *(M · bug)* Text.
2. **A small bug.** *(S · bug)* Text.

## Queue (in order)

1. **A polish.** *(S · polish)* Text.
2. **A feature.** *(M · feature)* Text.
3. **A small behaviour.** *(S · behaviour)* Text.

## Later
`

// A temp repo with WORK.md, tests/strings.sh and an inbox; put() writes an inbox file <ago> seconds old; apply() runs
// the tool: its lines, its warnings
function inbox(it) {
  const d = tempDir(it, 'inboxapply')
  mkdirSync(join(d, 'tests'))
  mkdirSync(join(d, 'inbox'))
  mkdirSync(join(d, 'state'))
  writeFileSync(join(d, 'tests', 'strings.sh'), STRINGS)
  spawnSync('git', ['init', '-q', d])
  const work = join(d, 'WORK.md')
  writeFileSync(work, WORK)
  const box = join(d, 'inbox')
  return {
    d, work, box,
    put: (name, text, ago = 0) => {
      const path = join(box, name)
      writeFileSync(path, text)
      const at = Date.now() / 1000 - ago
      utimesSync(path, at, at)
    },
    apply: () => {
      const ran = spawnSync(process.execPath, ['--no-warnings', CLI, 'inbox-apply', work, box],
        { encoding: 'utf8', env: { ...process.env, PR_WATCH_TOOLS: d } })
      assert.equal(ran.status, 0, ran.stderr)
      return { lines: ran.stdout.split('\n').filter(Boolean), err: ran.stderr }
    },
    text: () => readFileSync(work, 'utf8'),
  }
}

test('an item whose first line begins as a queue line is queued, its dash dropped, its Queued line written once', (it) => {
  const k = inbox(it)
  k.put('01-dash.item', '- **A dashed one.** *(S · bug)* Text.\n  Its next line.\n')
  k.put('02-old.item', '**An old one.** *(S · bug)* Text.\nQueued: 2026-10-01 09:30\n')
  assert.deepEqual(k.apply().lines, ['A dashed one.\t01-dash.item', 'An old one.\t02-old.item'])
  const text = k.text()
  assert.match(text, /## Bugs \(in order\)\n\n1\. \*\*A dashed one\.\*\* \*\(S · bug\)\* Text\.\n {3}Its next line\.\n {3}Queued: \d{4}-\d\d-\d\d \d\d:\d\d\n2\. \*\*An old one\.\*\* \*\(S · bug\)\* Text\.\n {3}Queued: 2026-10-01 09:30\n3\. \*\*A big bug/)
  assert.ok(!text.includes('- **A dashed one.'))
  assert.deepEqual(readdirSync(k.box).sort(), ['01-dash.item', '02-old.item', 'done'])   // for the runner to move
})

test('a removal and an item from the same moment go both or neither; one refused goes to done at once', (it) => {
  const k = inbox(it)
  k.put('remove-old.txt', 'A feature\n')            // 2026-10-07: dropped, its rewrite lost
  k.put('02-new.item', '1. **A feature, rewritten.** *(M · feature)* Text.\n')
  k.put('01-fine.item', '**A fine one.** *(S · bug)* Text.\n')   // held with the removal it may replace
  k.put('remove-other.txt', 'A polish\n', 3600)     // an hour before: another moment
  k.put('03-later.item', '**A later one.** *(S · polish)* Text.\n', 3600)
  const { lines, err } = k.apply()
  assert.deepEqual(lines, [
    'not dropped: remove-old.txt: held: 02-new.item from the same moment was not queued',
    'dropped A polish\tremove-other.txt',
    'not queued: 01-fine.item: held: remove-old.txt from the same moment was not dropped',
    'not queued: 02-new.item: its first line starts with a number; begin it with its bold title (**...**): ' +
    '1. **A feature, rewritten.** *(M · feature)* Text.',
    'A later one.\t03-later.item'])
  const text = k.text()
  assert.ok(text.includes('**A feature.**') && !text.includes('**A polish.**') && !text.includes('**A fine one.**'))
  assert.ok(text.includes('**A later one.**'))
  assert.deepEqual(readdirSync(join(k.box, 'done')).sort(), ['01-fine.item.failed', '02-new.item.failed', 'remove-old.txt.failed'])
  assert.deepEqual(readdirSync(k.box).sort(), ['03-later.item', 'done', 'remove-other.txt'])
  assert.equal(err, "warning: queued without a Confirmed: line (the maintainer's yes to its look or behaviour): " +
    '**A later one.** *(S · polish)* Text.\n')
})

test("a removal not found holds its item and that item's other removals", (it) => {
  const k = inbox(it)
  k.put('remove-gone.txt', 'Not there\n')
  k.put('remove-polish.txt', 'A polish\n')          // what 01-x rewrites: stays with it
  k.put('01-x.item', '**X.** *(S · polish)* Text.\n')
  assert.deepEqual(k.apply().lines, ['not dropped: remove-gone.txt: not found: Not there',
    'not dropped: remove-polish.txt: held: 01-x.item from the same moment was not queued',
    'not queued: 01-x.item: held: remove-gone.txt from the same moment was not dropped'])
  assert.equal(k.text(), WORK)
})

test('a file that breaks the apply fails alone; a start of two items says so; a rewrite held with its removal is refused', (it) => {
  const k = inbox(it)
  k.put('remove-a.txt', 'A small\n', 3600)          // A small bug and A small behaviour
  k.put('remove-b.txt', 'A big bug\n', 7200)
  k.put('01-place.item', '**No place?** *(S · bug)* x\n', 9000)
  k.put('noplace.item', '**No place.** *(S · bug)* x\n', 9000)
  const { lines } = k.apply()
  assert.deepEqual(lines.slice(0, 2), ['not dropped: remove-a.txt: 2 items start so: A small', 'dropped A big bug\tremove-b.txt'])
  assert.ok(lines.includes('not queued: noplace.item: its name does not start with its place (<NN>-<name>.item)'))
  assert.ok(!k.text().includes('A big bug'))
  const again = inbox(it)
  again.put('remove-old.txt', 'A feature\n')        // its rewrite, same title, waits on it
  again.put('01-bad.item', '**No closing. *(S · polish)* Text.\n')
  again.put('02-same.item', '**A feature.** *(M · feature)* New text.\n')
  assert.equal(again.apply().lines[2], 'not queued: 02-same.item: already queued: A feature.')
  assert.ok(again.text().includes('**A feature.** *(M · feature)* Text.'))
})

test("a team repo in an inbox item lands as team-repo, said; one with nothing to put out lands as written", (it) => {
  const k = inbox(it)
  k.put('01-bug.item', `**A card is wrong.** *(S · bug)* Seen on ${REPO} #115.\n`)
  const { lines, err } = k.apply()
  assert.deepEqual(lines, ['A card is wrong.\t01-bug.item'])
  assert.ok(k.text().includes('Seen on team-repo #115.') && !k.text().includes(REPO))
  assert.match(err, /^01-bug\.item: scrubbed 1 personal or company string \(tests\/run\.sh's check\)\n/)
  const plain = inbox(it)
  plain.put('01-bug.item', '**A card is wrong.** *(S · bug)* Seen on #115.\n')
  assert.ok(!plain.apply().err.includes('scrubbed'))
  assert.ok(plain.text().includes('Seen on #115.'))
})

test('a removal with a why parks its item as cut; a shipped or passing one and a rewrite leave; a held one stays queued', (it) => {
  const k = inbox(it)
  k.put('remove-bug.txt', 'A small bug\nWhy: dropped\n', 7200)
  k.put('remove-fixed.txt', 'A big bug\nWhy: fixed by hand in abc1234\n', 6000)
  k.put('remove-ask.txt', 'A question\n', 5000)
  k.put('remove-polish.txt', 'A polish\n', 3000)      // its rewrite, an item of its moment
  k.put('01-polish.item', '**A polish.** *(S · polish)* New text.\n', 3000)
  k.put('remove-held.txt', 'A feature\n')           // held: the item of its moment is refused
  k.put('01-bad.item', '1. **Bad.** *(S · bug)* x\n')
  k.apply()
  const parked = (lane, id) => ({ ...JSON.parse(readFileSync(join(k.d, 'queue', 'parked', lane, id + '.json'), 'utf8')),
    md: readFileSync(join(k.d, 'queue', 'items', id + '.md'), 'utf8') })
  const bug = parked('bugs', 'a-small-bug')
  assert.deepEqual([bug.title, bug.cut.why, bug.md], ['A small bug.', 'dropped', 'Text.\n'])
  assert.match(bug.cut.at, /^\d{4}-\d\d-\d\d \d\d:\d\d$/)
  assert.ok(!existsSync(join(k.d, 'queue', 'parked', 'bugs', 'a-big-bug.json')))
  const ask = parked('app', 'a-question')
  assert.deepEqual([ask.title, ask.cut.why, ask.md], ['A question.', 'removed through the inbox (remove-ask.txt)', 'Should it?\nMore words.\n'])
  assert.ok(!existsSync(join(k.d, 'queue', 'parked', 'app', 'a-polish.json')))   // a rewrite leaves no copy
  assert.match(readFileSync(join(k.d, 'state', 'queue.log'), 'utf8'), /app: A polish\.: queued → gone \(queued in the same commit .*\) by /)
  assert.ok(!existsSync(join(k.d, 'queue', 'parked', 'app', 'a-feature.json')))
  assert.ok(!existsSync(join(k.d, 'queue', 'archive')))
  assert.ok(k.text().includes('**A feature.**') && !k.text().includes('**A small bug.**') && !k.text().includes('**A big bug.**'))

  const testsWork = join(k.d, 'tests-work.md')
  const testsBox = join(k.d, 'inbox', 'tests')
  mkdirSync(testsBox, { recursive: true })
  writeFileSync(testsWork, '## Queue (in order)\n\n1. **test_x fails on v1.0.0.** *(S · bug)* Found.\n\n## Done\n')
  writeFileSync(join(testsBox, 'remove-test-x.txt'), 'test_x fails on v1.0.0\nWhy: passes on main abcdef0: done, no session\n')
  const ran = spawnSync(process.execPath, ['--no-warnings', CLI, 'inbox-apply', testsWork, testsBox, 'queue'],
    { encoding: 'utf8', env: { ...process.env, PR_WATCH_TOOLS: k.d } })
  assert.equal(ran.status, 0, ran.stderr)
  assert.ok(!existsSync(join(k.d, 'queue', 'parked', 'tests')))
  assert.match(readFileSync(join(k.d, 'state', 'queue.log'), 'utf8'), /tests: test_x fails on v1\.0\.0\.: queued → gone \(passes on main abcdef0: done, no session\) by /)
})
