// The engine as the mod meets it. The mod asks one program, `~/.local/bin/ticketboard`, through process.run; here the
// program's recorded answers stand in for it (tests/fixture/worlds.ts, from boards.js, which the program's own tests write
// from the made-up worlds of scenarios.json). `world.scenario` names the world the program is in now, and a test may swap
// it mid-test (a PR merged, a ticket moved). The runs of the program go into `runs`, as its own would be seen.
import type { On } from 'claude-code'
import type { Jira, Session } from '../hooks/model.ts'
import { message } from '../hooks/text.ts'
import BOARDS from './fixture/worlds.ts'

export const HOME = '/home/dev'
export const CWD = '/work/acme-invoices'
export const BIN = HOME + '/.local/bin/ticketboard'
export const DEFAULT_SCENARIO = 'jira is read apart'

type Stamps = Record<string, string>
type Ran = { code: number; stdout: string; stderr: string }
export type World = {
  scenario: string                                        // the world the program answers in: a name of scenarios.json
  stamps?: Stamps                                         // each ticket's `updated` in Jira now, as the probe sees it; none: as the card says
  http?: Record<string, string>                           // a URL's status code to a plain GET; none: no answer
  synced: string[]                                        // the stories whose exports the program saved, in order
  syncFails?: boolean                                     // that save fails
  fails?: Record<string, string>                          // a word the program fails: exit 1, this line first on stderr
  gone?: boolean                                          // there is no program on the machine: running it cannot start
  hold?: { board?: Promise<void>; jira?: Promise<void>; pace?: Promise<void> }  // the program's answer waits until the test lets go (jira: the card and the probe)
}

const ran = (stdout: string, code = 0): Ran => ({ code, stdout, stderr: code ? 'no' : '' })

export const stampsOf = (card: Jira): Stamps => Object.fromEntries(card.tickets.map((t) => [t.key, t.updated]))
// As jirasync.rs `stamps_differ`: a key more or fewer, or a time that moved
export const stampsDiffer = (known: Stamps, probed: Stamps) => Object.keys(known).length !== Object.keys(probed).length || Object.entries(known).some(([k, v]) => probed[k] !== v)

// The probe's times without the card's linked tickets: a new subtask (not on the card yet) still counts as the story's.
// As jirasync.rs `own_stamps`
export function ownStamps(card: Jira, stamps: Stamps): Stamps {
  const linked = new Set(card.tickets.filter((t) => t.rel === 'linked').map((t) => t.key))
  return Object.fromEntries(Object.entries(stamps).filter(([k]) => !linked.has(k)))
}

// A save is due when the times differ from the last save, and from the last try. As jirasync.rs `sync_due`
export const syncDue = (kept: Stamps, tried: Stamps | null, own: Stamps) => stampsDiffer(kept, own) && stampsDiffer(tried ?? {}, own)

type Ask = { key?: string; planned?: Record<string, string[]>; seen?: Stamps | null }

// The waits between reads, as pace.rs `next`, line for line: a change, no pace yet or no reader sets all three to their lowest;
// else only that reader's wait doubles, never past 15 min. A missing number counts as its base
const BASE_MS = 30 * 1000
const URL_BASE_MS = 2 * 60 * 1000
const MAX_MS = 15 * 60 * 1000
type Waits = { github: number; jira: number; urls: number }
export function nextWaits(ask: { pace: Partial<Waits> | null; read: string | null; changed: boolean }): Waits {
  const lowest = { github: BASE_MS, jira: BASE_MS, urls: URL_BASE_MS }
  if (!ask.pace || !ask.read || ask.changed || !(ask.read in lowest)) return lowest
  const read = ask.read as keyof Waits
  const now = { github: ask.pace.github ?? BASE_MS, jira: ask.pace.jira ?? BASE_MS, urls: ask.pace.urls ?? URL_BASE_MS }
  return { ...now, [read]: Math.min(MAX_MS, Math.max(lowest[read], now[read]) * 2) }
}

// What a prompt names the session, as names.rs `named`, line for line: a typed /ticket-workflow KEY counts from the person
// only (no source, "" or "user"), the start prompt PR Watch sends from any source, and says it started; a key is its
// story's name, else the key and the repo; no repo (not a service repo, or nothing read yet): no name
const TYPED = /^\s*\/ticket-workflow\s+(?:start\s+)?([A-Za-z][A-Za-z0-9]*-\d+)\b/
const STARTED = /^\s*Use the \S+ skill: let's work on ([A-Za-z][A-Za-z0-9]*-\d+)\b/
type NameAsk = { names: { repo: string; keys: Record<string, string> } | null; prompt: string; source: string | null }
export function named(ask: NameAsk) {
  const started = STARTED.exec(ask.prompt)?.[1]
  const typed = !ask.source || ask.source === 'user' ? TYPED.exec(ask.prompt)?.[1] : undefined
  const key = (typed || started)?.toUpperCase()
  const repo = ask.names?.repo || ''
  if (!key || !repo) return { name: '', started: Boolean(started) }
  return { name: ask.names!.keys[key] ?? key + '-' + repo, started: Boolean(started) }
}

// Which conversation a delivery belongs to, as peers.rs `received` and `sent`, line for line. Its parts first.
// A delivery as the model reads it: <cross-session-message from="uds:…" from-name="…" …>body</cross-session-message>
export function envelope(text: string): { from: string; fromName: string; body: string } | null {
  const m = /<cross-session-message\b([^>]*)>([\s\S]*?)<\/cross-session-message>/.exec(text)
  if (!m) return null
  const attr = (k: string) => (new RegExp('\\b' + k + '="([^"]*)"').exec(m[1]!) || [])[1] || ''
  return { from: attr('from'), fromName: attr('from-name'), body: m[2]!.trim() }
}

// The conversation key for an address (a name, "uds:<socket>", a session id): the session it names, else itself
export function peerKey(sessions: Session[], address: string, name = ''): string {
  const s = sessions.find((x) => x.sessionId === address || (x.socket && 'uds:' + x.socket === address) ||
    (address && x.name === address) || (name && x.name === name))
  return s ? s.sessionId : address || name
}

export const isNotice = (text: string) => /\[Cross-session delivery notice\]/i.test(text)

// The notice's words for the row: its first sentence, without the bracketed tag
export const noticeLine = (text: string) => text.replace(/^\s*\[Cross-session delivery notice\]\s*/i, '').split(/\n|(?<=\.)\s/)[0]!.trim()

// Which conversation a notice is about: the session it names, else the last one written to
export function noticeKey(sessions: Session[], talks: { key: string; last: string }[], text: string): string {
  const named = sessions.find((x) => x.name && text.includes(x.name))
  if (named) return named.sessionId
  return talks.filter((t) => t.last === 'out').at(-1)?.key ?? ''
}

type PeerAsk = { sessions: Session[]; talks: { key: string; last: string }[]; received: { kind: string; text: string } | null; sent: string | null }
export function whose(ask: PeerAsk) {
  const none = { key: '', name: '', notice: null as string | null, text: '' }
  if (typeof ask.sent === 'string') {
    const key = peerKey(ask.sessions, ask.sent)
    return { ...none, key, name: ask.sessions.find((x) => x.sessionId === key)?.name ?? ask.sent }
  }
  const got = ask.received
  if (!got) return none
  if (isNotice(got.text)) return { ...none, key: noticeKey(ask.sessions, ask.talks, got.text), notice: noticeLine(got.text) }
  if (got.kind !== 'peer' && got.kind !== 'peer-send-message') return none
  const env = envelope(got.text)
  return env ? { ...none, key: peerKey(ask.sessions, env.from, env.fromName), name: env.fromName, text: env.body } : none
}

export function answerFrom(on: On, world: World, runs: string[][]) {
  // What the program recorded in this world for the pick, and the steps a session was seen doing, else for no pick
  function recorded(ask: Ask) {
    const key = ask.key || ''
    const steps = Object.values(ask.planned || {}).flat().join('+')
    const names = key ? [...(steps ? [`${world.scenario}, ${key}, planned ${steps}`] : []), `${world.scenario}, ${key}`] : [world.scenario]
    const found = names.map((name) => BOARDS[name]).find(Boolean)
    if (!found) throw new Error(`no recorded answer for "${names.at(-1)}": add the world to tests/fixture/scenarios.json`)
    return found
  }

  // The card with every ticket marked read at its time has no news: jira.rs `read_news` counts what is newer than the mark
  function card(ask: Ask): Jira {
    const found = recorded(ask).jira
    const read = found.ok && found.tickets.length > 0 && found.tickets.every((t) => ask.seen?.[t.key] === t.updated)
    return read ? { ...found, new: 0, events: [] } : found
  }

  // As jirasync.rs `probed`, line for line: Jira's times now, a save when one is due, and whether the card must be read again
  function probe(ask: { card: Jira; stamps: Stamps | null; kept: Stamps | null; tried: Stamps | null }) {
    const story = ask.card.tickets.find((t) => t.rel === 'story')
    if (!story) throw new Error('usage')
    const seen = world.stamps ?? stampsOf(ask.card)
    const own = ownStamps(ask.card, seen)
    const kept = ask.kept ?? ownStamps(ask.card, stampsOf(ask.card))
    if (!syncDue(kept, ask.tried, own)) return { ok: true, seen, own, sync: 'none', changed: stampsDiffer(ask.stamps ?? stampsOf(ask.card), seen) }
    world.synced.push(story.key)
    return { ok: true, seen, own, sync: world.syncFails ? 'failed' : 'saved', changed: true }
  }

  // The Jira news: the program's `moves`. Its `known` is only a world's name here (the opaque thing the hooks pass back); a
  // card read in the world it was learned in tells nothing, and a card that was not read forgets nothing (`known` comes
  // back as it went in). What moved since the default world is what the program recorded for the card's story in this
  // world (tests/fixture/boards.js, "moves"), as it would have told it. The hooks swallow a failed call, so a world that
  // has the story's card recorded (a test of the news) but no `moves` to give says why as the line it gives, where the
  // test's own expectation shows it; a world with no card of the story is no test of the news, and tells nothing
  function moves(ask: { known: string | null; card: Jira | null }) {
    if (!ask.card?.ok) return { known: ask.known, said: [] }
    const known = world.scenario
    const keyed = BOARDS[`${known}, ${ask.card.story}`]
    if (!ask.known || ask.known === known || !keyed) return { known, said: [] }
    const why = ask.known !== DEFAULT_SCENARIO
      ? `moves are recorded from the default world only, not from "${ask.known}"`
      : !keyed.moves && `no recorded answer for "moves" of ${ask.card.story} in "${known}": add the world to tests/fixture/scenarios.json`
    return { known, said: why ? ['test engine: ' + why] : keyed.moves }
  }

  // `ticketboard <word> <folder> [<ask>]`: one JSON line, exit 0; a failure says its line on stderr, exit 1
  async function program(argv: readonly string[]): Promise<Ran> {
    const [, word = '', , text] = argv
    if (world.fails?.[word]) return { code: 1, stdout: '', stderr: world.fails[word] + '\nthe lines after the first say more\n' }
    const ask = text ? JSON.parse(text) : {}
    try {
      if (word === 'probe') return ran(JSON.stringify(recorded({}).probe) + '\n')
      if (word === 'board') {
        if (world.hold?.board) await world.hold.board
        return ran(JSON.stringify(recorded(ask).board) + '\n')   // recorded as the hooks ask: the card read apart (seen: null)
      }
      if (word === 'jira' || word === 'jira-probe') {
        if (world.hold?.jira) await world.hold.jira
        return ran(JSON.stringify(word === 'jira' ? card(ask) : probe(ask)) + '\n')
      }
      if (word === 'moves') return ran(JSON.stringify(moves(ask)) + '\n')
      if (word === 'name') return ran(JSON.stringify(named(ask)) + '\n')
      if (word === 'peer') return ran(JSON.stringify(whose(ask)) + '\n')
      if (word === 'pace') {
        if (world.hold?.pace) await world.hold.pace
        return ran(JSON.stringify(nextWaits(ask)) + '\n')
      }
      return { code: 2, stdout: '', stderr: 'ticketboard probe <folder> | jira <folder> <ask> | jira-probe <folder> <ask> | board <folder> <ask> | moves <folder> <ask> | pace <folder> <ask> | name <folder> <ask> | peer <folder> <ask>' }
    } catch (err) {
      return { code: 1, stdout: '', stderr: message(err) }
    }
  }

  on('process.run', async ($, e) => {
    const argv = [...e.argv]
    runs.push(argv)
    if (argv[0] === BIN && world.gone) throw new Error('spawn ' + BIN + ' ENOENT')   // as process.run rejects when a command cannot start
    const [cmd] = argv
    let r: Ran
    if (cmd === BIN) r = await program(argv)
    else if (cmd === 'curl') {                    // -w %{http_code}: 000 and a failure when nothing answers
      const code = world.http?.[argv.at(-1)!]
      r = code ? ran(code) : ran('000', 28)
    } else r = cmd === 'mkdir' || cmd === '/usr/bin/open' ? ran('') : ran('', 127)
    return { value: { exitCode: r.code, stdout: r.stdout, stderr: r.stderr, isStdoutTruncated: false, isStderrTruncated: false } } as never
  })
  on('env.get', ($, e) => ({ value: { HOME, TMPDIR: '/tmp' }[e.name] }) as never)
  return program                                  // for a test that asks the program itself (program.test.ts)
}
