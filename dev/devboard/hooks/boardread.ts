// The board's read and /progress's: the reader (reader/progress.ts), in this session, no process of its own. When
// DEVBOARD_READ names a file, the read is given whole in it instead (JSON, as the reader gives it): the tests and
// preview.mjs draw a given read so; a real session never sets it. Pure: register.tsx makes the Io from `$`.
import type { BoardData } from './model.ts'
import type { Io } from './reader/io.ts'
import { iso } from './reader/clock.ts'
import { read, type Options } from './reader/progress.ts'
import { text } from './reader/words.ts'

export async function boardRead(io: Io, given: string, opts: Options): Promise<{ data: BoardData; from: string }> {
  if (!given) return read(io, opts)
  const json = await io.read(given)
  if (json === null) throw new Error('no read in ' + given)
  return { data: JSON.parse(json) as BoardData, from: 'today' }
}

const message = (err: unknown) => (err instanceof Error ? err.message : String(err))

// /progress: how the runners do, in named sections, one line per thing (specs/progress-format.txt), with no Claude turn (specs/plugin-architecture.md, "the long
// run": "/progress becomes a board command that runs without a Claude turn"): the same read as the board's, said in
// words (reader/words.ts). It remembers the time of this look (state/.progress-seen), as the progress skill did; as
// run-queue.sh progress took them: --peek leaves the last look as it was, --all says the last 12 h, --since <ISO> from then
export async function progressText(io: Io, given: string, args = '') {
  const since = /--since\s+(\S+)/.exec(args)?.[1]
  if (/--since/.test(args) && !iso(since)) return 'Nothing read. Give --since a time like 2026-10-07T08:00.'
  try {
    const { data, from } = await boardRead(io, given, { json: false, peek: /--peek\b/.test(args), all: /--all\b/.test(args), since })
    return text(data, from).join('\n')
  } catch (err) {
    return "Could not read the runners' state: " + message(err)
  }
}
