// The daily docs sweep's item (run-queue.sh docsweep: tools/docsweep.mjs, docsitem.ts): a release that renamed a button
// queues one S · docs item for the page that still names it, through the real queue-add; the pictures of that page
// listed for re-shooting at their size; one item, a bullet per page, its drifts bundled; only a dev page on the named list is
// queued, in the tools lane; a page whose sweep item still waits is left, a sweep item that waits folds into the new one; nothing queued
// when nothing drifted; begin starts from the release the last sweep saw. The session around it: docsweep.test.mjs.
// Everything in temp folders (a tools root, a made-up clone), never the live inbox, state/ or queue folder.
// Run: node --test runner/ts/tests/docsweepqueue.test.mjs
import assert from 'node:assert/strict'
import { spawn, spawnSync } from 'node:child_process'
import { existsSync, mkdirSync, readdirSync, readFileSync, realpathSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { test } from 'node:test'
import { fileURLToPath } from 'node:url'
import { crc32, deflateSync } from 'node:zlib'
import { filesIn } from '../item.mjs'
import { standIn } from './queuekit.mjs'
import { tempDir } from './tempdir.mjs'

const CLI = fileURLToPath(new URL('../cli.mjs', import.meta.url))
const CARDS = '# Cards\n\nPress **Check** to look again.\n\n![The cards](cards.png)\n\n<img src="cards-open.png" width="400">\n' +
  '\n![Gone](gone.png) and `![a ticket\'s file](attachment/content/123)`\n'
const CARDS_PAGE = 'docs/using/cards/README.md'

// A real PNG of that size, one grey pixel row after row
function png(width, height) {
  const chunk = (kind, data) => {
    const len = Buffer.alloc(4)
    len.writeUInt32BE(data.length)
    const crc = Buffer.alloc(4)
    crc.writeUInt32BE(crc32(Buffer.concat([Buffer.from(kind), data])))
    return Buffer.concat([len, Buffer.from(kind), data, crc])
  }
  const head = Buffer.alloc(13)
  head.writeUInt32BE(width, 0)
  head.writeUInt32BE(height, 4)
  head.set([8, 0, 0, 0, 0], 8)
  const rows = Buffer.concat(Array.from({ length: height }, () => Buffer.from([0, ...Array(width).fill(0x80)])))
  return Buffer.concat([Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]), chunk('IHDR', head),
    chunk('IDAT', deflateSync(rows)), chunk('IEND', Buffer.alloc(0))])
}

const put = (path, data) => {
  mkdirSync(dirname(path), { recursive: true })
  writeFileSync(path, data)
}
const git = (folder, ...args) => spawnSync('git', ['-C', folder, '-c', 'user.name=t', '-c', 'user.email=t@t', ...args],
  { encoding: 'utf8' }).stdout.trim()
function repo(folder, files) {
  for (const [name, data] of Object.entries(files)) put(join(folder, name), data)
  git(folder, 'init', '-q', '-b', 'main')
  git(folder, 'add', '-A')
  git(folder, 'commit', '-q', '-m', 'start')
}

// A tools root, a pr-watch clone tagged v1.3.1 and its build folder's WORK.md (<more> in its Queue, <waiting> in its
// Waiting), for the test <it>
function sweeping(it) {
  const d = realpathSync(tempDir(it, 'docsweep'))
  const t = join(d, 'tools')
  put(join(t, 'state', 'queue.log'), '')
  const clone = join(d, 'pr-watch')
  repo(clone, { 'README.md': '# PR Watch\n\n![The dashboard](docs/using/dashboard.png)\n', [CARDS_PAGE]: CARDS,
    'docs/using/cards/cards.png': png(40, 20), 'docs/using/cards/cards-open.png': png(30, 12),
    'docs/using/dashboard.png': png(64, 32), 'dev/devboard/README.md': '# The dev board\n\n![The board](board.png)\n',
    'dev/devboard/board.png': png(20, 10) })
  git(clone, 'tag', 'v1.3.1')
  standIn(t)                                        // the program that runs queuedir's moves
  const env = { ...process.env, HOME: d, PR_WATCH_TOOLS: t, PR_WATCH_REPO: clone }
  for (const k of ['LANE', 'HELD', 'WHO']) delete env[k]
  const s = {
    t, clone, env,
    // <text> queued in the queue folder (queue-add), then parked when <park>: what waits for the sweep to see
    queued: (name, text, park = false) => {
      const file = join(d, name + '.txt')
      put(file, text)
      const run = (...args) => spawnSync(process.execPath, ['--no-warnings', CLI, ...args], { encoding: 'utf8', env })
      const added = run('queue-add', name, file, '--force', '--lane', 'app')
      assert.equal(added.status, 0, name + added.stderr)
      if (park) {
        run('queuedir', 'park', 'app', name, 'waits')   // its push fails (no origin here): the move is made all the same
        assert.ok(existsSync(join(t, 'queue', 'parked', 'app', name + '.json')), name)
      }
    },
    sweep: (...args) => {
      const r = spawnSync(process.execPath, ['--no-warnings', CLI, 'docsweep', ...args], { encoding: 'utf8', env })
      assert.equal(r.status, 0, r.stdout + r.stderr)
      return r.stdout.trim()
    },
    items: (lane = 'app') => {                   // { id: text } of the items in the lane's queue folder
      const root = join(t, 'queue')
      return Object.fromEntries(filesIn(root, join(root, lane)).map((i) => [i.name, i.text]))
    },
    inbox: () => (existsSync(join(t, 'inbox')) ? readdirSync(join(t, 'inbox')) : []),   // what is left in the inbox
    record: () => JSON.parse(readFileSync(join(t, 'state', 'docsweep.json'), 'utf8')),
  }
  return s
}
const only = (s) => {
  const texts = Object.values(s.items())
  assert.equal(texts.length, 1, JSON.stringify(s.items()))
  return texts[0]
}

test('a release that renamed a button queues one item for the page that names it', (t) => {
  const s = sweeping(t)
  s.sweep('begin')
  s.sweep('drift', CARDS_PAGE, 'Press Check', 'Check now', 'v1.3.1')
  assert.equal(s.sweep('queue'), `1 queued: ${CARDS_PAGE}`)
  assert.deepEqual(Object.keys(s.items()), ['docs-sweep'])   // a docs item first among the S, by the turns
  const text = only(s)
  assert.ok(text.startsWith(`**Docs sweep: ${CARDS_PAGE}.** *(S · docs)*\n`), text)
  assert.ok(text.includes(`\n- ${CARDS_PAGE}\n  - It still says Press Check; it is Check now since v1.3.1.\n`), text)
  assert.ok(text.includes('Confirmed: the maintainer, 2026-10-13: "dont forget a docs sweep periodically'))
  assert.deepEqual(s.record().queued, [CARDS_PAGE])
  assert.equal(git(s.clone, 'status', '--short'), '')   // no page changed
})

test('a picture of a changed page is listed for re-shooting at its size; another page\'s, a missing one and a link in code are not', (t) => {
  const s = sweeping(t)
  s.sweep('begin')
  s.sweep('drift', CARDS_PAGE, 'Press Check', 'Check now', 'v1.3.1')
  s.sweep('queue')
  const text = only(s)
  const with_ = 'with docs/development/make-screenshots.sh (themes.png: make-theme-preview.sh)'
  assert.ok(text.includes(`- Re-shoot docs/using/cards/cards.png: ${with_}, at its size (40 × 20 px), never by hand.\n`))
  assert.ok(text.includes(`- Re-shoot docs/using/cards/cards-open.png: ${with_}, at its size (30 × 12 px), never by hand.\n`))
  for (const not of ['dashboard.png', 'gone.png', 'attachment']) assert.ok(!text.includes(not), not)
})

test('one item, a bullet per page, its drifts bundled, a picture named by the session kept; over four pages an M', (t) => {
  const s = sweeping(t)
  s.sweep('begin')
  s.sweep('drift', 'README.md', 'Check', 'Check now', 'v1.3.1')
  s.sweep('drift', CARDS_PAGE, 'Press Check', 'Check now', 'v1.3.1')
  s.sweep('drift', 'README.md', 'five tabs', 'six tabs', 'v1.3.0')
  assert.equal(s.sweep('queue'), `2 queued: README.md, ${CARDS_PAGE}`)
  const text = only(s)
  assert.ok(text.startsWith(`**Docs sweep: README.md, ${CARDS_PAGE}.** *(S · docs)*\n`), text)
  assert.ok(text.includes('\n- README.md\n  - It still says Check; it is Check now since v1.3.1.\n' +
    '  - It still says five tabs; it is six tabs since v1.3.0.\n  - Re-shoot docs/using/dashboard.png: with'), text)
  assert.ok(text.includes(`\n- ${CARDS_PAGE}\n  - It still says Press Check;`))
  assert.equal(text.split('Confirmed: the maintainer, 2026-10-13').length - 1, 1)
  const many = sweeping(t)
  many.sweep('begin')
  for (let n = 0; n < 5; n++) many.sweep('drift', `docs/p${n}.md`, 'old', 'new', 'v1.3.1')
  many.sweep('queue')
  assert.ok(only(many).startsWith('**Docs sweep: docs/p0.md, docs/p1.md, docs/p2.md, docs/p3.md, docs/p4.md.** *(M · docs)*\n'))
})

test('a picture alone queues its page with the release its look changed in', (t) => {
  const s = sweeping(t)
  s.sweep('begin')
  s.sweep('picture', 'README.md', 'docs/using/dashboard.png', 'v1.3.1')
  s.sweep('queue')
  const text = only(s)
  assert.ok(text.startsWith('**Docs sweep: README.md.** *(S · docs)*\n'))
  assert.ok(text.includes('  - Re-shoot docs/using/dashboard.png, its look changed in v1.3.1: with'))
})

test('a dev page off the named list is never queued: neither its drift nor its pictures', (t) => {
  const s = sweeping(t)
  s.sweep('begin')
  s.sweep('drift', 'dev/devboard/README.md', 'the Gate box', 'the Gate room', 'v1.3.1')
  s.sweep('picture', 'dev/devboard/README.md', 'dev/devboard/board.png', 'v1.3.1')
  assert.equal(s.sweep('queue'), 'nothing drifted')
  assert.deepEqual(s.items(), {})
  assert.deepEqual(s.items('tools'), {})
  s.sweep('begin')
  s.sweep('drift', './dev/devboard/README.md', 'the Gate box', 'the Gate room', 'v1.3.1')
  s.sweep('drift', 'README.md', 'Check', 'Check now', 'v1.3.1')
  assert.equal(s.sweep('queue'), '1 queued: README.md')
  const text = only(s)
  assert.ok(text.startsWith('**Docs sweep: README.md.** *(S · docs)*\n'), text)
  assert.ok(!text.includes('dev/'), text)
})

test('a drifted dev page on the named list queues a tools item; an app page keeps its own item (the maintainer, 2026-10-27)', (t) => {
  const s = sweeping(t)
  s.sweep('begin')
  s.sweep('drift', 'dev/specs/devboard.md', 'per-runner dropdowns', 'one SETTINGS table', 'v1.3.1')
  s.sweep('drift', 'dev/specs/cardtop-proposal.html', 'a', 'b', 'v1.3.1')
  s.sweep('drift', 'README.md', 'Check', 'Check now', 'v1.3.1')
  assert.equal(s.sweep('queue'), '2 queued: dev/specs/devboard.md, README.md')
  assert.ok(only(s).startsWith('**Docs sweep: README.md.** *(S · docs)*\n'))
  const tools = Object.values(s.items('tools'))
  assert.equal(tools.length, 1, JSON.stringify(tools))
  assert.ok(tools[0].startsWith('**Docs sweep: dev/specs/devboard.md.** *(S · docs)*\n'), tools[0])
  assert.ok(!tools[0].includes('cardtop') && !tools[0].includes('README.md\n'), tools[0])
})

test('new pages fold into the sweep item that waits in the Queue, a maintainer line kept', (t) => {
  const s = sweeping(t)
  const old = '**Docs sweep: README.md.** *(S · docs)*\nThe docs sweep of 2026-10-19 found these pages no longer match ' +
    'the app.\n- README.md\n  - It still says Check; it is Check now since v1.3.1.\n' +
    'Change only what drifted; the page\'s other words stay.\nConfirmed: the maintainer, 2026-10-13: "dont forget a docs sweep periodically to keep "\n' +
    'Confirmed: the maintainer, 2026-10-20: "fold them"\n'
  s.queued('docs-sweep-old', old)
  s.sweep('begin')
  s.sweep('drift', CARDS_PAGE, 'Press Check', 'Check now', 'v1.3.1')
  s.sweep('drift', 'README.md', 'other', 'new', 'v1.3.1')   // waits already: left
  assert.equal(s.sweep('queue'), `1 queued: ${CARDS_PAGE} · 1 already queued: README.md`)
  const text = only(s)                              // the old pair went out, the new one holds both
  assert.ok(text.startsWith(`**Docs sweep: README.md, ${CARDS_PAGE}.** *(S · docs)*\n`), text)
  assert.ok(text.includes('\n- README.md\n  - It still says Check; it is Check now since v1.3.1.\n'), text)
  assert.ok(!text.includes('it is new since'))
  assert.ok(text.includes(`\n- ${CARDS_PAGE}\n  - It still says Press Check;`))
  assert.ok(text.includes('"fold them"'))           // a maintainer line stays
  assert.equal(text.split('Confirmed: the maintainer, 2026-10-13').length - 1, 1)
})

test('new pages fold into a sweep item that waits in the inbox, its file gone; an old-style one folds too', (t) => {
  const s = sweeping(t)
  s.sweep('begin')
  s.sweep('drift', 'README.md', 'Check', 'Check now', 'v1.3.1')
  s.sweep('queue')
  s.sweep('begin')
  s.sweep('drift', CARDS_PAGE, 'Press Check', 'Check now', 'v1.3.1')
  assert.equal(s.sweep('queue'), `1 queued: ${CARDS_PAGE}`)
  let text = only(s)
  assert.ok(text.startsWith(`**Docs sweep: README.md, ${CARDS_PAGE}.** *(S · docs)*\n`), text)
  assert.ok(text.includes('\n- README.md\n  - It still says Check;'))
  const older = sweeping(t)
  put(join(older.t, 'inbox', '02-docs-readme-md.item'), '**README.md still says Check; it is Check now since v1.3.1.** ' +
    '*(S · docs)*\nThe docs sweep of 2026-10-19 found README.md no longer matches the app.\n- It still says Check; it ' +
    'is Check now since v1.3.1.\nChange only what drifted; the page\'s other words stay.\nConfirmed: the maintainer, 2026-10-13: "x"\n')
  older.sweep('begin')
  older.sweep('drift', CARDS_PAGE, 'Press Check', 'Check now', 'v1.3.1')
  older.sweep('queue')
  text = only(older)
  assert.deepEqual(older.inbox(), [])               // the old file is gone
  assert.ok(text.startsWith(`**Docs sweep: README.md, ${CARDS_PAGE}.**`), text)
  assert.ok(text.includes('\n- README.md\n  - It still says Check; it is Check now since v1.3.1.\n'), text)
})

test('a page whose sweep item still waits (queue folder, parked, inbox) is left', (t) => {
  const queued = `**${CARDS_PAGE} still says Press Check; it is Check now since v1.3.1.** *(S · docs)* x\n`
  for (const where of ['queue', 'parked', 'inbox']) {
    const s = sweeping(t)
    if (where === 'inbox') put(join(s.t, 'inbox', '02-docs-cards.item'), queued)
    else s.queued('docs-cards', queued, where === 'parked')
    s.sweep('begin')
    s.sweep('drift', CARDS_PAGE, 'Press Check', 'Check now', 'v1.3.1')
    assert.equal(s.sweep('queue'), `0 queued · 1 already queued: ${CARDS_PAGE}`, where)
    assert.deepEqual(Object.keys(s.items()), where === 'queue' ? ['docs-cards'] : [], where)
    assert.deepEqual(s.inbox(), where === 'inbox' ? ['02-docs-cards.item'] : [], where)
  }
})

test('paths written from here or in full are tidied', (t) => {
  const s = sweeping(t)
  s.sweep('begin')
  assert.equal(s.sweep('drift', `./${CARDS_PAGE}`, 'Press Check', 'Check now', 'v1.3.1'), `drift on ${CARDS_PAGE}`)
  assert.equal(s.sweep('picture', `${s.clone}/README.md`, './docs/using/dashboard.png', 'v1.3.1'),
    'picture to re-shoot on README.md: docs/using/dashboard.png')
  s.sweep('drift', 'README.md', 'Check', 'Check now', 'v1.3.1')
  assert.equal(s.sweep('queue'), `2 queued: ${CARDS_PAGE}, README.md`)
  assert.equal(only(s).split('Re-shoot docs/using/dashboard.png').length - 1, 1)
})

test('notes written at once are all kept', async (t) => {
  const s = sweeping(t)
  s.sweep('begin')
  const runs = Array.from({ length: 8 }, (_, n) => new Promise((done) =>
    spawn(process.execPath, ['--no-warnings', CLI, 'docsweep', 'drift', `docs/p${n}.md`, 'old', 'new', 'v1.3.1'],
      { env: s.env, stdio: 'ignore' }).on('exit', done)))
  assert.deepEqual(await Promise.all(runs), Array(8).fill(0))
  assert.deepEqual(s.record().drifts.map((d) => d.page).sort(), Array.from({ length: 8 }, (_, n) => `docs/p${n}.md`))
})

test('nothing queued when nothing drifted', (t) => {
  const s = sweeping(t)
  s.sweep('begin')
  assert.equal(s.sweep('queue'), 'nothing drifted')
  assert.deepEqual(s.items(), {})
  assert.deepEqual(s.record().queued, [])
})

test('begin starts from the release the last finished sweep saw, the same one again after one that did not finish', (t) => {
  const s = sweeping(t)
  assert.deepEqual(JSON.parse(s.sweep('begin')), { from: '', upto: 'v1.3.1' })
  s.sweep('queue')
  put(join(s.clone, 'CHANGELOG.md'), '## v1.4.0\n')
  git(s.clone, 'add', '-A')
  git(s.clone, 'commit', '-q', '-m', 'v1.4.0')
  git(s.clone, 'tag', 'v1.4.0')
  assert.equal(s.sweep('begin'), '{"from": "v1.3.1", "upto": "v1.4.0"}')   // as Python's json.dumps
  assert.deepEqual(s.record().drifts, [])           // afresh
  s.sweep('queue', '--unfinished')                  // cut by the usage limit
  git(s.clone, 'commit', '-q', '--allow-empty', '-m', 'v1.4.1')
  git(s.clone, 'tag', 'v1.4.1')
  assert.deepEqual(JSON.parse(s.sweep('begin')), { from: 'v1.3.1', upto: 'v1.4.1' })
  s.sweep('queue')
  assert.equal(JSON.parse(s.sweep('begin')).from, 'v1.4.1')
})
