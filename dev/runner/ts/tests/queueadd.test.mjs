// queue-add (runner/ts/tools/queue-add.mjs, its pure parts queueadd.ts and stringscrub.ts) in made-up clones: a failing
// test's item goes to the tests runner's folder alone, said as "tests place N of M" (the maintainer, 2026-10-21: "I
// basically want to take the tests from the bug runner queue and put them in a separate runner"); a bug with no lane to
// the bug runner's; an item is a pair in dev/queue/<lane>/ (branch `queue`) with its Queued line, at the place the rule
// gives it; a lane that is none of the five, a title already there, an item with no tag or a number first is refused;
// an error item names its record; the strings check's words are put out; a new flaky test is parked while the two items
// it waits for are queued. Nothing real is read or written: the tool runs in a node of its own on the temp folders
// (PR_WATCH_TOOLS, PR_WATCH_REPO). Run:
//   node --no-warnings --test runner/ts/tests/queueadd.test.mjs
import assert from 'node:assert/strict'
import { existsSync, mkdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { test } from 'node:test'
import { placeLine, propose, withRecord } from '../queueadd.ts'
import { said, scrub, stringsPattern } from '../stringscrub.ts'
import { STRINGS } from './queueaddkit.mjs'
import { git, item, queueClone } from './queuekit.mjs'

const HOME = '/Users/' + 'sgirl' + 'ea'               // written in pieces: the strings check reads this file too
const REPO = 'acme' + '-api'
const TESTS_ITEM = '**tests.test_a.A.test_one fails on v1.2.3.** *(S · bug)* Found by the tests job on release v1.2.3.\n'
const OTHER = '**tests.test_b.B.test_two fails on v1.2.3.** *(S · bug)* Found by the tests job on release v1.2.3.\n'

// A queue clone and the tool run by hand on it: its add(<name>, <text>, ...flags)
function adding(t) {
  const k = queueClone(t)
  mkdirSync(join(k.clone, 'tests'))
  writeFileSync(join(k.clone, 'tests', 'strings.sh'), STRINGS)
  return { ...k, add: (name, text, ...flags) => k.run('queue-add', [name, k.write('item.txt', text), ...flags]) }
}

test("a failing test's item goes to dev/queue/tests alone, said as tests place, the second counting the first", (t) => {
  const k = adding(t)
  const ran = k.add('bug-a', TESTS_ITEM, '--lane', 'tests')
  assert.equal(ran.status, 0, ran.stderr)
  assert.match(ran.stdout, /^tests place 1 of 1: after '\(top\)', before '\(end\)'\nwrote dev\/queue\/tests\/bug-a\.json\n$/)
  assert.deepEqual([k.folder('tests'), k.folder('bugs')], [['bug-a.json'], []])
  assert.match(k.add('bug-b', OTHER, '--force', '--lane', 'tests').stdout, /tests place 2 of 2/)
  assert.deepEqual(k.folder('tests'), ['bug-a.json', 'bug-b.json'])
  const plain = k.add('bug-c', TESTS_ITEM)          // with no lane: the bug runner's, as before
  assert.equal(plain.status, 0, plain.stderr)
  assert.deepEqual(k.folder('bugs'), ['bug-c.json'])
  assert.deepEqual(k.onOrigin('tests'), ['bug-a.json', 'bug-b.json'])   // pushed on `queue`
})

test('a numbered item, one with no tag, and an unconfirmed visible one are refused with why, and nothing is written', (t) => {
  const k = adding(t)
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
  assert.equal(lane.stderr, "queue-add: --lane 'nonsense' is none of app, bugs, tests, tools, refactor\n")
  assert.deepEqual([k.folder('app'), k.folder('bugs'), k.folder('tests')], [[], [], []])
  assert.ok(!existsSync(join(k.tools, 'inbox')))
})

test('an item lands with the strings check\'s words put out of it, said; an error item names its record', (t) => {
  const k = adding(t)
  const ran = k.add('error-1247a2c96ec2', `- **A path ${HOME}/Workspace/x is named.** *(S · bug)* And ${REPO} fails.\n`)
  assert.equal(ran.status, 0, ran.stderr)
  assert.match(ran.stdout, /^scrubbed 2 personal or company strings \(tests\/run\.sh's check\)\nbugs place 1 of 1/)
  assert.equal(JSON.parse(k.read(k.tools, 'queue', 'bugs', 'error-1247a2c96ec2.json')).title, 'A path ~/Workspace/x is named.')
  assert.equal(k.read(k.tools, 'queue', 'items', 'error-1247a2c96ec2.md'), 'And team-repo fails.\nError record: 1247a2c96ec2.\n')
})

test('a new flaky test is only named while the in-place writes item is in a queue folder; not once it is gone', (t) => {
  const k = adding(t)
  const add = k.add('held', item('Tests never write a file a running app reads in place.'), '--lane', 'app')
  assert.equal(add.status, 0, add.stderr)
  const flaky = k.add('flaky-test_a', item('tests.test_a.A.test_one is flaky.'))
  assert.match(flaky.stdout, /^parked: named in flaky\.log, not queued/)
  assert.deepEqual(k.folder('bugs'), [])
  k.run('queuedir', ['drop', 'app', 'held', 'built'])
  assert.equal(k.add('flaky-test_a', item('tests.test_a.A.test_one is flaky.')).status, 0)
  assert.deepEqual(k.folder('bugs'), ['flaky-test_a.json'])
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

test('a tools item is a pair in the queue folder with a queued time, at the rule\'s place, on origin; main never moves', (t) => {
  const k = queueClone(t)
  const add = (name, text, ...flags) => k.run('queue-add', [name, k.write('item.txt', text), ...flags])
  const main = git(k.origin, 'rev-parse', 'main')
  const first = add('big', item('A big one.', 'L', 'feature', 'Confirmed: the maintainer, 2026-10-22: "yes".\n'), '--lane', 'tools')
  assert.equal(first.status, 0, first.stderr)
  assert.match(first.stdout, /^tools place 1 of 1: after '\(top\)', before '\(end\)'\nwrote dev\/queue\/tools\/big\.json\n$/)
  const big = JSON.parse(k.read(k.tools, 'queue', 'tools', 'big.json'))
  assert.match(big.queued, /^\d{4}-\d\d-\d\d \d\d:\d\d$/)
  assert.deepEqual([big.title, big.size, big.kind, big.content], ['A big one.', 'L', 'feature', ['items/big.md']])
  assert.deepEqual(big.confirmed, ['the maintainer, 2026-10-22: "yes".'])
  assert.match(add('small', item('A small one.'), '--lane', 'tools').stdout, /tools place 1 of 2: after '\(top\)', before 'A big one\.'/)
  assert.deepEqual(k.onOrigin(), ['big.json', 'small.json'])
  assert.ok(!existsSync(join(k.tools, 'inbox')))
  const twice = add('again', item('A small one.'), '--lane', 'tools')
  assert.equal(twice.status, 1)
  assert.match(twice.stderr, /not queued: already queued as small\b/)
  const dry = add('dry', item('Dry.'), '--lane', 'tools', '--dry-run')
  assert.match(dry.stdout, /tools place 2 of 3: after 'A small one\.'/)
  const dashed = add('dashed', '- ' + item('Dashed one.'), '--lane', 'tools')
  assert.equal(dashed.status, 0, dashed.stderr)
  assert.equal(JSON.parse(k.read(k.tools, 'queue', 'tools', 'dashed.json')).title, 'Dashed one.')
  assert.deepEqual(k.folder(), ['big.json', 'dashed.json', 'small.json'])
  assert.equal(git(k.origin, 'rev-parse', 'main'), main)
})

test('queue-add writes and pushes its pair on `queue` for app, bugs and tests', (t) => {
  const k = queueClone(t)
  k.run('queuedir', ['ensure'])
  const add = (name, text, ...flags) => k.run('queue-add', [name, k.write('item.txt', text), ...flags])
  const appRes = add('feat', item('An app feature.', 'S', 'feature', 'Confirmed: the maintainer, 2026-10-26: "yes".\n'))
  assert.equal(appRes.status, 0, appRes.stderr)
  assert.match(appRes.stdout, /^place 1 of 1: after '\(top\)', before '\(end\)'\nwrote dev\/queue\/app\/feat\.json\n$/)
  const bugRes = add('bug', item('A bug item.', 'S', 'bug', 'Confirmed: the maintainer, 2026-10-26: "yes".\n'))
  assert.equal(bugRes.status, 0, bugRes.stderr)
  assert.match(bugRes.stdout, /^bugs place 1 of 1: after '\(top\)', before '\(end\)'\nwrote dev\/queue\/bugs\/bug\.json\n$/)
  const testRes = add('test-fail', TESTS_ITEM, '--lane', 'tests')
  assert.equal(testRes.status, 0, testRes.stderr)
  assert.match(testRes.stdout, /^tests place 1 of 1: after '\(top\)', before '\(end\)'\nwrote dev\/queue\/tests\/test-fail\.json\n$/)
  assert.deepEqual([k.onOrigin('app'), k.onOrigin('bugs'), k.onOrigin('tests')], [['feat.json'], ['bug.json'], ['test-fail.json']])
})

test('--lane refactor writes the pair in dev/queue/refactor/, said as refactor place', (t) => {
  const k = queueClone(t)
  k.run('queuedir', ['ensure'])
  const add = (name, text, ...flags) => k.run('queue-add', [name, k.write('item.txt', text), ...flags])
  const got = add('piece', item('Move one piece into prw.', 'S', 'refactor', 'Gain: 40 lines deleted\n'), '--lane', 'refactor')
  assert.equal(got.status, 0, got.stderr)
  assert.match(got.stdout, /^refactor place 1 of 1: after '\(top\)', before '\(end\)'\nwrote dev\/queue\/refactor\/piece\.json\n$/)
  assert.equal(JSON.parse(k.read(k.tools, 'queue', 'refactor', 'piece.json')).lane, 'refactor')
  assert.deepEqual(k.onOrigin('refactor'), ['piece.json'])
  assert.deepEqual(k.onOrigin('app'), [])
})

test('a refactor item names its gain as a number; --force passes; other lanes need none (DECISIONS: The Refactor lane, 2026-11-08)', (t) => {
  const k = queueClone(t)
  k.run('queuedir', ['ensure'])
  const add = (name, text, ...flags) => k.run('queue-add', [name, k.write('item.txt', text), ...flags])
  const want = 'not queued: a refactor item names its gain as a number (lines deleted, ms saved, lints cleared)\n'
  for (const extra of ['', 'Gain: a lot\n', 'Why: 3 lines.\n']) {
    const none = add('r', item('Tidy one piece.', 'S', 'refactor', extra), '--lane', 'refactor')
    assert.equal(none.status, 1)
    assert.equal(none.stderr, want)
  }
  assert.deepEqual(k.folder('refactor'), [])
  const kind = add('r', item('Tidy one piece.', 'S', 'behaviour', 'Gain: 3 lines deleted\nConfirmed: the maintainer, 2026-11-08: "yes".\n'), '--lane', 'refactor')
  assert.equal(kind.status, 1)
  assert.match(kind.stderr, /is kind refactor/)
  assert.equal(add('r', item('Tidy one piece.', 'S', 'bug'), '--lane', 'refactor', '--force').status, 0)
  assert.equal(add('r2', item('Tidy two.', 'S', 'refactor', 'Gain: 12 ms saved\n'), '--lane', 'refactor').status, 0)
  assert.equal(add('a1', item('No gain in app.'), '--lane', 'app').status, 0)
  assert.deepEqual(k.folder('refactor'), ['r.json', 'r2.json'])
})

test('a tools or app item with no Speeds line is queued while the Refactor lane has an item (comfort check ended 2026-11-07)', (t) => {
  const k = queueClone(t)
  k.run('queuedir', ['ensure'])
  const add = (name, text, ...flags) => k.run('queue-add', [name, k.write('item.txt', text), ...flags])
  assert.equal(add('piece', item('Move one piece into prw.', 'S', 'refactor', 'Gain: 40 lines deleted\n'), '--lane', 'refactor').status, 0)
  assert.equal(add('c1', item('Comfort one.'), '--lane', 'tools').status, 0)
  assert.equal(add('c2', item('Comfort two.', 'S', 'feature', 'Confirmed: the maintainer, 2026-11-05: "yes".\n')).status, 0)   // an app item too
  assert.equal(add('l1', item('Last.', 'S', 'bug', 'Placed: last\n'), '--lane', 'tools').status, 0)
  assert.deepEqual(k.folder('tools'), ['c1.json'])          // "Placed: last" still goes to later/, not the queue
})

// propose: after an add, one session asks whether the new item folds with the items that share its files
const TEXT = '**New thing.** *(S · behaviour)* Words.'
const proposing = (lines, answer, building = []) => {
  const w = { printed: [], asked: [], overlap: () => lines, building: (title) => building.includes(title),
    session: async (prompt) => (w.asked.push(prompt), answer), print: (line) => w.printed.push(line) }
  return w
}
const SAME = ['tools/other (Other thing.): dev/run-queue.sh', 'tools/mid (Middle thing.): dev/run-queue.sh']

test('an item that shares a file starts one session; a FOLD answer prints the fold command', async () => {
  const w = proposing(SAME, 'I read them.\nFOLD M new other · Folded things.')
  await propose(w, 'tools', 'new', TEXT)
  assert.equal(w.asked.length, 1)
  assert.match(w.asked[0], /other \(Other thing\.\); mid \(Middle thing\.\)/)
  assert.deepEqual(w.printed, ['Fold proposed: Folded things. with New thing.; Other thing.. Ask the maintainer yes or no. On a yes, ' +
    'run: run-queue.sh queuedir fold tools M "Folded things." new other'])
})

test('ALONE, no answer or a FOLD that names no item of the list prints queued alone', async () => {
  for (const answer of ['ALONE', '', 'FOLD M new nowhere · X.', 'FOLD M other mid · X.']) {
    const w = proposing(SAME, answer)
    await propose(w, 'tools', 'new', TEXT)
    assert.deepEqual(w.printed, ['queued alone'], answer)
  }
})

test('no overlap in the lane, only a building item, or another lane: no session', async () => {
  for (const [lines, building] of [[[], []], [['app/x (Other thing.): a.rs'], []], [['tools/other (Other thing.): a.rs'], ['Other thing.']],
    [['tools/other later (Other thing.): a.rs'], []]]) {
    const w = proposing(lines, 'ALONE', building)
    await propose(w, 'tools', 'new', TEXT)
    assert.deepEqual([w.asked.length, w.printed], [0, []])
  }
})
