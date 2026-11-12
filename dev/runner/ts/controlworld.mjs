// The holds' world (runner/ts/control.ts's setWait), read and written for real: the files in state/, holds.json changed
// under its lock.
import { existsSync, rmSync } from 'node:fs'
import { join } from 'node:path'
import { update } from './records.mjs'
import { readText } from './world.mjs'

export function controlWorld(f) {
  const at = (name) => join(f.s, name)
  return {
    there: (name) => existsSync(at(name)),
    remove: (name) => rmSync(at(name), { force: true }),
    read: (name) => readText(at(name)),
    update: (name, change) => update(at(name), {}, change),   // under a lock: two writers at once keep both
  }
}
