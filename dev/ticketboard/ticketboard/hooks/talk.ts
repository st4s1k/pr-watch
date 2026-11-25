// The talks with other Claude sessions on this Mac, from the Sessions card: a message box per session whose lines go
// as the person's own words, the replies and delivery notices that come back, and what this session's Claude sends
// with SendMessage. The program says which session each delivery belongs to (peers.rs); this file holds the hooks. The
// conversations are kept in $.store, one entry per session, loaded after the board's first read says which session this is.
import type { EngineInterface, On } from 'claude-code'
import type { PeerSaid } from './model.ts'
import { addMsg, closeConvo, closeNote, frame, setNotice } from './peers.ts'
import { board, PANE, talk, wire } from './state.ts'
import { message } from './text.ts'

const live = () => (board.data && board.data.ok ? board.data : null)

// This session's conversations, kept in $.store, once the reader has said which session this is
async function loadConvo($: EngineInterface) {
  const data = live()
  const me = data && data.me && data.me.sessionId
  if (!me || talk.convoFor === me) return
  talk.convoFor = me
  try {
    const saved = await $.store.get('peers:' + me)
    if (saved && typeof saved === 'object') talk.convo = { ...(saved as typeof talk.convo), ...talk.convo }
  } catch {
    // none kept yet
  }
}

async function saveConvo($: EngineInterface) {
  $.ui.invalidate('ui.render')
  if (!talk.convoFor) return
  try {
    await $.store.set('peers:' + talk.convoFor, talk.convo)
  } catch {
    // kept for this session only
  }
}

async function stamp($: EngineInterface) {
  const d = new Date(await $.clock.now())
  return String(d.getHours()).padStart(2, '0') + ':' + String(d.getMinutes()).padStart(2, '0')
}

// Which conversation a delivery belongs to, asked of the program (peers.rs): a message from a session, a notice, or a send.
// Null when there is no board here, no program to ask (an older one has no `peer`), or the call fails: nothing is kept
async function whose(event: { received: { kind: string; text: string } | null; sent: string | null }): Promise<PeerSaid | null> {
  const data = live()
  if (!board.service || !data || !wire.call) return null
  const talks = Object.entries(talk.convo).map(([key, c]) => ({ key, last: c.msgs[c.msgs.length - 1]?.dir ?? '' }))
  try {
    return await wire.call('peer', board.cwd, { sessions: data.sessions, talks, ...event })
  } catch {
    return null
  }
}

// Send the box's lines to a session as the person's own words, and keep them in the conversation
async function sendTo($: EngineInterface, sid: string, lines: string[]) {
  const data = live()
  const peer = ((data && data.sessions) || []).find((x) => x.sessionId === sid)
  if (!data || !peer || !lines.length) return
  let failed = ''
  try {
    const r = await $.session.send({ to: { sessionId: sid }, text: frame(data.me ? data.me.name : undefined, data, lines) })
    if (!r || !r.isDelivered) failed = (r && r.reason) || 'not delivered'
  } catch (err) {
    failed = message(err)
  }
  if (failed) {
    $.ui.toast(peer.name + ' did not get your message (' + failed + '). Your lines are still in the box.')
    return
  }
  const at = await stamp($)
  talk.convo = addMsg(talk.convo, sid, peer.name, { dir: 'out', at, text: lines.join('\n') })
  talk.composing = ''
  talk.draft = []
  await saveConvo($)
}

// Enter in the box: a line is added; Enter on an empty line sends what is there
async function typed($: EngineInterface, sid: string, value: string) {
  if (String(value || '').trim()) {
    talk.draft = [...talk.draft, String(value)]
    $.ui.invalidate('ui.render')
  } else if (talk.draft.length) {
    await sendTo($, sid, talk.draft)
  }
}

// The Sessions card's buttons, by key: message-<id> (open the box), peer-<id> (the whole conversation), close-<id>,
// send-<id>, cancel-<id>
async function pressTalk($: EngineInterface, element: string) {
  const [, what = '', sid = ''] = /^(\w+)-(.*)$/.exec(element) || []
  if (what === 'message') {
    talk.composing = sid
    talk.draft = []
    if (!talk.open.includes(sid)) talk.open = [...talk.open, sid]
  } else if (what === 'peer') {
    talk.open = talk.open.includes(sid) ? talk.open.filter((x) => x !== sid) : [...talk.open, sid]
  } else if (what === 'close') {
    return close($, sid)
  } else if (what === 'send') {
    return sendTo($, talk.composing, talk.draft)
  } else if (what === 'cancel') {
    talk.composing = ''
    talk.draft = []
  }
  $.ui.invalidate('ui.render')
}

// Close: the other side is told no reply is needed, and the conversation is put away (the next message reopens it)
async function close($: EngineInterface, sid: string) {
  const data = live()
  const peer = ((data && data.sessions) || []).find((x) => x.sessionId === sid)
  if (data && peer) {
    try {
      const r = await $.session.send({ to: { sessionId: sid }, text: closeNote(data.me ? data.me.name : undefined) })
      if (!r || !r.isDelivered) $.ui.toast('Closed, but ' + peer.name + ' did not get the notice (' + ((r && r.reason) || 'not delivered') + ').')
    } catch (err) {
      $.ui.toast('Closed, but ' + peer.name + ' did not get the notice (' + message(err) + ').')
    }
  }
  talk.convo = closeConvo(talk.convo, sid)
  if (talk.composing === sid) {
    talk.composing = ''
    talk.draft = []
  }
  talk.open = talk.open.filter((k) => k !== sid)
  await saveConvo($)
}

export function registerTalk(on: On) {
  // Outermost (registered before register.tsx's own): its start runs inside next and says whether the board runs here
  on('session.start', { isInteractive: true }, async ($, e, next) => {
    const result = await next(e)
    if (board.service) wire.afterRead.talk = () => loadConvo($)
    return result
  })

  on('ui.press', { plugin: 'ticketboard', requestId: PANE, element: /^(message|peer|close|send|cancel)-/ }, async ($, e) => {
    await pressTalk($, e.element)
    return { element: e.element }
  })

  // Enter in a message box (msg-<session id>)
  on('ui.input', { plugin: 'ticketboard', requestId: PANE, element: /^msg-/ }, async ($, e, next) => {
    if (e.kind !== 'submit') return next(e)
    await typed($, e.element.slice(4), e.value)
    return { element: e.element, value: e.value }
  })

  // A message from another session, or a delivery notice about one of ours: into the conversation, then on to Claude
  on('session.receive', async ($, e, next) => {
    const said = await whose({ received: { kind: String((e.origin && e.origin.kind) || ''), text: e.text }, sent: null })
    if (said && said.key) {
      if (said.notice === null) {
        const at = await stamp($)
        talk.convo = addMsg(talk.convo, said.key, said.name, { dir: 'in', at, text: said.text })
      } else {
        talk.convo = setNotice(talk.convo, said.key, said.notice)
      }
      await saveConvo($)
    }
    return next(e)
  })

  // What this session's Claude sends with SendMessage goes into the conversation too (the board's own sends are kept
  // where they are made)
  on('session.send', async ($, e, next) => {
    const result = await next(e)
    if (board.service && live() && e.origin && e.origin.kind === 'model' && result && result.isDelivered) {
      const said = await whose({ received: null, sent: e.to })
      if (said && said.key) {
        const at = await stamp($)
        talk.convo = addMsg(talk.convo, said.key, said.name, { dir: 'out', at, text: e.text })
        await saveConvo($)
      }
    }
    return result
  })
}
