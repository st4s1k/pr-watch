// The channel files (the open-channel skill): the story folder's, and the ones this session joined, opened or wrote
// to, each with its sides, the last message, what waits unanswered, and what is new for this session's side.
import type { Joined } from '../model.ts'
import type { Facts } from './facts.ts'
import { basename, join, plain } from './words.ts'

export type ChannelFile = {
  name: string; file: string; sides: string; people: Record<string, string>
  last: { day: string; time: string } | null; unanswered: { from: string; to: string; time: string; what: string }[]
}
export type Ref = { file?: string; name?: string; alias?: string }

const MSG = /^### \[(\d{4}-\d\d-\d\d) (\d\d:\d\d)\]\s+([\w.-]+)\s*→\s*([\w.-]+):\s*(.*)$/
const DONE_WORDS = ['ack', 'leave', 'close']
type Message = [day: string, time: string, from: string, to: string, what: string]
const messages = (text: string): Message[] => text.split(/\r?\n/).flatMap((l) => {
  const m = MSG.exec(l)
  return m ? [[m[1]!, m[2]!, m[3]!, m[4]!, m[5]!] as Message] : []
})
const norm = (p: string) => p.replace(/\/+$/, '')

export function readChannel(path: string, text: string): ChannelFile {
  const h1 = text.split(/\r?\n/).find((l) => l.startsWith('# ')) || ''
  const name = /`([^`]+)`/.exec(h1)
  const sides = /:\s*([^·]+?)\s*(·|$)/.exec(h1)
  const people = Object.fromEntries([...text.matchAll(/^>\s*- \*\*([\w.-]+)\*\*:\s*`([^`]+)`/gm)].map((m) => [m[1]!, m[2]!]))
  const msgs = messages(text)
  const left = new Set(msgs.filter((m) => ['leave', 'close'].includes(m[4].trim().toLowerCase())).map((m) => m[2]))
  const open: ChannelFile['unanswered'] = []
  msgs.forEach(([, hm, from, to, what], i) => {
    if (to === 'all' || DONE_WORDS.includes(what.trim().toLowerCase()) || left.has(to)) return
    if (!msgs.slice(i + 1).some((m) => m[2] === to)) open.push({ from, to, time: hm, what: plain(what) })
  })
  const last = msgs.at(-1)
  return {
    name: name ? name[1]! : basename(path).slice(0, -3), file: path, sides: sides ? plain(sides[1]!) : '', people,
    last: last ? { day: last[0], time: last[1] } : null, unanswered: open,
  }
}

// The channel registries the open-channel skill keeps: pr-watch's, and the older one in the tickets folder
export const registries = (tickets: string, state: string) =>
  [...(state ? [join(state, 'channels', 'REGISTRY.md')] : []), join(tickets, '_channels', 'REGISTRY.md')]

async function registryFile(facts: Facts, name: string, regs: string[]): Promise<string> {
  for (const reg of regs) {
    const text = await facts.read(reg)
    for (const line of (text || '').split(/\r?\n/)) {
      const cells = line.trim().replace(/^\|+|\|+$/g, '').split('|').map((c) => c.trim())
      if (cells.length >= 2 && cells[0] === name) return cells[1]!
    }
  }
  return ''
}

// The channels this session joined, opened or wrote to, each as: its name, sides, which side this session is, the
// last message, the messages for it since it last wrote, open or not, watched by this session or not
export async function joinedChannels(facts: Facts, refs: Ref[], regs: string[], root: string): Promise<Joined[]> {
  const out: Joined[] = []
  const seen = new Set<string>()
  for (const ref of refs) {
    const path = ref.file || await registryFile(facts, ref.name || '', regs)
    if (!path || seen.has(path)) continue
    seen.add(path)
    const text = await facts.read(path)
    if (text === null) {
      out.push({ name: ref.name || basename(path).slice(0, -3), file: path, sides: '', me: '', last: '', new: [], state: 'gone', watching: false })
      continue
    }
    const c = readChannel(path, text)
    const msgs = messages(text)
    const me = ref.alias || Object.entries(c.people).find(([, p]) => norm(p) === norm(root))?.[0] || ''
    const mine = msgs.flatMap((m, i) => (m[2] === me ? [i] : []))
    const since = mine.length ? mine.at(-1)! + 1 : 0
    const fresh = me ? msgs.slice(since).filter((m) => m[2] !== me && (m[3] === me || m[3] === 'all') && m[4].trim().toLowerCase() !== 'ack')
      .map((m) => ({ from: m[2], time: m[1], what: plain(m[4]) })) : []
    const closed = msgs.some((m) => m[4].trim().toLowerCase() === 'close')
    const left = mine.length > 0 && msgs[mine.at(-1)!]![4].trim().toLowerCase() === 'leave'
    out.push({ name: c.name, file: path, sides: c.sides, me, last: c.last ? c.last.time : '', new: fresh,
      state: closed ? 'closed' : left ? 'left' : 'open', watching: false })
  }
  const watched = await facts.watched(out.filter((c) => c.state === 'open').map((c) => c.file))
  for (const c of out) c.watching = watched.has(c.file)
  return out
}

// The story folder's channel files, by name
export async function channelsIn(facts: Facts, folder: string): Promise<ChannelFile[]> {
  const names = ((await facts.list(folder)) || []).filter((e) => !e.dir).map((e) => e.name).sort()
  const out: ChannelFile[] = []
  for (const f of names.filter((n) => /^(CHANNEL.*|.*-CHANNEL)\.md$/.test(n))) {
    const text = await facts.read(join(folder, f))
    if (text !== null) out.push(readChannel(join(folder, f), text))
  }
  return out
}
