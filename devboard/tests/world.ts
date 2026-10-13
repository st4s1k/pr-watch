// A made-up world for the reader's tests (reader*.test.ts): files by path, what each command prints, the time. The
// reader reads it through the same Io the board makes from `$`; nothing real is read or run.
import type { Io } from '../hooks/reader/io.ts'

export const HOME = '/Users/dev'
export const WS = HOME + '/code'                     // the clone's parent
export const REPO = WS + '/pr-watch'                 // the clone
export const WORK = WS + '/pr-watch-work'            // its work folders: dev, bugs, test ...
export const TOOLS = REPO + '/dev'
export const STATE = TOOLS + '/state'

export type World = {
  files?: Record<string, string>                     // path: text
  mtimes?: Record<string, number>                    // path: ms, else the world's now
  runs?: (argv: string[]) => string | undefined      // what a command prints ("" when not given)
  env?: Record<string, string>
  now?: Date
  tooBig?: string[]                                  // files there, past what one read takes (read gives null)
}

export type Fake = Io & { files: Record<string, string>; ran: string[][]; written: string[]; seen: string[] }   // seen: paths read

export function fakeIo(w: World = {}): Fake {
  const files: Record<string, string> = { ...(w.files || {}) }
  const now = w.now || new Date(2026, 9, 7, 12, 0)
  const ran: string[][] = []
  const written: string[] = []
  const seen: string[] = []
  const big = (path: string) => (w.tooBig || []).includes(path)
  const under = (dir: string) => Object.keys(files).filter((p) => p.startsWith(dir.replace(/\/$/, '') + '/'))
  return {
    home: HOME,
    tools: TOOLS,
    now,
    files,
    ran,
    written,
    seen,
    read: async (path) => {
      seen.push(path)
      return big(path) ? null : files[path] ?? null
    },
    write: async (path, text) => {
      files[path] = text
      written.push(path)
    },
    list: async (path) => {
      const names = new Map<string, 'file' | 'dir'>()
      for (const p of under(path)) {
        const rest = p.slice(path.replace(/\/$/, '').length + 1)
        names.set(rest.split('/')[0]!, rest.includes('/') ? 'dir' : 'file')
      }
      return [...names].map(([name, kind]) => ({ name, kind, size: files[path + '/' + name]?.length ?? 0, mtimeMs: w.mtimes?.[path + '/' + name] ?? now.getTime() }))
    },
    stat: async (path) => {
      if (path in files) return { kind: 'file', size: new TextEncoder().encode(files[path]!).length, mtimeMs: w.mtimes?.[path] ?? now.getTime() }
      return under(path).length ? { kind: 'dir', size: 0, mtimeMs: 0 } : null
    },
    real: async (path) => path,
    run: async (argv) => {
      ran.push(argv)
      if (argv[0] === '/bin/mv' && argv[2]! in files) {                   // mv -f <temp> <file>: the file written whole
        files[argv[3]!] = files[argv[2]!]!
        delete files[argv[2]!]
      }
      return { code: 0, out: w.runs?.(argv) ?? '', cut: false }
    },
    env: async (name) => w.env?.[name] ?? '',
  }
}

// A queue.log line at <hm> on the world's day: "2026-10-07 HH:MM <text>"
export const at = (hm: string, text: string, day = '2026-10-07') => day + ' ' + hm + ' ' + text

// What find and tail print over a session's logs in <files>: a transcript by its name (find -maxdepth), the logs under a
// folder (find <folder>), a file from its Nth byte (tail -c +N; ASCII here: a byte is a character); undefined for others
export const logRuns = (files: Record<string, string>) => (argv: string[]) => {
  if (argv[0] === '/usr/bin/find' && argv.includes('-maxdepth')) return Object.keys(files).find((p) => p.endsWith('/' + argv.at(-1)))
  if (argv[0] === '/usr/bin/find') return Object.keys(files).filter((p) => p.startsWith(argv[1]! + '/') && p.endsWith('.jsonl')).join('\n')
  if (argv[0] === '/usr/bin/tail') return files[argv[3]!]?.slice(Number(argv[2]!.slice(1)) - 1)
  return undefined
}
