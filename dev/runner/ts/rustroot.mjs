// Where a folder's Rust workspace is: the folder itself when its Cargo.toml has `[workspace]` (the usual layout), else rust/.
import { existsSync, readFileSync } from 'node:fs'
import { join } from 'node:path'

export function rustRoot(folder) {
  const toml = join(folder, 'Cargo.toml')
  if (existsSync(toml) && /^\[workspace\]/m.test(readFileSync(toml, 'utf8'))) return folder
  return join(folder, 'rust')
}
