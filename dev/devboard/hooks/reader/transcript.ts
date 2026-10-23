// A Claude session's own logs, found from its pid: Claude Code's record of it (~/.claude/sessions/<pid>.json: its
// session id and folder), its transcript (~/.claude/projects/<folder in dashes>/<id>.jsonl) and its subagents' logs
// beside it (<id>/**/*.jsonl). A transcript can be past what one read takes (4 MiB): its end is read with tail.
import { asRecord, out, readJson, str, type Io } from './io.ts'

const projects = (io: Io) => io.home + '/.claude/projects'

// The session id and folder of the Claude session <pid>, or null
export async function recordOf(io: Io, pid: string) {
  const r = asRecord(await readJson(io, io.home + '/.claude/sessions/' + pid + '.json'))
  return str(r.sessionId) ? { sid: str(r.sessionId), cwd: str(r.cwd) } : null
}

// The transcript of session <sid>: in its folder's project, else wherever it is
export async function transcriptOf(io: Io, sid: string, cwd: string) {
  const direct = projects(io) + '/' + cwd.replace(/[^A-Za-z0-9]/g, '-') + '/' + sid + '.jsonl'
  if (cwd && (await io.stat(direct))) return direct
  const found = await out(io, '/usr/bin/find', projects(io), '-maxdepth', '2', '-name', sid + '.jsonl')
  return found.split('\n').filter(Boolean)[0] || null
}

// A transcript and its subagents' logs beside it
export async function withAgents(io: Io, main: string) {
  const folder = main.slice(0, -'.jsonl'.length)
  const subs = (await io.stat(folder)) ? (await out(io, '/usr/bin/find', folder, '-name', '*.jsonl')).split('\n').filter(Boolean) : []
  return [main, ...subs.sort((a, b) => Number(a > b) - Number(a < b))]
}

// The transcript and the subagents' logs of session <sid>
export async function logsOf(io: Io, sid: string, cwd: string) {
  const main = await transcriptOf(io, sid, cwd)
  return main ? withAgents(io, main) : []
}

// The last <bytes> of a file, as text ("" when it is not there)
export const tailOf = async (io: Io, path: string, bytes: number) => (await io.run(['/usr/bin/tail', '-c', String(bytes), path])).out

// A runner session's last words (its latest text), from its own transcript; null when it has none to read
export async function noteOf(io: Io, pid: string) {
  const record = await recordOf(io, pid)
  const path = record && (await transcriptOf(io, record.sid, record.cwd))
  if (!path) return null
  const lines = (await tailOf(io, path, 400000)).split('\n')
  for (let i = lines.length - 1; i >= 0; i--) {
    let event: Record<string, unknown>
    try {
      event = asRecord(JSON.parse(lines[i]!))
    } catch {
      continue
    }
    if (event.type !== 'assistant') continue
    const content = asRecord(event.message).content
    const texts = (Array.isArray(content) ? content : []).map(asRecord)
      .filter((b) => b.type === 'text' && str(b.text).trim()).map((b) => str(b.text))
    if (texts.length) return texts[texts.length - 1]!.split(/\s+/).filter(Boolean).join(' ')
  }
  return ''
}
