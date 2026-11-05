// The replies of one session log (the rest of usage's reading of Claude Code's logs is Rust's: board-window/src/cmds/usage/logs.rs):
// every reply records its tokens, weighed in units (the board's reader/cost.ts units()), each reply once (message id + request id).
import { units } from '../devboard/hooks/reader/cost.ts'
import { isDict, truthy } from './py.ts'

// [(ISO time, units, output tokens)] for one log's text, each reply once
export function replies(text: string): [string, number, unknown][] {
  const seen = new Set<string>()
  const out: [string, number, unknown][] = []
  for (const line of text.split('\n')) {
    if (!line.includes('"usage"')) continue
    let row: unknown
    try {
      row = JSON.parse(line)
    } catch {
      continue
    }
    if (!isDict(row)) continue
    const message = truthy(row.message) ? row.message : {}
    if (!isDict(message)) continue
    const usage = message.usage
    if (!isDict(usage) || !truthy(row.timestamp)) continue
    const id = JSON.stringify([message.id ?? null, row.requestId ?? null])
    if (seen.has(id)) continue
    seen.add(id)
    out.push([row.timestamp as string, units(usage, typeof message.model === 'string' ? message.model : ''),
      'output_tokens' in usage ? usage.output_tokens : 0])
  }
  return out
}
