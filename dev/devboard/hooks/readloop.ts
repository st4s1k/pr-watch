// The board's read loop: what the runners' files say, read in this session (boardread.ts), every 5 s while the pane is
// open and every 30 s while it is closed (for the line under the prompt and the toasts). One read at a time. The pane
// is drawn again only when a read found something new.
// Here, as every function that spells $: validate follows $ only into a function of the same file
import type { EngineInterface, Timer } from 'claude-code'
import { boardRead } from './boardread.ts'
import type { BoardData } from './model.ts'
import { afterRead, gateSettled } from './gate.ts'
import { settingsAfterRead, settingsSettled } from './settings.ts'
import { afterVersionRead } from './version.ts'
import { ownName, showsStatus } from './sessionname.ts'
import { keptGit } from './reader/gitkept.ts'
import { memo, type Io } from './reader/io.ts'
import { board, look, statusText } from './state.ts'
import { tell } from './toastsio.ts'

const OPEN_EVERY_MS = 5000
const CLOSED_EVERY_MS = 30000

let inflight: Promise<void> | null = null       // the read that runs now: one at a time
let again = false                               // one more read right after it: a press changed the board while it ran
let lastRead = ''                               // the last read as text: a read the same as it draws nothing
let lastData: BoardData | null = null           // the data this loop last put on the board: a press that changed it is a change
let timers: Timer[] = []                        // the read timers: one set, however often the session starts

export const message = (err: unknown) => (err instanceof Error ? err.message : String(err))

// The reader's Io in this session: files through $.fs, commands through $.process.run, one command once per read, a git
// answer kept until its repo moves (reader/gitkept.ts)
export async function ioOf($: EngineInterface): Promise<Io> {
  return memo(keptGit({ home: (await $.env.get('HOME')) || '', tools: board.tools, work: board.work, now: new Date(await $.clock.now()),
    read: (path) => $.fs.read(path).then((t) => (typeof t === 'string' ? t : null), () => null),
    write: (path, text) => $.fs.write(path, text),
    list: (path) => $.fs.list(path).then((all) => all.map((e) => ({ name: e.name, kind: e.kind, size: e.size, mtimeMs: e.mtimeMs })), () => []),
    stat: (path) => $.fs.stat(path).then((s) => ({ kind: s.kind, size: s.size, mtimeMs: s.mtimeMs }), () => null),
    real: (path) => $.fs.stat(path, { resolve: true }).then((s) => s.realPath || path, () => path),
    run: (argv, timeoutMs = 30000) => $.process.run(argv, { cwd: board.tools, timeoutMs })
      .then((r) => ({ code: r.exitCode, out: r.stdout, cut: r.isStdoutTruncated })),
    env: async (name) => (name === 'ANTHROPIC_MODEL' ? await $.env.get('ANTHROPIC_MODEL') : await $.env.get('CLAUDE_CONFIG_DIR')) || '' }))
}
export async function given($: EngineInterface) {   // a read given whole (boardread.ts)
  return (await $.env.get('DEVBOARD_READ')) || ''
}

async function read($: EngineInterface) {
  try {
    const rows = await $.config.list()
    const theme = rows.find((r) => r.key === 'theme')
    if (theme) look.theme = String(theme.value)
    const motion = rows.find((r) => /reduc\w*motion/i.test(r.key))
    look.reducedMotion = !!(motion && motion.value === true)
  } catch (err) {
    // the theme stays as it was
  }
  const settledAtStart = gateSettled()
  const settingsAtStart = settingsSettled()
  const changesAtStart = board.changes
  let same = false                              // this read found nothing new
  try {
    const { data } = await boardRead(await ioOf($), await given($), { json: true, peek: true, series: board.isOpen })
    if (board.changes !== changesAtStart) {    // a press while it ran: what it read is older than what the board shows
      again = true
      return
    }
    const next = settingsAfterRead(afterRead(data, settledAtStart), settingsAtStart)
    const stamp = JSON.stringify([next, look.theme, look.reducedMotion])
    same = stamp === lastRead && board.data === lastData && !board.problem && !board.updated
    lastRead = stamp
    if (!same) board.data = lastData = next     // the same read keeps the old object: the board's layout stays too
    board.problem = ''
    board.updated = afterVersionRead(board.updated)
  } catch (err) {
    board.problem = "Could not read the runners' state: " + message(err)
    lastRead = ''
  }
  board.named = showsStatus(await ownName($).catch(() => ''))
  $.ui.status(statusText())                     // always: a press or a close sets it too, so a kept copy could go stale
  if (!same) $.ui.invalidate('ui.render')
}

// One read at a time, and one more right after it when a press changed the board while it ran (read) or when asked
// for a fresh one while it ran (`fresh`: after End or a clear, which wait for the board as it is now)
export function refresh($: EngineInterface, fresh = false) {
  if (inflight) {
    if (fresh) again = true
    return inflight
  }
  inflight = (async () => {
    do {
      again = false
      await read($)
    } while (again)
  })().finally(() => { inflight = null })
  return inflight
}

// One set of timers, whatever starts it; a reload of the module stops them too and the new module starts its own
export function startReading($: EngineInterface) {
  for (const t of timers) t.cancel()          // a start again (a reload, an enable) leaves one set, never 20
  timers = [
    $.clock.every(OPEN_EVERY_MS, async () => {
      if (board.isOpen) await refresh($)
    }),
    $.clock.every(CLOSED_EVERY_MS, async () => {
      if (!board.isOpen) await refresh($)       // open, the pane's own reads keep the data fresh
      await tell($)
    }),
  ]
  $.clock.after(1000, () => refresh($))       // the status line from the start, without holding the session up
}
