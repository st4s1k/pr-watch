// /progress outside the board: the same read (hooks/reader/), by node, for what is no Claude Code session (the
// progress skill through run-queue.sh progress, a check by hand):
//   node progress.mjs [--since ISO|--all] [--peek] [--json] [--kept] [--suite TAG] [--tests-job PATH] [--log PATH] [--gate PATH]
// Prints /progress's lines, or with --json what the board window draws (the read with sessions.cleanup, the sessions
// Clean up ends; the window makes the chart's numbers itself), or with --suite TAG the tests job's log of that release as JSON.
// --kept (the window's read): no git fetch and no usage call, it takes the usage lines the window keeps. Remembers the time of this look in
// state/.progress-seen; --peek leaves it as it was. --tests-job, --log and --gate read other files.
import { spawnSync } from 'node:child_process'
import { mkdirSync, readdirSync, readFileSync, realpathSync, statSync, writeFileSync } from 'node:fs'
import { homedir } from 'node:os'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { cleanable } from './hooks/cleanup.ts'
import { memo } from './hooks/reader/io.ts'
import { read } from './hooks/reader/progress.ts'
import { suiteLog } from './hooks/reader/suitelog.ts'
import { text } from './hooks/reader/words.ts'

const args = process.argv.slice(2)
const arg = (name) => (args.includes(name) ? args[args.indexOf(name) + 1] : undefined)
const FLAGS = ['--peek', '--json', '--kept', '--all']
const VALUED = ['--since', '--suite', '--tests-job', '--log', '--gate']
const unknown = args.filter((a, i) => a.startsWith('-') ? !FLAGS.includes(a) && !VALUED.includes(a) : !VALUED.includes(args[i - 1]))
if (unknown.length) {                                // --help, a typo: say how, read nothing
  console.error('usage: node progress.mjs [--since ISO|--all] [--peek] [--json] [--kept] [--suite TAG] [--tests-job PATH] [--log PATH] [--gate PATH]')
  process.exit(2)
}
const tools = dirname(dirname(fileURLToPath(import.meta.url)))
const kind = (s) => (s.isFile() ? 'file' : s.isDirectory() ? 'dir' : 'other')
const stat = (path) => {
  try {
    const s = statSync(path)
    return { kind: kind(s), size: s.size, mtimeMs: s.mtimeMs }
  } catch {
    return null
  }
}

const io = memo({
  home: process.env.HOME || homedir(),
  tools,
  work: process.env.PR_WATCH_WORK || '',       // the work folders' place, when not beside the clone
  now: new Date(),
  read: async (path) => {
    try {
      return readFileSync(path, 'utf8')
    } catch {
      return null
    }
  },
  write: async (path, body) => {
    mkdirSync(dirname(path), { recursive: true })
    writeFileSync(path, body)
  },
  list: async (path) => {
    try {
      return readdirSync(path).map((name) => ({ name, ...(stat(join(path, name)) || { kind: 'other', size: 0, mtimeMs: 0 }) }))
    } catch {
      return []
    }
  },
  stat: async (path) => stat(path),
  real: async (path) => {
    try {
      return realpathSync(path)
    } catch {
      return path
    }
  },
  run: async (argv, timeoutMs = 30000) => {
    const r = spawnSync(argv[0], argv.slice(1), { cwd: tools, timeout: timeoutMs, encoding: 'utf8', maxBuffer: 256 * 1024 * 1024 })
    return { code: r.status ?? 1, out: r.stdout || '', cut: false }
  },
  env: async (name) => process.env[name] || '',
})

if (arg('--suite')) {                                // the tests job's log of one release, for the window's Log
  console.log(JSON.stringify(await suiteLog(io, arg('--suite'))))
  process.exit(0)
}
const given = { log: arg('--log'), testsJob: arg('--tests-job'), gate: arg('--gate') }
const { data, from } = await read(io, { json: args.includes('--json'), series: args.includes('--json'), peek: args.includes('--peek'), kept: args.includes('--kept'), since: arg('--since'),
  all: args.includes('--all'), given })
if (args.includes('--json')) {
  if (data.sessions) data.sessions.cleanup = cleanable(data.sessions)
}
console.log(args.includes('--json') ? JSON.stringify(data) : text(data, from).join('\n'))
