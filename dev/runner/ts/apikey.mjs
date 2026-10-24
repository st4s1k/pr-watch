// The API credit switch (the maintainer, 2026-10-21: "yes, do it now"): while state/api-key.on exists, a runner's Claude
// session gets ANTHROPIC_API_KEY from the macOS keychain (item pr-watch-api-key) and runs on the Console credit, not on
// the subscription. No file: nothing changes. A keychain read that fails or comes back empty: the session starts on the
// subscription and one line says so. The key is never logged, never written. Only dev/ sessions: never the app's own.
import { spawnSync } from 'node:child_process'
import { existsSync, rmSync } from 'node:fs'
import { join } from 'node:path'
import { markUsedUp } from './apicredit.mjs'

const fromKeychain = () => {
  const ran = spawnSync('security', ['find-generic-password', '-s', 'pr-watch-api-key', '-a', process.env.USER ?? '', '-w'],
    { encoding: 'utf8' })
  return ran.status === 0 ? (ran.stdout ?? '').trim() : ''
}

// <env> for a session of the runner whose state folder is <stateDir>, and what to say about it: { env, line }
// ('' for no line). <read>: the keychain read, a test's own.
export function withApiKey(env, stateDir, read = fromKeychain) {
  if (!existsSync(join(stateDir, 'api-key.on'))) return { env, line: '' }
  let key = ''
  try { key = read() } catch { key = '' }
  if (!key) return { env, line: 'api key on, but the keychain gave none: session starts on the subscription' }
  return { env: { ...env, ANTHROPIC_API_KEY: key }, line: 'session on the API credit' }
}

// The API credit ran out: takes the flag off, so the next session runs on the subscription. True for the one that took
// it off (it says so), false when it was off already (another runner did).
export function creditUsedUp(stateDir) {
  const flag = join(stateDir, 'api-key.on')
  if (!existsSync(flag)) return false
  rmSync(flag, { force: true })
  markUsedUp(stateDir)                               // the board's line says when
  return true
}
