// The board's Park on a Bugs or Tests row (the queue folder of that lane): park finds the item in the lane's folder.
// (Unpark is Rust's now: board-window/tests/queueadd.rs.) Made-up clone, nothing real. Run:
//   node --test runner/ts/tests/parklane.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { item, queueClone } from './queuekit.mjs'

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
