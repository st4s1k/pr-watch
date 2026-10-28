// The board's Park and Unpark on a Bugs or Tests row (the queue folder of that lane): park finds the item in the lane's
// folder, unpark of a bugs item queues it in dev/queue/bugs/. Made-up clone, nothing real. Run:
//   node --test runner/ts/tests/parklane.test.mjs
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { existsSync, mkdirSync, readdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { test } from 'node:test'
import { fileURLToPath } from 'node:url'
import { clone } from './queueaddkit.mjs'
import { envOf, item, queueClone } from './queuekit.mjs'

const CLI = fileURLToPath(new URL('../cli.mjs', import.meta.url))
const WORLD = new URL('../shipworld.mjs', import.meta.url).href
const FOLDERS = new URL('../world.mjs', import.meta.url).href

// the ship world's queueParked for <title>, asked for <lane>'s folder: what it answers
const parkIn = (k, lane, title) => k.node(`import { folders } from '${FOLDERS}'
import { shipWorld } from '${WORLD}'
console.log(JSON.stringify(shipWorld(folders(), '', '${lane}').queueParked([${JSON.stringify(title)}], 'parked by you', '-')))`)

for (const lane of ['bugs', 'tests']) {
  test(`park on a ${lane} row parks the item in queue/${lane}/`, (it) => {
    const k = queueClone(it)
    k.run('queuedir', ['ensure'])
    k.node(`q.add('${lane}', 'one', ${JSON.stringify(item('One thing.'))}); q.save('added')`)
    assert.deepEqual(k.folder(lane), ['one.json'])
    assert.equal(JSON.parse(parkIn(k, lane, 'One thing.')).name, 'One thing.')
    assert.deepEqual(k.folder(lane), [])
    assert.deepEqual(k.folder(`parked/${lane}`), ['one.json'])
  })
}

test('unpark of a bugs item queues it in queue/bugs/, not the app lane', (it) => {
  const k = clone(it)
  mkdirSync(join(k.tools, 'queue', 'bugs'), { recursive: true })
  const file = join(k.tmp, 'parked.item')
  writeFileSync(file, item('A parked bug.', 'S', 'behaviour'))   // not a bug by its kind: only the lane puts it in Bugs
  const ran = spawnSync(process.execPath, ['--no-warnings', CLI, 'unpark', 'bugs', 'A parked bug.', file],
    { encoding: 'utf8', env: envOf(k.tools, { PR_WATCH_WORK: k.work }) })
  assert.equal(ran.status, 0, ran.stderr)
  assert.deepEqual(readdirSync(join(k.tools, 'queue', 'bugs')), ['a-parked-bug.json'])
  assert.equal(existsSync(join(k.tools, 'queue', 'app')), false)
})
