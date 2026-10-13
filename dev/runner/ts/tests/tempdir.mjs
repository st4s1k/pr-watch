// A temp folder of a test's own, deleted when the test ends, also when it fails (devboard/check.sh fails on one
// left behind)
import { mkdtempSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'

export function tempDir(it, name) {   // <it>: the test (node:test's context)
  const dir = mkdtempSync(join(tmpdir(), `${name}.`))
  it.after(() => rmSync(dir, { recursive: true, force: true }))
  return dir
}
