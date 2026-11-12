// What check.test.mjs needs of a made-up home: the tools folder, node's environment without git's own, and a file written
// or read. The runner's own homes went with node's runner code (board-window/tests/ has the Rust ones).
import { chmodSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { dirname } from 'node:path'
import { fileURLToPath } from 'node:url'

export const TOOLS = fileURLToPath(new URL('../../..', import.meta.url)).replace(/\/$/, '')   // dev/

// This node's environment for a test's commands, without git's own (GIT_DIR, GIT_INDEX_FILE: a check run from a git
// hook has them, and a temp repo's git would follow them)
export const cleanEnv = () => Object.fromEntries(Object.entries(process.env).filter(([k]) => !k.startsWith('GIT_')))

export function write(path, text, mode) {
  mkdirSync(dirname(path), { recursive: true })
  writeFileSync(path, text)
  if (mode) chmodSync(path, mode)
}

export const read = (path) => {                       // none: ''
  try {
    return readFileSync(path, 'utf8')
  } catch {
    return ''
  }
}
