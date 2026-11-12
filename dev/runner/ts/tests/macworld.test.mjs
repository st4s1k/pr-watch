// The ticket sessions' wait for the Mac in the real world (runner/ts/macworld.mjs) on a temp folder: a made-up
// prw (a list, usage text, nothing there). The run a wait stops is Rust's (board-window/tests/testsjobreal.rs). Never the app.
// Run by node's own test runner:
//   node --no-warnings --test runner/ts/tests/macworld.test.mjs
import assert from 'node:assert/strict'
import { chmodSync, mkdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { test } from 'node:test'
import { macWaits } from '../macworld.mjs'
import { WAITS } from './mackit.mjs'
import { tempDir } from './tempdir.mjs'

const script = (path, body) => {
  mkdirSync(join(path, '..'), { recursive: true })
  writeFileSync(path, `#!/bin/bash\n${body}\n`)
  chmodSync(path, 0o755)
}

test('the prw word: a list, an empty list; each failure has its reason', (it) => {
  const dir = tempDir(it, 'macworld')
  script(join(dir, 'list'), `echo '${JSON.stringify({ version: 1, waits: [WAITS] })}'`)
  script(join(dir, 'empty'), 'echo \'{"version":1,"waits":[]}\'')
  script(join(dir, 'usage'), 'echo "usage: prw <command>"')
  script(join(dir, 'fails'), 'echo "bad word" >&2; exit 2')
  script(join(dir, 'newer'), 'echo \'{"version":2,"waits":[]}\'')
  assert.deepEqual(macWaits(join(dir, 'list')), [WAITS])
  assert.deepEqual(macWaits(join(dir, 'empty')), [])
  assert.deepEqual(macWaits(join(dir, 'usage')), { failed: 'prw mac-waits --json printed no JSON' })
  assert.deepEqual(macWaits(join(dir, 'fails')), { failed: 'prw mac-waits --json failed (exit 2): bad word' })
  assert.deepEqual(macWaits(join(dir, 'newer')), { failed: 'prw mac-waits --json is version 2, the dev tools read 1' })
  assert.deepEqual(macWaits(join(dir, 'missing')), { failed: 'prw is not found' })
})
