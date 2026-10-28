// usage.ts's world, read and written for real: Claude Code's session logs (~/.claude/projects, walked in the order
// Python's glob gave them, so the sums add up in the same order), usage's own files beside this one (usage-*.json), the
// gate's in state/, the runners' answer files in sessions/, and the live numbers from Anthropic with Claude Code's own
// login (macOS keychain, entry "Claude Code-credentials"). The address is the one Claude Code itself uses, not a
// published API: it may change with a Claude Code update. A test gives its own folders, clock and numbers.
import { spawnSync } from 'node:child_process'
import { existsSync, lstatSync, mkdirSync, opendirSync, readdirSync, readFileSync, renameSync, rmSync, statSync, writeFileSync } from 'node:fs'
import { basename, dirname, join } from 'node:path'
import { fromTimestamp } from './py.ts'

const ADDRESS = 'https://api.anthropic.com/api/oauth/usage'

// Anthropic's usage numbers as it gives them ({five_hour: {utilization, resets_at}, seven_day: {...}, ...}), with the
// token from the keychain; null with no login. Throws when the keychain or the address does not answer
export async function fetchRaw() {
  const ran = spawnSync('security', ['find-generic-password', '-s', 'Claude Code-credentials', '-w'], { encoding: 'utf8', timeout: 10000 })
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

// os.stat's st_mtime, a float of seconds as Python makes it from the seconds and nanoseconds
function mtimeOf(stat) {
  return Number(stat.mtimeNs / 1000000000n) + Number(stat.mtimeNs % 1000000000n) * 1e-9
}

// The leftovers of earlier writes to <path> that died, <path>.<pid>.tmp over an hour old (a younger one may be under way)
function dropOldTmp(path) {
  const [dir, mine] = [dirname(path), basename(path) + '.']
  for (const name of readdirSync(dir)) {
    if (!name.startsWith(mine) || !name.endsWith('.tmp')) continue
    try {
      if (Date.now() - statSync(join(dir, name)).mtimeMs > 3_600_000) rmSync(join(dir, name), { force: true })
    } catch { /* gone meanwhile */ }
  }
}

// The world of usage.ts for the tools root `tools` (usage/, state/, sessions/) and the home `home`
export function usageWorld({ tools, home = process.env.HOME ?? '', now = () => Date.now() * 1000, fetchUsage = fetchRaw,
  out = (line) => process.stdout.write(line + '\n'), err = (text) => process.stderr.write(text) }) {
  const [usage, state] = [join(tools, 'usage'), join(tools, 'state')]
  const root = join(home, '.claude', 'projects')
  return {
    root,
    home,
    files: { cache: join(usage, 'usage-cache.json'), calibration: join(usage, 'usage-calibration.json'),
      live: join(usage, 'usage-live.json'), anchor: join(usage, 'usage-anchor.json'), workday: join(usage, 'usage-workday.json'),
      refill: join(state, 'usage-refill.json'), gate: join(state, 'gate.json'), held: join(state, 'gate-held.json'),
      pieces: join(state, 'gate-pieces.json'), override: join(state, 'gate-override'), sessions: join(tools, 'sessions') },
    now,
    read: (path) => {
      try {
        return readFileSync(path, 'utf8')
      } catch {
        return null
      }
    },
    log: (path) => readFileSync(path, 'utf8'),
    write: (path, text) => writeFileSync(path, text),
    replace: (path, text) => {                      // its own tmp: the gate and the board's run may write at once
      mkdirSync(dirname(path), { recursive: true })
      dropOldTmp(path)
      const tmp = `${path}.${process.pid}.tmp`
      writeFileSync(tmp, text)
      renameSync(tmp, path)
    },
    remove: (path) => rmSync(path, { force: true }),
    exists: (path) => existsSync(path),
    logs: () => logsUnder(root).map((path) => {
      const stat = statSync(path, { bigint: true })
      const mtime = mtimeOf(stat)
      return { path, size: Number(stat.size), mtime, mtimeUs: fromTimestamp(mtime) }
    }),
    sessionLogs: (sid) => {
      const projects = scandir(root, true).filter((p) => !p.startsWith('.'))
      const mains = projects.map((p) => `${root}/${p}/${sid}.jsonl`).filter((p) => {
        try {
          return !!lstatSync(p)
        } catch {
          return false
        }
      })
      return [...mains, ...projects.flatMap((p) => (existsSync(`${root}/${p}/${sid}`) ? logsUnder(`${root}/${p}/${sid}`) : []))]
    },
    answers: (folder) => {
      let names
      try {
        names = readdirSync(folder)
      } catch {
        return null
      }
      return names.map((name) => ({ name, text: () => {
        try {
          return readFileSync(join(folder, name), 'utf8')
        } catch {
          return null
        }
      } }))
    },
    fetch: fetchUsage,
    out,
    err,
  }
}
