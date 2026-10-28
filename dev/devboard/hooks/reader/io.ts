// What the reader reads with: the files, the folders, the processes and the time. The board makes one from `$`
// (register.tsx ioOf), /progress's node entry from node itself (devboard/progress.mjs), the tests a fake. A read asks each
// command once: the same command a second time in one read gets the first answer (memo).

export type Ran = { code: number; out: string; cut: boolean }        // out: stdout as written; cut: past its first 4 MiB
export type Entry = { name: string; kind: 'file' | 'dir' | 'other'; size: number; mtimeMs: number }
export type Stat = { kind: 'file' | 'dir' | 'other'; size: number; mtimeMs: number }

export interface Io {
  home: string                                    // HOME
  tools: string                                   // the tools root: the pr-watch clone's dev/
  work?: string                                   // PR_WATCH_WORK: where the work folders sit, when not beside the clone
  now: Date                                       // the time of the read, one for all of it
  read(path: string): Promise<string | null>      // null: missing, unreadable or over 4 MiB
  write(path: string, text: string): Promise<void>
  list(path: string): Promise<Entry[]>            // [] when it is no folder
  stat(path: string): Promise<Stat | null>
  real(path: string): Promise<string>             // where the path lands, links followed; the path itself when it leads nowhere
  run(argv: string[], timeoutMs?: number): Promise<Ran>
  env(name: 'CLAUDE_CONFIG_DIR' | 'ANTHROPIC_MODEL'): Promise<string>
}

// The same Io, each command run once per read
export function memo(io: Io): Io {
  const ran = new Map<string, Promise<Ran>>()
  return {
    ...io,
    run(argv, timeoutMs) {
      const key = argv.join('\u0000')
      if (!ran.has(key)) ran.set(key, io.run(argv, timeoutMs).catch(() => ({ code: 1, out: '', cut: false })))
      return ran.get(key)!
    },
  }
}

// A command's output, trimmed; "" when it failed to start
export const out = async (io: Io, ...argv: string[]) => (await io.run(argv)).out.trim()

// A JSON file, or undefined when it is missing or no JSON
export async function readJson(io: Io, path: string): Promise<unknown> {
  const text = await io.read(path)
  if (text === null) return undefined
  try {
    return JSON.parse(text)
  } catch {
    return undefined
  }
}

export const exists = async (io: Io, path: string) => (await io.stat(path)) !== null

// A file written whole: a temp file beside it, then moved over it, so a reader in another session (the board in
// each session, /progress, progress.mjs) never reads half of it
export async function replace(io: Io, path: string, text: string) {
  const temp = path + '.' + io.now.getTime() + '-' + Math.random().toString(36).slice(2) + '.tmp'
  await io.write(temp, text)
  if ((await io.run(['/bin/mv', '-f', temp, path])).code !== 0) await io.run(['/bin/rm', '-f', temp])   // the old one stays
}

// A file's lines, [] when it is missing
export const linesOf = async (io: Io, path: string) => splitLines((await io.read(path)) ?? '')

// A big log's lines kept while its size and time stay the same: its 4 MB tail takes about 0.2 s to read and split
// (2026-10-28, queue.log at 10 MB), and a board with nothing moving read it every 5 s
const bigLog = new Map<string, { size: number; mtimeMs: number; lines: string[] }>()

// A file that grows past what one read takes (4 MiB: queue.log in some months): its lines, its last 4 MB when longer
export async function logLines(io: Io, path: string) {
  const text = await io.read(path)
  if (text !== null) return splitLines(text)
  const at = await io.stat(path)
  if (!at) return []
  const kept = bigLog.get(path)
  if (kept && kept.size === at.size && kept.mtimeMs === at.mtimeMs) return [...kept.lines]
  const lines = splitLines((await io.run(['/usr/bin/tail', '-c', '4000000', path])).out).slice(1)   // its first line cut short
  bigLog.set(path, { size: at.size, mtimeMs: at.mtimeMs, lines })
  return [...lines]
}

// Python's splitlines: no last empty line for a closing newline
export function splitLines(text: string): string[] {
  if (!text) return []
  const lines = text.split(/\r\n|\r|\n/)
  if (lines[lines.length - 1] === '') lines.pop()
  return lines
}

// A plain object, or {} for anything else
export const asRecord = (v: unknown): Record<string, unknown> =>
  v && typeof v === 'object' && !Array.isArray(v) ? (v as Record<string, unknown>) : {}
export const str = (v: unknown) => (typeof v === 'string' ? v : '')
