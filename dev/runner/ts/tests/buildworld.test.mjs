// The build loop's real world (runner/ts/buildworld.mjs) on a made-up clone in folder mode: the item being shipped is
// hidden from the next pick by the title the loop gave to ship, not by the build's commit subject (a session shortens
// the title: 30 of 30 recent commits); a pass applies the inbox into the lane's folder. Run by node's own test runner:
//   node --test runner/ts/tests/buildworld.test.mjs
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { mkdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { test } from 'node:test'
import { envOf, git, item, queueClone } from './queuekit.mjs'

const BUILDWORLD = new URL('../buildworld.mjs', import.meta.url).href
const WORLD = new URL('../world.mjs', import.meta.url).href

// A fake cli.mjs for the ship: it answers "shipped" at once
const SHIP_CLI = "import { writeFileSync } from 'node:fs'\nwriteFileSync(process.argv[4], 'shipped\\n')\n"

// <code> run with w (the build world of the clone's app lane, its ship a fake) and f (its folders); what it printed
function inWorld(k, code) {
  const cli = k.write('ship-cli.mjs', SHIP_CLI)
  const ran = spawnSync(process.execPath, ['--no-warnings', '--input-type=module', '-e', `
import { buildWorld } from '${BUILDWORLD}'
import { folders } from '${WORLD}'
const f = folders()
const w = buildWorld(f, { node: process.execPath, cli: '${cli}', again: 0 })
${code}`], { encoding: 'utf8', env: envOf(k.tools) })
  if (ran.status) throw new Error(ran.stderr)
  return ran.stdout.trim().split('\n').at(-1)
}

function appClone(it) {
  const k = queueClone(it)
  k.run('queuedir', ['ensure'])
  writeFileSync(join(k.tools, 'queue', 'migrated-app.txt'), 'x\n')
  return k
}

test('the item being shipped is hidden from the next pick though its commit subject is a shortened title', (it) => {
  const k = appClone(it)
  const long = 'The title column (32 px), not 14 px.'
  k.node(`q.add('app', 'long', ${JSON.stringify(item(long, 'S', 'bug'))}); q.add('app', 'other', ${JSON.stringify(item('Other one.'))}); q.save('add')`)
  git(k.clone, 'commit', '-q', '--allow-empty', '-m', 'The title column')
  const sha = git(k.clone, 'rev-parse', 'HEAD')
  const out = inWorld(k, `
const pick = () => w.workAt('${sha}').split('\\n').filter((l) => /^\\d+\\. /.test(l)).map((l) => l.replace(/^\\d+\\. \\*\\*|\\*\\*.*$/g, ''))
const before = pick()
const shipping = w.ship('${sha}', ${JSON.stringify(long)})
const during = pick()
await shipping
console.log(JSON.stringify([before, during]))`)
  const [before, during] = JSON.parse(out)
  assert.equal(before.length, 2)
  assert.deepEqual(during, ['Other one.'])
})

test("a pass in folder mode applies the lane's inbox: a hand-dropped item comes in, a remove file takes an item out", (it) => {
  const k = appClone(it)
  k.node(`q.add('app', 'old-one', ${JSON.stringify(item('Old one.'))}); q.save('add')`)
  mkdirSync(join(k.tools, 'inbox'), { recursive: true })
  writeFileSync(join(k.tools, 'inbox', '01-new.item'), item('A new one.'))
  writeFileSync(join(k.tools, 'inbox', 'remove-old.txt'), 'Old one\n')
  inWorld(k, 'console.log(JSON.stringify(w.applyInbox()))')
  assert.deepEqual(k.folder('app'), ['a-new-one.item'])
})
