// A made-up tools runner for the tests of runner/ts/toolsloop.ts: each step it took, in order, in w.steps; each queue.log
// line in w.said; each Tools In flight call in w.flights; the seconds it slept in w.slept. What it answers comes from its
// fields, which a test changes before the call. Everything goes well unless a test says otherwise. The landing is Rust's
// (board-window/tests/toolsland.rs): here it is one step.
import { NO_RESET } from '../limitwait.ts'
import { asked } from './mackit.mjs'

export const T = '/c/pr-watch/dev'
export const WT = '/c/pr-watch-work/tools'
export const STOP = '/s/STOP-tools'

export function toolsKit() {
  const step = (s) => {
    if (w.steps.push(s) > 5000) throw new Error('a step taken over and over: ' + w.steps.slice(-6).join(' / '))
  }
  const w = {
    t: T, wt: WT, stop: STOP,
    steps: [], said: [], turned: [], grooms: [], flights: [], tasks: [], opts: [], slept: 0,
    plan: 'THE PLAN',                                // what a plan file holds when read
    items: [],                                       // the first item at each look, its title or { title, text, name } (a
                                                     // title alone: its text too); none left: STOP comes
    req: null,                                       // the first VIP mark's item ({ name, title, text }) until its build ends
    unread: [],                                      // the file it cannot read at each look; none left: none
    news: [],                                        // the titles of the files added at each look; none left: none
    part: '',                                        // the new text a build left in its part file ('' none)
    sessions: [],                                    // each session's end ({ result, limited, offline, stop })
    gates: [],                                       // the usage gate at each look; none left: open
    locks: [],                                       // the lock on origin at each look: why it waits; none left: held
    rooms: [],                                       // the gate's room time at each pause; none left: ''
    gateFiles: [],                                   // state/gate.json at each look; none left: '' (unchanged)
    branches: [],                                    // the branches there are
    fresh: true,                                     // a new worktree was made
    stopping: false, idling: false,
    came: (file) => file === STOP && w.stopping,
    stopped: () => '',
    paused: () => false,
    red: () => null,
    macs: [],                                        // the ticket sessions that wait for the Mac at each look (mackit.mjs)
    macWaits: () => asked(w.macs),
    say: (line) => w.said.push(line),
    sleep: (s) => {
      w.slept += s
    },
    unstop: () => step('unstop'),
    gate: () => w.gates.shift() ?? true,
    lock: () => w.locks.shift() ?? '',
    gateFile: () => w.gateFiles.shift() ?? '',
    room: () => w.rooms.shift() ?? '',               // the room time of the gate's note ('' none)
    now: () => new Date(2026, 9, 20, 11, 10),        // Tue 2026-10-20 11:10
    groom: async (added) => w.grooms.push(added),    // the groom after an add: each call's titles
    flight: (args) => w.flights.push(args.join(' ')),
    session: async (task, label, opts = {}) => {
      step(`session ${label}`)
      w.tasks.push(task)
      w.opts.push(opts)
      const end = { result: '', answer: '/t/sessions/a.txt', limited: false, offline: false, login: false, credit: false, limitWait: NO_RESET,
        model: 'opus', ...w.sessions.shift() }       // opus: no retry unless a test says another model
      if (end.stop) w.stopping = true
      return end
    },
    prompt: () => 'PROMPT\n',
    planFile: (slug) => `/t/state/plans/tools-${slug}.md`,
    planPrompt: () => 'PLANPROMPT\n',
    read: (path) => path.endsWith('.item') ? w.part : path.endsWith('.md') ? w.plan : '',
    head: (dir) => (dir === WT ? 'wthead0000' : 'main000000'),
    idle: () => w.idling,
    codes: ['a'], restarts: 0,                       // the code stamp at each look (the last stays); restarts asked
    code: () => (w.codes.length > 1 ? w.codes.shift() : w.codes[0]),
    restartMe: () => {
      w.restarts++
    },
    setIdle: (on) => {
      w.idling = on
    },
    pauseHere: (item) => (w.pauseHereAt ? item === w.pauseHereAt : false),
    // the queue
    firstItem: () => {
      const item = w.items.shift()
      if (item === undefined) w.stopping = true
      return typeof item === 'object' ? { name: 'x.item', ...item }
        : { name: item ? 'x.item' : '', title: item ?? '', text: item ? `**${item}** *(S · bug)*` : '' }
    },
    vipItem: () => w.req,
    vipDone: (name) => {
      step(`vip done ${name}`)
      w.req = null
    },
    unreadLine: () => w.unread.shift() ?? '',
    newItems: () => w.news.shift() ?? [],
    old: [],                                         // the old inbox's files ({ name, title, why }); why: queue-add refuses it
    oldInbox: () => w.old.map(({ name, title }) => ({ name, title })),
    takeOld: (name) => {                             // taken: the file is gone from the old inbox
      step(`take old ${name}`)
      return w.old.splice(w.old.findIndex((x) => x.name === name), 1)[0].why ?? ''
    },
    turn: (item) => w.turned.push(item),
    partPath: () => '/t/state/items/tools-x.item',
    dropPart: () => {
      w.part = ''
    },
    // the item's worktree and branch
    branchExists: (branch) => w.branches.includes(branch),
    freshTree: (branch) => (step(`fresh tree ${branch}`), w.fresh),
    dropTree: (branch) => step(`drop tree${branch ? ` ${branch}` : ''}`),
    // the landing, Rust's: one step each
    land: async (item, branch) => step(`land ${item} ${branch}`),
    parkItem: async (item, branch, why) => step(`park ${item} ${branch} · ${why}`),
    settleLive: async () => step('settle live'),
    agyOn: () => w.agy,
  }
  return w
}
