// The Jira card's own read (the reader's jiraOnly), never holding up the board's read, since a cold Jira takes about
// 15 s; and its "mark read" button, whose record is kept in $.store for every session. register.tsx asks for a read
// through wire.refreshJira after a pick, and a fresh one on Refresh.
//
// The pace (backoff.ts): the probe comes 30 s after a change or a press, then after twice as long for each probe that finds
// nothing new, up to 15 min; two quiet hours, or the Pause button, stop it (pause.ts). The counts below are for the 30 s pace.
//
// The timer is a probe, not a read (the maintainer, 2026-11-05: "I don't want that 2 min sync is not fast enough, if you
// can optimize, please do"). Every 30 s one search asks Jira the `updated` of the card's tickets and of the story's
// subtasks, never from the cache. The same keys and times as at the last read: nothing more. Else one full read, past the
// cache. So a change shows within 30 s + the read's 15 s, not up to 4 minutes (the 2-minute timer met a 2-minute cache
// written a second after its tick: every other tick got the old answer).
// Jira calls per hour, for one story and one session: 120 probes + a full read of 21 calls for each change (about 6 an
// hour) = 246; the 2-minute timer made 15 full reads = 315. The timer also reads in full every 4 minutes (a tick that
// reads does not probe), for what the probe cannot see: a linked ticket's PRs on GitHub, whose news must come as fast as
// before. A change to the story's own tickets also re-saves their exports (prw jira sync), with zero extra Jira calls.
// That is 105 probes + 15 reads x 21 + 6 changes x 21 = 546 an hour, more than 315; Jira's points quota does not
// apply to API-token traffic, only its burst limits (0.7 calls a second at most), so the maintainer accepted it
// (2026-11-05). A card that failed asks again every 2 minutes, as its words say.
import type { EngineInterface, On } from 'claude-code'
import type { Jira } from './model.ts'
import { jiraOnly } from './reader/build.ts'
import { ownStamps, syncDue } from './jirasync.ts'
import { stampsDiffer, stampsOf } from './reader/jira.ts'
import { makeFacts } from './reader/real.ts'
import { BASE_MS } from './backoff.ts'
import { board, jira, observe, PANE, pace, shown, wire } from './state.ts'
import { message } from './text.ts'
import { PACE_EVERY_MS } from './timing.ts'

const BACKSTOP_MS = 4 * 60 * 1000             // a full read at least this often, for what the probe cannot see
const RETRY_MS = 2 * 60 * 1000                // a card that failed asks again after 2 minutes, as its words say
const SEEN_KEY = 'jiraSeen'
const SYNCED_KEY = 'jiraSynced:'              // + the story's key: the times last synced, for every session

const failed = (text: string): Jira => ({ ok: false, why: 'The board could not read Jira (' + text + '). It asks again in 2 minutes.', tickets: [], events: [], new: 0 })

let fresh = false                            // Refresh pressed, or the probe saw a change: the next read skips the 2-minute cache
let probed: Record<string, string> | null = null   // what the probe saw, for the read it asked for (jira.stamps)
let ticks = 0
let tried: Record<string, string> | null = null   // the times of the last sync tried, so a failed one waits for the next change
let triedFor = ''                                  // the story that belongs to
let syncing = false

async function readJira($: EngineInterface) {
  const asked = board.pinned
  jira.fullAt = await $.clock.now()
  if (asked !== triedFor) { triedFor = asked; tried = null }
  const skip = fresh
  fresh = false
  jira.stamps = probed                           // a read the probe did not ask for compares with its own card next time
  probed = null
  try {
    const card = await jiraOnly(makeFacts(wire.io!, skip), board.cwd, board.pinned, board.tickets, jira.seen)
    if (asked !== board.pinned) return         // a pick came meanwhile: this answer is the last story's
    jira.last = card
  } catch (err) {
    jira.last = failed(message(err))
  }
  $.ui.status(shown())
  $.ui.invalidate('ui.render')
}

// One probe. True: it found a change (the card was read again for it); false: nothing new; null: it did not ask (a read
// runs, no story yet, or the card's retry is not due), so the wait stays. A card that failed has nothing to compare with:
// it reads again every 2 minutes, as its words say.
async function probe($: EngineInterface, now: number): Promise<boolean | null> {
  const card = jira.last
  const story = card?.tickets.find((t) => t.rel === 'story')
  if (!board.known || jira.inflight) return null
  const full = async () => {
    const before = JSON.stringify(jira.last)
    await refreshJira($, true)
    return JSON.stringify(jira.last) !== before
  }
  if (now - jira.fullAt >= BACKSTOP_MS) return full()
  const retry = () => (now - jira.fullAt >= RETRY_MS ? full() : null)
  if (!card?.ok || !story) return retry()
  let seen: Record<string, string>
  try {
    seen = await makeFacts(wire.io!).jiraProbe(card.tickets.map((t) => t.key), story.key)
  } catch {
    return retry()                               // Jira does not answer: the full read shows why, in 2 minutes
  }
  const own = ownStamps(card, seen)
  const kept = await $.store.get(SYNCED_KEY + story.key).catch(() => null) as Record<string, string> | null
  if (!syncing && !jira.inflight && card === jira.last && syncDue(kept ?? ownStamps(card, stampsOf(card)), tried, own)) {
    syncing = true
    tried = own
    try {
      if (await makeFacts(wire.io!).jiraSync(story.key, board.cwd)) await $.store.set(SYNCED_KEY + story.key, own).catch(() => {})
    } finally {
      syncing = false
    }
    probed = seen
    await refreshJira($, true)                 // the full read sees the new exports
    return true
  }
  if (jira.inflight || card !== jira.last || !stampsDiffer(jira.stamps ?? stampsOf(card), seen)) return false
  // The card's subtasks come from the story's saved export, so a subtask new in Jira is not on the card after the read:
  // the next probe compares with this answer, not with the card, or it would read at every tick
  probed = seen
  void refreshJira($, true)
  return true
}

// Every 5 seconds: the probe when its time has come, then the next one a wait after this one (30 s, or longer while nothing
// changes). Paused: nothing
async function probeWhenDue($: EngineInterface) {
  if (pace.paused || pace.busy) return
  const now = await $.clock.now()
  if (now < pace.jiraDue) return
  pace.jiraDue = now + pace.jira
  const changed = await probe($, now)
  if (changed === null) return
  const end = await $.clock.now()
  observe('jira', changed, end)
  if (!pace.paused) pace.jiraDue = end + pace.jira
}

function refreshJira($: EngineInterface, now = false) {
  if (now) fresh = true
  if (jira.inflight) jira.again = true      // a pick while one runs: its answer is the last story's, dropped; read again
  else jira.inflight = (async () => { do { jira.again = false; await readJira($) } while (jira.again) })().catch(() => {}).finally(() => { jira.inflight = null })
  return jira.inflight
}

export function registerJira(on: On) {
  // Outermost (registered before register.tsx's own): its start runs inside next and says whether the board runs here
  on('session.start', { isInteractive: true }, async ($, e, next) => {
    const result = await next(e)
    if (!board.service) return result
    try {
      const saved = await $.store.get(SEEN_KEY)
      if (saved && typeof saved === 'object') jira.seen = saved as Record<string, string>
    } catch {
      // none kept yet
    }
    wire.refreshJira = (now = false) => { void refreshJira($, now) }
    pace.jiraDue = (await $.clock.now()) + BASE_MS
    $.clock.every(PACE_EVERY_MS, () => { void probeWhenDue($).catch(() => {}) })
    if (board.known) $.clock.after(3000, () => refreshJira($))
    return result
  })

  // "mark read": everything on the card now counts as seen, for every session
  on('ui.press', { plugin: 'ticketboard', requestId: PANE, element: 'jira-seen' }, async ($, e) => {
    for (const t of (jira.last && jira.last.tickets) || []) jira.seen = { ...jira.seen, [t.key]: t.updated }
    try {
      await $.store.set(SEEN_KEY, jira.seen)
    } catch {
      // kept for this session only
    }
    await refreshJira($)
    return { element: e.element }
  })
}
