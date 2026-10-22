// ship-docs (runner/ts/shipdocs.ts and its checks; it was ship.py) on a made-up build folder:
// --changelog: the section goes under "## Unreleased" only when each line is a tagged bullet and no sentence is over
// 25 words (the build's own writing-std check); else nothing is written and the lines are named. Past sections are
// not checked. --remove: the item leaves the Bugs or the Queue, renumbered; one in dev/tests-work.md leaves there; a
// title in neither is refused with nothing written; a look item needs its side-by-side picture unless nothing is
// visible yet. --in-progress: only the shipping runner's own line of "## In progress" changes. Each run refuses the
// hand cursor under dashboard/ and a picture that shows a real word. Real git and the tool itself: shipdocsworld.test.mjs.
// Run by node's own test runner:
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { Failed } from '../../../pictures/realwords.ts'
import { shipDocs } from '../shipdocs.ts'

const WT = '/w/pr-watch-work/dev'
const OLD = '## v1.2.3 · 2026-10-01\n\n### Old\n\n- **Fixed** ' + Array(30).fill('old').join(' ') + '.\n'
const CHANGELOG = '# Changelog\n\nThe intro.\n\n' + OLD
const WORK = `# Work

## In progress

Next: A feature.
Next bug: The first bug.

**Live install state:** on.

## Bugs (in order)

Worked by the bug runner.

1. **The first bug.** *(S · bug)* One.
2. **The second bug.** *(S · bug)* Two,
   on two lines.

## Queue (in order)

1. **A feature.** *(S · feature)* Stays.
2. **Another feature.** *(S · feature)* Stays too.

## Later (parked, not in the queue)

- later
`
const IN_PROGRESS = 'Next: A feature.\nNext bug: The first bug.\n'
const CHECK = `${WT}/skills/writing-std/check.py`

// A section whose bullet's second sentence has this many words
const section = (words, tag = '**Fixed**') =>
  `### A fix\n\n- ${tag} Nothing changes for you, only a test. ` + Array(words).fill('word').join(' ') + '.\n'

// The writing-std check's stand-in: each sentence over 25 words, by its line, as the real one says them
function writing(text, path) {
  const long = []
  text.split('\n').forEach((line, i) => {
    for (const sentence of line.split(/[.!?](?:\s|$)/)) {
      const count = (sentence.match(/\w+/g) ?? []).length
      if (count > 25) long.push(`${path}:${i + 1}: ${count} words, starting ${sentence.split(/\s+/).filter(Boolean).slice(0, 8).join(' ')} …`)
    }
  })
  return { status: long.length ? 1 : 0, out: (long.join('\n') || 'no sentence over 25 words') + '\n', err: '' }
}

// A made-up build folder: its files by path, what the build adds; each file written in written
function world({ files = {}, folder = WT, added = [], pictures = [], shows = {}, check } = {}) {
  const w = {
    tools: '/t', folder, written: {},
    files: { [`${WT}/CHANGELOG.md`]: CHANGELOG, [`${WT}/WORK.md`]: WORK, [CHECK]: 'the check', ...files },
    read: (path) => {
      if (!(path in w.files)) throw new Error(`no ${path}`)
      return w.files[path]
    },
    isFile: (path) => path in w.files,
    write: (path, text) => {
      w.files[path] = text
      w.written[path] = text
    },
    added: () => added,
    pictures: () => pictures,
    shows: (name) => {
      const said = shows[name] ?? []
      if (said instanceof Error) throw said
      return said
    },
    writing: (path, file) => (check ? check(path, file) : writing(w.files[file], file)),
  }
  return w
}
const ship = (w, ...args) => shipDocs(w, WT, args)
const changelog = (text, more = {}) => {
  const w = world({ ...more, files: { '/s/section.md': text, ...more.files } })
  return { w, said: ship(w, '--changelog', '/s/section.md', ...(more.args ?? [])) }
}

test('a 25-word sentence passes and goes under Unreleased; past sections are not checked', () => {
  const { w, said } = changelog(section(25))
  assert.equal(said, '')
  assert.equal(w.written[`${WT}/CHANGELOG.md`], '# Changelog\n\nThe intro.\n\n## Unreleased\n\n' + section(25).trim() + '\n\n' + OLD)
})

test('a 26-word sentence is refused naming its line, and nothing is written', () => {
  const { w, said } = changelog(section(26))
  assert.match(said, /writing-std/)
  assert.match(said, /Split these sentences:\n {2}\/s\/section\.md:3: 26 words/)
  assert.deepEqual(w.written, {})
})

test('an untagged bullet is refused; with a long sentence both are named together', () => {
  let { w, said } = changelog(section(5, '**Rules**'))
  assert.match(said, /These lines break it:\n {2}- \*\*Rules\*\* Nothing changes/)
  assert.doesNotMatch(said, /Split these sentences/)
  assert.deepEqual(w.written, {})
  ;({ said } = changelog(section(26, '**Rules**')))
  assert.match(said, /These lines break it:/)
  assert.match(said, /section\.md:3: 26 words/)
})

test('a build without the check is refused; a crash of the check is named as one, not as long sentences', () => {
  const missing = world({ files: { '/s/section.md': section(3) } })
  delete missing.files[CHECK]
  assert.match(ship(missing, '--changelog', '/s/section.md'), /\/w\/pr-watch-work\/dev\/skills\/writing-std\/check\.py is missing/)
  assert.deepEqual(missing.written, {})
  const { w, said } = changelog(section(3), { check: () => ({ status: 1, out: '', err: 'RuntimeError: Boom\n' }) })
  assert.match(said, /skills\/writing-std\/check\.py failed \(exit 1\):\n {2}RuntimeError: Boom/)
  assert.doesNotMatch(said, /Split these sentences/)
  assert.deepEqual(w.written, {})
})

test('a dated section goes at the top as it is; a line written into CHANGELOG.md by hand is refused', () => {
  let { w, said } = changelog('## 2026-10-01 · A change\n\n- **Added** A thing.', { args: ['--dated', 'x'] })
  assert.equal(said, '')
  assert.equal(w.written[`${WT}/CHANGELOG.md`], '# Changelog\n\nThe intro.\n\n## 2026-10-01 · A change\n\n- **Added** A thing.\n\n' + OLD)
  ;({ w, said } = changelog(section(3), { files: { [`${WT}/CHANGELOG.md`]: CHANGELOG + 'A plain line.\n' } }))
  assert.match(said, /These lines break it:\n {2}A plain line\.\n\(already in CHANGELOG\.md: fix them there; nothing was written\)/)
  assert.deepEqual(w.written, {})
})

test('a title in the Bugs or the Queue is dropped and that list renumbered', () => {
  let w = world()
  assert.equal(ship(w, '--remove', 'The first bug.'), '')
  assert.equal(w.written[`${WT}/WORK.md`], WORK.replace('1. **The first bug.** *(S · bug)* One.\n2. ', '1. '))
  w = world()
  assert.equal(ship(w, '--remove', 'A feature.'), '')
  assert.equal(w.written[`${WT}/WORK.md`], WORK.replace('1. **A feature.** *(S · feature)* Stays.\n2. ', '1. '))
})

test('a title in neither list is refused with nothing written', () => {
  const w = world({ files: { '/s/section.md': section(3) } })
  const said = ship(w, '--changelog', '/s/section.md', '--remove', 'A third bug.', '--in-progress', 'Nothing.')
  assert.match(said, /ship-docs --remove: not found: A third bug\./)
  assert.match(said, /nothing was written/)
  assert.deepEqual(w.written, {})
})

test('a whole title drops only its item when a longer title starts the same', () => {
  const longer = '3. **Another feature. On the tools page.** *(S · feature)* Stays.\n'
  const w = world({ files: { [`${WT}/WORK.md`]: WORK.replace('\n\n## Later', '\n' + longer + '\n## Later') } })
  assert.equal(ship(w, '--remove', 'Another feature.'), '')
  assert.equal(w.written[`${WT}/WORK.md`], WORK.replace('2. **Another feature.** *(S · feature)* Stays too.\n',
    longer.replace('3. ', '2. ')))
})

test("a title in the tests runner's queue leaves there first; WORK.md's copy stays", () => {
  const tests = (title) => `# Tests\n\n## Queue (in order)\n\n1. **${title}** *(S · bug)* One.\n\n`
  let w = world({ files: { [`${WT}/dev/tests-work.md`]: tests('The first bug.') } })
  assert.equal(ship(w, '--remove', 'The first bug.'), '')
  assert.doesNotMatch(w.written[`${WT}/dev/tests-work.md`], /The first bug/)
  assert.equal(w.written[`${WT}/WORK.md`], WORK)
  w = world({ files: { [`${WT}/dev/tests-work.md`]: tests('tests.a.A.test_x fails on v1.') } })
  assert.equal(ship(w, '--remove', 'tests.a.A.test_x fails on v1.'), '')
  assert.match(w.written[`${WT}/dev/tests-work.md`], /## Queue \(in order\)/)
  assert.doesNotMatch(w.written[`${WT}/dev/tests-work.md`], /test_x/)
  assert.match(ship(world({ files: { [`${WT}/dev/tests-work.md`]: w.written[`${WT}/dev/tests-work.md`] } }), '--remove',
    'tests.a.A.test_x fails on v1.'), /not found/)
})

const LOOK = '1. **The header takes the mockup\'s look.** *(S · polish)* Copy\n   `dev/mockups/mineheader/mineheader.png`, A.\n'
const HIDDEN = '1. **A log of what moved.** *(M · feature)* The first part (to dev/mockups/pulse/pulse.png panel B). Nothing\n' +
  '   visible yet. Tests: each kind once.\n'
const first = (item) => ({ [`${WT}/WORK.md`]: WORK.replace('1. **A feature.** *(S · feature)* Stays.\n', item) })

test('a look item without its side-by-side picture is refused, naming the mockup and the command; with one it ships', () => {
  let w = world({ files: first(LOOK) })
  const said = ship(w, '--remove', "The header takes the mockup's look.")
  assert.match(said, /this item names a mockup \(mockups\/mineheader\)/)
  assert.ok(said.includes(`/t/run-queue.sh side-by-side <built.png> <mockup.png> --out ${WT}/tests/looks/<item>.png`))
  assert.match(said, /it draws the mockup again from its page with neutral names/)
  assert.deepEqual(w.written, {})
  w = world({ files: first(LOOK), pictures: ['tests/looks/mineheader.png'] })
  assert.equal(ship(w, '--remove', "The header takes the mockup's look."), '')
})

test('an accepted picture counts as a mockup, in the Bugs too; nothing visible yet needs no picture', () => {
  const accepted = '1. **The picker.** *(S · polish)* Look: specs/panel-picker-accepted.png and dev/specs/logs-accepted-events.png.\n'
  assert.match(ship(world({ files: first(accepted) }), '--remove', 'The picker.'),
    /names a mockup \(dev\/specs\/logs-accepted-events\.png, specs\/panel-picker-accepted\.png\)/)
  const bug = world({ files: { [`${WT}/WORK.md`]: WORK.replace('*(S · bug)* One.', '*(S · bug)* Look: specs/panel-picker-accepted.png.') } })
  assert.match(ship(bug, '--remove', 'The first bug.'), /names a mockup \(specs\/panel-picker-accepted\.png\)/)
  assert.equal(ship(world({ files: first(HIDDEN) }), '--remove', 'A log of what moved.'), '')
  assert.match(ship(world({ files: first(HIDDEN.replace('Nothing\n   visible yet. ', '')) }), '--remove', 'A log of what moved.'),
    /names a mockup \(mockups\/pulse\)/)
  assert.notEqual(ship(world({ files: first(HIDDEN.replace('Nothing\n   visible yet. ', 'Nothing visible changes beyond it. ')) }),
    '--remove', 'A log of what moved.'), '')
})

// The same for each runner: <own> its line, <label> its label, <text> the next item it ships
for (const [runner, folder, own, label, text] of [['feature', WT, 'Next: A feature.', 'Next:', 'Another feature.'],
  ['bug', '/w/pr-watch-work/bugs', 'Next bug: The first bug.', 'Next bug:', 'The second bug.']]) {
  const after = (before, given = text, lines = IN_PROGRESS) => {
    const w = world({ folder, files: { [`${WT}/WORK.md`]: WORK.replace(lines, before) } })
    assert.equal(ship(w, '--in-progress', given), '')
    return w.written[`${WT}/WORK.md`]
  }
  const shipped = WORK.replace(own, `${label} ${text}`)
  test(`the ${runner} runner's --in-progress changes only its own line, its label not doubled`, () => {
    assert.equal(after(IN_PROGRESS), shipped)
    assert.equal(after(IN_PROGRESS, `${label}  ${text}\n`), shipped)
  })
  test(`the ${runner} runner's missing line is added in its place; with neither, above the install state`, () => {
    assert.equal(after(IN_PROGRESS.replace(own + '\n', '')), shipped)
    assert.equal(after('', text, IN_PROGRESS + '\n'), WORK.replace(IN_PROGRESS + '\n', `${label} ${text}\n\n`))
  })
}

test('the hand cursor under dashboard/ is refused with its lines, in order; vendor/ is aside', () => {
  const w = world({ added: [['dashboard/ui/rows/rows.css', 4, 'button:hover { cursor: pointer; }'],
    ['dashboard/index.html', 2, '.tile { CURSOR : Pointer; }'], ['dashboard/vendor/xterm.css', 1, '.x { cursor: pointer; }'],
    ['dashboard/ui/rows/rows.css', 3, '.grip { cursor: grab; }']] })
  assert.equal(ship(w, '--remove', 'A feature.'), 'ship-docs: this build sets the hand cursor (`cursor: pointer`). PR Watch ' +
    'feels like a Mac app: a plain control\nhas the arrow (DECISIONS.md), and tests/test_native.py fails on the hand after ' +
    'the release. A link has the hand\nwithout it. Take these lines out, a mockup\'s `cursor: pointer` too, then run ' +
    'ship-docs again:\n  dashboard/index.html:2: .tile { CURSOR : Pointer; }\n  dashboard/ui/rows/rows.css:4: button:hover { cursor: pointer; }')
  assert.deepEqual(w.written, {})
  assert.equal(ship(world({ added: [['dashboard/vendor/x.css', 1, 'a { cursor: pointer; }']] }), '--remove', 'A feature.'), '')
})

test('the hand and a bad changelog are named together', () => {
  const { said } = changelog('### The rows\n\nA plain paragraph.\n', { added: [['dashboard/native.css', 1, 'a { cursor: pointer; }']] })
  assert.match(said, /dashboard\/native\.css:1: a \{ cursor: pointer; \}/)
  assert.match(said, /These lines break it:\n {2}A plain paragraph\./)
})

test("a picture that shows a real word is refused, naming it and its half; one that cannot be read too", () => {
  const pictures = ['tests/looks/a.png', 'tests/looks/b.png']
  let w = world({ pictures, shows: { 'tests/looks/a.png': [['XYZ-4672', 'the built half'], ['Lindqvist', 'the mockup half']] } })
  const said = ship(w, '--remove', 'A feature.')
  assert.ok(said.startsWith("ship-docs: tests/looks/a.png still shows real words, and PR Watch's tracked files keep none:\n" +
    '  XYZ-4672, in the built half\n  Lindqvist, in the mockup half\n\nDraw it again with /t/run-queue.sh side-by-side: ' +
    "--blur-built blurs the built half's words"), said)
  assert.deepEqual(w.written, {})
  w = world({ pictures, shows: { 'tests/looks/b.png': new Failed('readwords: Vision is not there') } })
  assert.equal(ship(w, '--remove', 'A feature.'), 'ship-docs: the words of tests/looks/b.png could not be read, so real names ' +
    'cannot be ruled out: readwords: Vision is not there')
  assert.equal(ship(world({ pictures }), '--remove', 'A feature.'), '')
})
