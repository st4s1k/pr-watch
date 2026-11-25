// ticketboard's peers: the conversations this session has with other Claude sessions on this Mac. Pure, no $. The
// program decides which session a delivery belongs to (`ticketboard peer`, peers.rs); this file keeps the conversations.
// A conversation is { name, msgs: [{ dir: 'out' | 'in', at, text }], notice }, keyed by the peer's session id (or by
// its message address when it is not in the session list). The board keeps them in $.store, one entry per session.
import type { BoardData, Convos, Msg } from './model.ts'

const KEEP = 50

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
