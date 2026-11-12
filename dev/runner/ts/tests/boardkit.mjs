// The Rust program the runner's tests run (prw-dev), built once for a test file. Never the live state/.
import { spawnSync } from 'node:child_process'
import { homedir } from 'node:os'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'

const CRATE = fileURLToPath(new URL('../../../board-window', import.meta.url))

let built = null
// Builds the release program (a no-op when it is up to date), once for the test file; its path
export function program() {
  if (built) return built
  const cargo = join(process.env.HOME || homedir(), '.cargo', 'bin', 'cargo')
  const ran = spawnSync(cargo, ['build', '--release', '--quiet', '--manifest-path', join(CRATE, 'Cargo.toml')], { encoding: 'utf8' })
  if (ran.status !== 0) throw new Error(`cargo build --release: ${ran.stderr}`)
  return (built = join(CRATE, 'target', 'release', 'prw-dev'))
}
