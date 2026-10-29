// The board's Stop as the reader sees it. runner/ts/stop.ts writes state/STOPPED: its first line "<time> now|after", a
// "waits: <what>" line for each wait, "ended <time>" once everything ended; Start removes it. While it is there, a
// runner that does not run was stopped by you: no red stop, no toast, no Stuck row.
import type { BoardData, Stop } from '../model.ts'
import { splitLines, type Io } from './io.ts'

// How it was stopped, since when, what it waits for now ("" once ended) and when it ended; null when not stopped
export async function stop(io: Io, path: string): Promise<Stop | null> {
  const text = await io.read(path)
  if (text === null) return null
  const lines = splitLines(text)
  const first = (lines[0] ?? '').split(' ')
  const waits = lines.filter((l) => l.startsWith('waits: ')).map((l) => l.slice('waits: '.length))
  const ended = lines.filter((l) => l.startsWith('ended ')).map((l) => l.slice('ended '.length))
  return { how: first[first.length - 1] === 'after' ? 'after' : 'now', since: (first[0] ?? '').slice(11, 16),
    waits: ended.length || !waits.length ? '' : waits[waits.length - 1]!, ended: ended.length ? ended[ended.length - 1]!.slice(11, 16) : '' }
}

// Stopped by you: each runner's own stop is no alarm, and one that ended says "off" (the board says the stop once)
export function quiet(data: BoardData) {
  for (const r of [data.runner, data.bugs?.runner, data.testfix?.runner, data.tools?.runner, data.rust?.runner]) {
    if (!r) continue
    r.stopped = null
    if ('state' in r && r.state === 'stopped') r.state = 'off'
  }
}

// The stop for /progress's Stop row: how, since when and what it waits for; once ended, that nothing runs
export function stopWords(st: Stop): string[] {
  if (st.ended) return ['by you at ' + st.ended + ': nothing runs', 'press Start (or run-queue.sh start) to go on; interrupted items build again']
  return [(st.how === 'now' ? 'now' : 'after the current items') + ', pressed at ' + st.since + (st.waits ? ' · waits for ' + st.waits : '')]
}
