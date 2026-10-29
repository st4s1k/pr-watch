// run-queue.sh tools-flight <stage> [--item TITLE] [--note WORDS] [--link URL] [--branch NAME] [--by hand|runner]
// [--if STAGE] [--failed WHAT] [--to FILE]: the tools item in flight, for the dev board (runner/ts/toolsflight.ts says
// each stage). Writes state/tools-flight.json (--to another file) whole: a temp file beside it, then a rename
import { mkdirSync, readFileSync, renameSync, rmSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { arg, findItem, flightLine, moved, STAGES, USAGE as SAYS } from '../toolsflight.ts'
import { items } from '../queuedir.mjs'
import { folders } from '../world.mjs'

export const USAGE = {
  args: '<stage> [--item TITLE] [--note WORDS] [--link URL] [--branch NAME] [--by hand|runner] [--if STAGE] [--failed WHAT] [--to FILE]',
  help: 'the tools item in flight, for the board: state/tools-flight.json written whole (a temp file, then a rename). Stage: build, check, merge,\n' +
    'live, done or clear.',
}

function readOld(path) {
  try {
    const got = JSON.parse(readFileSync(path, 'utf8'))
    return got && typeof got === 'object' && !Array.isArray(got) ? got : {}
  } catch {
    return {}
  }
}

function write(path, record) {
  const folder = dirname(path)
  mkdirSync(folder, { recursive: true })
  const temp = join(folder, `.tools-flight.${process.pid}.${Date.now()}.tmp`)
  writeFileSync(temp, JSON.stringify(record, null, 1) + '\n')
  renameSync(temp, path)
}

export function main(args) {
  const stage = args[0] ?? ''
  if (![...STAGES, 'clear'].includes(stage)) {
    console.error(SAYS)
    return 1
  }
  const f = folders()
  const path = arg(args, '--to', join(f.s, 'tools-flight.json'))
  if (stage === 'clear') {
    rmSync(path, { force: true })
    return 0
  }
  const record = moved(readOld(path), args, (start) => findItem(start, items('tools').map((i) => i.text)), new Date())
  if (record === 'skip') return 0
  if (record instanceof Error) {
    console.error(record.message)
    return 1
  }
  write(path, record)
  console.log(flightLine(record))
  return 0
}
