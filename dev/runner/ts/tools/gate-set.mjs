// run-queue.sh gate-set <json>: state/gate.json (what the builds may use, the usage gate) written whole: its fields now,
// the JSON's fields over them (the board window's "Builds may use" picker gives {"mode": "auto"}). Written to a file
// beside it, then moved over, so the gate never reads half a file.
import { readFileSync, renameSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { MODES } from '../../../devboard/hooks/reader/gatemode.ts'
import { folders } from '../world.mjs'

export const USAGE = {
  args: '<json>',
  help: "the usage gate's file written whole: its fields now, the json's fields over them, e.g. '{\"mode\":\"auto\"}'.",
}

// The gate as the file holds it, {} when there is none yet or it is half-written
const now = (path) => {
  try {
    const gate = JSON.parse(readFileSync(path, 'utf8'))
    return gate && typeof gate === 'object' && !Array.isArray(gate) ? gate : {}
  } catch {
    return {}
  }
}

// Writes the gate; gives what it wrote
export function setGate(state, change) {
  if (!change || typeof change !== 'object' || Array.isArray(change)) throw new Error('usage: run-queue.sh gate-set <json object>')
  if ('mode' in change && !MODES.includes(change.mode)) throw new Error(`mode is one of ${MODES.join(', ')}`)
  const path = join(state, 'gate.json')
  const gate = { ...now(path), ...change }
  writeFileSync(path + '.tmp', JSON.stringify(gate))
  renameSync(path + '.tmp', path)
  return gate
}

export const main = (args) => {
  let change
  try {
    change = JSON.parse(args[0])
  } catch {
    throw new Error('usage: run-queue.sh gate-set <json object>')
  }
  setGate(folders().s, change)
}
