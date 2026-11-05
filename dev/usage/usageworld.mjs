// What the tools' node side still reads of usage's world (the rest is Rust's: board-window/src/cmds/usage/): Anthropic's live
// numbers with Claude Code's own login (macOS keychain, entry "Claude Code-credentials"; limit-alert.mjs), and the logs under
// a folder (buildcost.mjs). The address is the one Claude Code itself uses, not a published API: it may change with a Claude
// Code update.
import { spawnSync } from 'node:child_process'
import { opendirSync, statSync } from 'node:fs'
import { join } from 'node:path'

const ADDRESS = 'https://api.anthropic.com/api/oauth/usage'

// Anthropic's usage numbers as it gives them ({five_hour: {utilization, resets_at}, seven_day: {...}, ...}), with the
// token from the keychain; null with no login. Throws when the keychain or the address does not answer
export async function fetchRaw() {
  const ran = spawnSync('/usr/bin/security', ['find-generic-password', '-s', 'Claude Code-credentials', '-w'], { encoding: 'utf8', timeout: 10000 })
  if (ran.error) throw ran.error
  const raw = (ran.stdout ?? '').trim()
  const token = raw.startsWith('{') ? (JSON.parse(raw).claudeAiOauth || {}).accessToken : raw
  if (!token) return null
  const res = await fetch(ADDRESS, { headers: { Authorization: `Bearer ${token}`, 'anthropic-beta': 'oauth-2025-04-20',
    'Content-Type': 'application/json' }, signal: AbortSignal.timeout(15000) })
  if (!res.ok) throw new Error(`HTTP Error ${res.status}`)
  return await res.json()
}

// A folder's names in the order the folder gives them (Python's os.scandir: not sorted); with `dirs`, its folders only
// (a link to one too); none when it cannot be read
function scandir(dir, dirs) {
  const names = []
  let d
  try {
    d = opendirSync(dir)
  } catch {
    return names
  }
  try {
    for (let e = d.readSync(); e; e = d.readSync()) {
      try {
        if (!dirs || e.isDirectory() || (e.isSymbolicLink() && statSync(join(dir, e.name)).isDirectory())) names.push(e.name)
      } catch {}
    }
  } catch {
  } finally {
    d.closeSync()
  }
  return names
}

// The folders under `dir`, at any depth, none hidden, each before what is in it: glob's ** (its paths from `dir`)
function* folders(dir) {
  for (const name of scandir(dir, true)) {
    if (name.startsWith('.')) continue
    yield name
    for (const sub of folders(join(dir, name))) yield name + '/' + sub
  }
}

// glob(<dir>/**/*.jsonl): every log in `dir` and under it, none hidden
export function logsUnder(dir) {
  const found = []
  for (const rel of ['', ...folders(dir)]) {
    const at = rel ? dir + '/' + rel : dir
    for (const name of scandir(at, false)) if (!name.startsWith('.') && name.endsWith('.jsonl')) found.push(at + '/' + name)
  }
  return found
}
