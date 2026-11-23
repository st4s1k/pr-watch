// tools/compare.mjs: the reader outside the mod, on a real story, with real git, gh and Jira; and beside an old reader
// (read.py, before 0.20.0) with every difference between their answers, which is how the TypeScript reader was proven.
//   node tools/compare.mjs <repo folder> [KEY] [--jira]                        the reader's answer, as JSON
//   node tools/compare.mjs <repo folder> [KEY] [--jira] --against <read.py>    every difference from an old read.py
//     an old read.py: git show 4dd3041:ticketboard/read.py > /tmp/read.py
import { execFile } from 'node:child_process'
import { mkdir, readdir, readFile, rename, stat, writeFile } from 'node:fs/promises'
import { dirname, join } from 'node:path'
import { build, jiraOnly } from '../hooks/reader/build.ts'
import { makeFacts } from '../hooks/reader/real.ts'

// The reader's Io from Node, as tests/engine.ts makes it from the fixture
export const io = {
  run: (argv, cwd, timeoutMs = 30000) => new Promise((resolve, reject) => {
    execFile(argv[0], argv.slice(1), { cwd, timeout: timeoutMs, maxBuffer: 64 * 1024 * 1024 }, (err, stdout, stderr) => {
      if (err && typeof err.code !== 'number') return reject(err)
      resolve({ code: err ? err.code : 0, stdout, stderr })
    })
  }),
  read: (p) => readFile(p, 'utf8').catch(() => null),
  write: async (p, text) => {
    await mkdir(dirname(p), { recursive: true })
    await writeFile(p + '.tmp', text)
    await rename(p + '.tmp', p)
  },
  list: (d) => readdir(d, { withFileTypes: true }).then((es) => es.map((e) => ({ name: e.name, dir: e.isDirectory() })), () => null),
  stat: (p) => stat(p).then((s) => ({ mtimeMs: s.mtimeMs, dir: s.isDirectory() }), () => null),
  fetch: async (url, headers) => {
    const r = await fetch(url, { headers })
    return { status: r.status, text: await r.text() }
  },
  vars: async () => ({ HOME: process.env.HOME || '', TMPDIR: process.env.TMPDIR || '', JIRA_CREDENTIALS: process.env.JIRA_CREDENTIALS || '',
    CLAUDE_CONFIG_DIR: process.env.CLAUDE_CONFIG_DIR || '' }),
  now: async () => Date.now(),
}

const [cwd, key = ''] = process.argv.slice(2).filter((a, i, all) => !a.startsWith('--') && all[i - 1] !== '--against')
const facts = makeFacts(io)
// The tickets folder as the program reads it (crates/ticketboard/src/config.rs): `tickets_dir` of
// ~/.config/ticketboard/config.json, a leading `~/` below the home folder; a missing or broken file or key: ~/tickets
const home = process.env.HOME
let dir = ''
try {
  const said = JSON.parse((await io.read(join(home, '.config/ticketboard/config.json'))) || '{}')
  if (typeof said?.tickets_dir === 'string') dir = said.tickets_dir
} catch { /* a broken file: the default */ }
const tickets = !dir ? join(home, 'tickets') : dir.startsWith('~/') ? join(home, dir.slice(2)) : dir
const now = new Date().toTimeString().slice(0, 5)
const jira = process.argv.includes('--jira')
const mine = JSON.parse(JSON.stringify(jira ? await jiraOnly(facts, cwd, key, tickets, {})
  : await build(facts, { cwd, key, tickets, state: '', jiraSeen: null, now })))
const against = process.argv.includes('--against') ? process.argv[process.argv.indexOf('--against') + 1] : ''
if (!against) {
  console.log(JSON.stringify(mine, null, 1))
  process.exit(0)
}
const theirs = JSON.parse((await io.run(['python3', against, jira ? '--jira' : '--json', '--cwd', cwd, '--state-dir', '', '--now', now,
  ...(jira ? ['--jira-seen', '{}'] : []), ...(key ? ['--key', key] : [])], cwd, 300000)).stdout)
// what moves between two reads made seconds apart: how long a session has been busy or idle
for (const b of [mine, theirs]) for (const s of b.sessions || []) delete s.for_s
const diffs = []
const walk = (a, b, path) => {
  if (JSON.stringify(a) === JSON.stringify(b)) return
  if (a && b && typeof a === 'object' && typeof b === 'object' && Array.isArray(a) === Array.isArray(b)) {
    for (const k of new Set([...Object.keys(a), ...Object.keys(b)])) walk(a[k], b[k], path + (Array.isArray(a) ? `[${k}]` : '.' + k))
    return
  }
  diffs.push(path + '\n    ts: ' + JSON.stringify(a)?.slice(0, 200) + '\n    py: ' + JSON.stringify(b)?.slice(0, 200))
}
walk(mine, theirs, '')
console.log((mine.story?.key || mine.story || mine.why) + (jira ? ' Jira' : '') + ': ' + (diffs.length ? diffs.length + ' differences\n  ' + diffs.join('\n  ') : 'the same'))
