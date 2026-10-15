// The first words of a session's first request, from its transcript (<config>/projects/<folder>/<session id>.jsonl):
// a session whose name Claude Code made up (pr-watch-e0) shows them in its place on the Sessions card (the maintainer,
// 2026-10-15: "I want normal, descriptive names/suffixes"). Only the transcript's start is read: the first request is
// there, and a long session's file is big. Once found, kept by session id: it never changes
import { asRecord, splitLines, str, type Io } from './io.ts'

const HEAD = 65536                  // bytes read from the transcript's start
const MOST = 100                    // characters kept: the row cuts the rest with …
const found = new Map<string, string>()   // by session id: none kept while the transcript holds no request yet

// Claude Code's folder for a session's working folder: each character not a letter or a digit is a dash
export const projectFolder = (cwd: string) => cwd.replace(/[^a-zA-Z0-9]/g, '-')

// The words a person typed: a message's text, '' for a command, a reminder or a tool's result (each starts with <)
function typed(entry: Record<string, unknown>) {
  if (entry.type !== 'user' || entry.isMeta === true) return ''
  const content = asRecord(entry.message).content
  const text = typeof content === 'string' ? content
    : Array.isArray(content) ? content.map((c) => (asRecord(c).type === 'text' ? str(asRecord(c).text) : '')).join(' ') : ''
  const words = text.replace(/\s+/g, ' ').trim()
  return words.startsWith('<') || words.startsWith('Caveat:') ? '' : words
}

// The first request's words, cut to MOST; '' when the transcript is not there or holds none yet
export async function firstAsk(io: Io, config: string, cwd: string, sid: string) {
  if (!sid || !cwd) return ''
  const known = found.get(sid)
  if (known) return known
  const path = config + '/projects/' + projectFolder(cwd) + '/' + sid + '.jsonl'
  const { code, out } = await io.run(['/usr/bin/head', '-c', String(HEAD), path])
  if (code !== 0) return ''
  for (const line of splitLines(out)) {
    let entry: Record<string, unknown>
    try {
      entry = asRecord(JSON.parse(line))
    } catch (err) {
      continue                      // the last line, cut by HEAD
    }
    const words = typed(entry)
    if (!words) continue
    found.set(sid, words.length > MOST ? words.slice(0, MOST - 1).trimEnd() + '…' : words)
    return found.get(sid)!
  }
  return ''
}
