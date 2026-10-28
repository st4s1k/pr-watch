// The login wait's world (runner/ts/login.ts), read and run for real: state/login-failed, the clock and the probe, one
// `claude -p "Say ok"` on the cheapest model (haiku, low effort, no tools). Its folders: world.mjs's folders().
import { spawnSync } from 'node:child_process'
import { rmSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { hm } from '../../devboard/hooks/reader/clock.ts'
import { loginEnd } from './session.ts'
import { bin, readText, sayer } from './world.mjs'

const PROBE_LIMIT = 90                              // seconds the probe may take

export function loginWorld(f) {
  const file = join(f.s, 'login-failed')
  return {
    read: () => readText(file),
    write: (text) => writeFileSync(file, text),
    clear: () => rmSync(file, { force: true }),
    seconds: () => Math.floor(Date.now() / 1000),
    clock: () => hm(new Date()),
    probe: () => {
      const ran = spawnSync(bin('claude'), ['-p', 'Say ok', '--model', 'haiku', '--effort', 'low', '--tools', ''],
        { encoding: 'utf8', timeout: PROBE_LIMIT * 1000, stdio: ['ignore', 'pipe', 'pipe'] })
      const [out, err] = [ran.stdout ?? '', ran.stderr ?? '']
      return ran.status === 0 && !!out.trim() && !loginEnd(out, err)
    },
    say: sayer(f),
  }
}
