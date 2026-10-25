// The ShipDocsWorld of runner/ts/shipdocs.ts, read and written for real: the build folder's files, what the build adds
// (builddiff.mjs, git in that folder), its side-by-side pictures' words (pictures/realwords.ts by the Swift tools) and
// the build's own writing-std check (its Python, the skill's: /usr/bin/python3, in the caller's folder)
import { spawnSync } from 'node:child_process'
import { constants } from 'node:os'
import { closeSync, openSync, readFileSync, readSync, statSync, writeFileSync } from 'node:fs'
import { join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { pairs as neutralPairs } from '../../pictures/neutral.mjs'
import { check } from '../../pictures/realwords.ts'
import { run as swift } from '../../pictures/swifttool.mjs'
import { added, changed } from './builddiff.mjs'
import { isLook } from './lookcheck.ts'
import { find as findInQueue } from './queuedir.mjs'

const TOOLS = fileURLToPath(new URL('../..', import.meta.url)).replace(/\/$/, '')   // the tools root: <clone>/dev
const PNG = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a])

const isFile = (path) => {
  try {
    return statSync(path).isFile()
  } catch {
    return false
  }
}

const isPng = (path) => {
  let fd
  try {
    fd = openSync(path, 'r')
    const head = Buffer.alloc(8)
    return readSync(fd, head, 0, 8, 0) === 8 && head.equals(PNG)
  } catch {                                          // deleted by the build
    return false
  } finally {
    if (fd !== undefined) closeSync(fd)
  }
}

export function shipDocsWorld(wt) {
  let pairs = null                                   // the real words, read once, only when there is a picture to read
  return {
    tools: TOOLS,
    folder: resolve(wt),
    read: (path) => readFileSync(path, 'utf8'),
    isFile,
    write: (path, text) => writeFileSync(path, text),
    added: (paths) => added(wt, ...paths),
    pictures: () => [...changed(wt)].filter((name) => isLook(name) && isPng(join(wt, name))).sort((a, b) => Number(a > b) - Number(a < b)),
    shows: (name) => check(swift, join(wt, name), pairs ??= neutralPairs()),
    inQueue: (title) => ['app', 'bugs', 'tests'].some((l) => Boolean(findInQueue(l, title))),
    writing: (path, section) => {
      const ran = spawnSync('/usr/bin/python3', [path, section], { encoding: 'utf8' })
      const status = ran.status ?? (ran.signal ? -constants.signals[ran.signal] : 1)
      return { status, out: ran.stdout ?? '', err: ran.stderr ?? (ran.error ? String(ran.error) : '') }
    },
  }
}
