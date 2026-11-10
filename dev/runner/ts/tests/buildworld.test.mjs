// The build loop's real world (runner/ts/buildworld.mjs) on a made-up clone in folder mode: the item being shipped is
// hidden from the next pick by the title the loop gave to ship, not by the build's commit subject (a session shortens
// the title: 30 of 30 recent commits); a pass applies the inbox into the lane's folder. Run by node's own test runner:
//   node --test runner/ts/tests/buildworld.test.mjs
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { existsSync, mkdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { test } from 'node:test'
import { envOf, git, item, queueClone } from './queuekit.mjs'

const BUILDWORLD = new URL('../buildworld.mjs', import.meta.url).href
const WORLD = new URL('../world.mjs', import.meta.url).href
const SHIPWORLD = new URL('../shipworld.mjs', import.meta.url).href

// A fake cli.mjs for the ship: it answers "shipped" at once
const SHIP_CLI = "import { writeFileSync } from 'node:fs'\nwriteFileSync(process.argv[4], 'shipped\\n')\n"

// <code> run with w (the build world of the clone's app lane, its ship a fake) and f (its folders); what it printed
function inWorld(k, code, env = {}) {
  const cli = k.write('ship-cli.mjs', SHIP_CLI)
  const ran = spawnSync(process.execPath, ['--no-warnings', '--input-type=module', '-e', `
import { existsSync, writeFileSync } from 'node:fs'
import { buildWorld } from '${BUILDWORLD}'
import { folders } from '${WORLD}'
const f = folders()
const w = buildWorld(f, { node: process.execPath, cli: '${cli}', again: 0 })
${code}`], { encoding: 'utf8', env: envOf(k.tools, env) })
  if (ran.status) throw new Error(ran.stderr)
  return ran.stdout.trim().split('\n').at(-1)
}

function appClone(it) {
  const k = queueClone(it)
  k.run('queuedir', ['ensure'])
  return k
}

test('the item being shipped is hidden from the next pick though its commit subject is a shortened title', (it) => {
  const k = appClone(it)
  const long = 'The title column (32 px), not 14 px.'
  k.node(`q.add('app', 'long', ${JSON.stringify(item(long, 'S', 'bug'))}); q.add('app', 'other', ${JSON.stringify(item('Other one.'))}); q.save('add')`)
  git(k.clone, 'commit', '-q', '--allow-empty', '-m', 'The title column')
  const sha = git(k.clone, 'rev-parse', 'HEAD')
  const out = inWorld(k, `
const pick = () => w.workAt('${sha}').map((q) => q.title)
const before = pick()
const shipping = w.ship('${sha}', ${JSON.stringify(long)})
const during = pick()
await shipping
console.log(JSON.stringify([before, during]))`)
  const [before, during] = JSON.parse(out)
  assert.equal(before.length, 2)
  assert.deepEqual(during, ['Other one.'])
})

test('the first item shipped (no title given) is hidden by its commit subject once its commit is on main', (it) => {
  const k = appClone(it)
  k.node(`q.add('app', 'one', ${JSON.stringify(item('Shipping one.', 'S', 'bug'))}); q.add('app', 'other', ${JSON.stringify(item('Other one.'))}); q.save('add')`)
  git(k.clone, 'commit', '-q', '--allow-empty', '-m', 'Shipping one.')
  const sha = git(k.clone, 'rev-parse', 'HEAD')
  const main = git(k.clone, 'rev-parse', 'origin/main')
  const out = inWorld(k, `
const shipping = w.ship('${sha}', '')
const during = w.workAt('${main}').map((q) => q.title)
await shipping
console.log(JSON.stringify(during))`)
  assert.deepEqual(JSON.parse(out), ['Other one.'])
})

test("a pass in folder mode applies the lane's inbox: a hand-dropped item comes in, a remove file is left", (it) => {
  const k = appClone(it)
  k.node(`q.add('app', 'old-one', ${JSON.stringify(item('Old one.'))}); q.save('add')`)
  mkdirSync(join(k.tools, 'inbox'), { recursive: true })
  writeFileSync(join(k.tools, 'inbox', '01-new.item'), item('A new one.'))
  writeFileSync(join(k.tools, 'inbox', 'remove-old.txt'), 'Old one\n')
  inWorld(k, 'console.log(JSON.stringify(w.applyInbox()))')
  assert.deepEqual(k.folder('app'), ['a-new-one.json', 'old-one.json'])
})

test("a part built: the ship puts the new text in the item's file and it stays queued", (it) => {
  const k = appClone(it)
  k.node(`q.add('app', 'a', ${JSON.stringify(item('A part item.'))}); q.save('add')`)
  const out = inWorld(k, `
const { shipWorld } = await import('${SHIPWORLD}')
const part = w.partPath('A part item.')
writeFileSync(part, 'left by an earlier build\\n')
w.partPath('A part item.')
if (existsSync(part)) throw new Error('an old part file was kept')
writeFileSync(part, '**A part item.** *(S · bug)* New text of the item. Part 1 built 2026-10-26: the first half.\\n')
const error = shipWorld(f).queueDone('A part item.', 'abc1234def')
console.log(JSON.stringify([error, existsSync(part)]))`)
  assert.deepEqual(JSON.parse(out), ['', false])
  assert.match(k.read(k.tools, 'queue', 'items', 'a.md'), /Part 1 built/)
  assert.ok(!existsSync(join(k.tools, 'queue', 'done', 'app', 'a.json')))
})

test('the next item comes from the folder: workAt reads no WORK.md, whatever its commit holds', (it) => {
  const k = appClone(it)
  k.node(`q.add('app', 'only', ${JSON.stringify(item('Only one.'))}); q.save('add')`)
  writeFileSync(join(k.clone, 'WORK.md'), '# Work\n\n## In progress\n\nNext: Old line.\n\n## Queue (in order)\n\n1. **Stale.** *(S · bug)* Gone.\n')
  git(k.clone, 'add', '-A')
  git(k.clone, 'commit', '-q', '-m', 'a WORK.md with the old lists')
  const sha = git(k.clone, 'rev-parse', 'HEAD')
  const out = inWorld(k, `console.log(JSON.stringify(w.workAt('${sha}')))`)
  assert.deepEqual(JSON.parse(out), [{ title: 'Only one.', text: '**Only one.** *(S · bug)*\nWords of Only one..' }])
})

test('workAt leaves out an item whose need is not done, and lists it once the need is in done/', (it) => {
  const k = appClone(it)
  k.node(`q.add('app', 'later-one', ${JSON.stringify(item('Later one.', 'S', 'bug', 'Needs: item first-one done\n'))});
q.add('app', 'first-one', ${JSON.stringify(item('First one.', 'M', 'bug'))}); q.add('app', 'plain', ${JSON.stringify(item('Plain one.', 'M', 'bug'))}); q.save('add')`)
  git(k.clone, 'commit', '-q', '--allow-empty', '-m', 'a commit')
  const sha = git(k.clone, 'rev-parse', 'HEAD')
  const titles = () => JSON.parse(inWorld(k, `console.log(JSON.stringify(w.workAt('${sha}').map((q) => q.title)))`))
  assert.deepEqual(titles(), ['First one.', 'Plain one.'])
  assert.equal(k.run('queuedir', ['done', 'app', 'first-one', 'abc1234']).status, 0)
  assert.deepEqual(titles().sort(), ['Later one.', 'Plain one.'])
})

test('an item added to the Refactor lane is wanted by the groom like an app item (the groom looks at the Refactor lane too)', (it) => {
  const k = appClone(it)
  mkdirSync(join(k.tools, 'inbox', 'refactor'), { recursive: true })
  mkdirSync(join(k.tools, 'state'), { recursive: true })
  writeFileSync(join(k.tools, 'state', '.groom.lock'), String(process.pid))   // a live holder: the groom wants it, runs no session
  const out = inWorld(k, `
w.applyInbox()                                      // the first pass only sees what is there
writeFileSync('${join(k.tools, 'inbox', 'refactor', '01-new.item')}', ${JSON.stringify(item('A rust one.'))})
w.applyInbox()
await w.groom('Refactor', [])
console.log(JSON.stringify(f.s))`, { LANE: 'refactor' })
  assert.match(k.read(JSON.parse(out), '.groom-wanted'), /^Refactor\tA rust one\.$/m)
})
