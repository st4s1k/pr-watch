// ticketboard's peers: the conversations this session has with other Claude sessions on this Mac. Pure, no $.
// A conversation is { name, msgs: [{ dir: 'out' | 'in', at, text }], notice }, keyed by the peer's session id (or by
// its message address when it is not in the session list). The board keeps them in $.store, one entry per session.
import type { BoardData, Convos, Msg, Session } from './model.ts'

const KEEP = 50

// A delivery as the model reads it: <cross-session-message from="uds:…" from-name="…" …>body</cross-session-message>
export function envelope(text: unknown): { from: string; fromName: string; body: string } {
  const t = String(text || '')
  const m = /<cross-session-message\b([^>]*)>([\s\S]*?)<\/cross-session-message>/.exec(t)
  if (!m) return { from: '', fromName: '', body: t.trim() }
  const attr = (k: string) => (new RegExp('\\b' + k + '="([^"]*)"').exec(m[1]!) || [])[1] || ''
  return { from: attr('from'), fromName: attr('from-name'), body: m[2]!.trim() }
}

// The conversation key for an address (a name, "uds:<socket>", a session id): the session it names, else itself
export function peerKey(sessions: Session[] | undefined, address: unknown, name = ''): string {
  const a = String(address || '')
  const s = (sessions || []).find((x) => x.sessionId === a || (x.socket && 'uds:' + x.socket === a) ||
    (a && x.name === a) || (name && x.name === name))
  return s ? s.sessionId : a || name
}

// The conversations with one message added (the last KEEP kept): a reply clears its notice, and any message reopens a
// conversation that was closed
export function addMsg(convo: Convos, key: string, name: string, msg: Msg): Convos {
  const old = convo[key] || { name, msgs: [] }
  return {
    ...convo,
    [key]: { ...old, name: name || old.name, msgs: [...old.msgs, msg].slice(-KEEP), notice: msg.dir === 'in' ? '' : old.notice || '',
      closed: false },
  }
}

// Closed: put away, not deleted; the next message either way reopens it. Nothing is blocked: sessions can always
// message each other, the board only keeps the record
export const closeConvo = (convo: Convos, key: string): Convos => (convo[key] ? { ...convo, [key]: { ...convo[key], closed: true, notice: '' } } : convo)

// What the other side is told, so it is not left waiting on nobody
export const closeNote = (me?: string) => 'The user closed this conversation in the ticket board of ' + (me || 'a session') +
  '. Nothing more is expected here; no reply needed.'

export const setNotice = (convo: Convos, key: string, notice: string): Convos => (convo[key] ? { ...convo, [key]: { ...convo[key], notice } } : convo)

// What the board sends: the person's own lines, framed as typed by them here, with where this session works
export function frame(me: string | undefined, data: Pick<BoardData, 'service' | 'branch'> & { story?: { key: string } }, lines: string[]): string {
  const where = [data.service, data.branch].filter(Boolean).join(' ')
  const story = data.story ? data.story.key : ''
  return 'Typed by the user in the ticket board of ' + (me || 'a session') + (where ? ' (' + where + ')' : '') +
    (story ? ', story ' + story : '') + ':\n\n' + lines.join('\n')
}

// Which conversation a "[Cross-session delivery notice]" is about: the session it names, else the last one written to
export function noticeKey(sessions: Session[] | undefined, convo: Convos, text: unknown): string {
  const t = String(text || '')
  const named = (sessions || []).find((x) => x.name && t.includes(x.name))
  if (named) return named.sessionId
  const last = Object.entries(convo).filter(([, c]) => c.msgs.length && c.msgs[c.msgs.length - 1]!.dir === 'out')
  return last.length ? last[last.length - 1]![0] : ''
}

// The notice's words for the row: its first sentence, without the bracketed tag
export const noticeLine = (text: unknown) => String(text || '').replace(/^\s*\[Cross-session delivery notice\]\s*/i, '').split(/\n|(?<=\.)\s/)[0]!.trim()

export const isNotice = (text: unknown) => /\[Cross-session delivery notice\]/i.test(String(text || ''))
