// What the board's tests share: the stubs that stand for the engine (each read is given whole: DEVBOARD_READ names a
// file whose fs.read answers with a read from fixtures.ts; HOME is a made-up folder, Claude Code's session records are
// `sessions`), the pane mounted as a surface draws it, and the board drawn on its own, with a few reads of what was
// drawn. Nothing real runs. The reader's own tests (reader*.test.ts) give it a fake world instead (world.ts).
import { expect, mock } from 'claude-code/testing'
import type { Elements, On, RenderElement } from 'claude-code'
import type { Engine, Mounted, Plugin } from 'claude-code/testing'
import type { BoardData } from '../hooks/model.ts'
import { Board, type BoardActions, type BoardView } from '../hooks/components/Board.tsx'
import { optionKey, type Dropdowns, type OpenList } from '../hooks/dropdown.ts'
import type { SessionRecord } from '../hooks/sessionname.ts'
import { asNode, frame, inFlow, isRow, natural, textOf, type Node } from '../hooks/layout.ts'
import type { Folded } from '../hooks/folds.ts'
import { FOLDS_KEY } from '../hooks/foldsio.ts'
import { FIRST_PICKS, type Picks } from '../hooks/lists.ts'
import { PALETTES, type Palette } from '../hooks/palette.ts'
import { drawn as drawnMoving, drawWith, type Moving } from '../hooks/ui/context.ts'

export const HOME = '/Users/dev'
export const WS = HOME + '/code'                  // where the clone sits
export const CLONE = WS + '/pr-watch'
export const WORK = WS + '/pr-watch-work'         // its work folders: dev, bugs, tools ...
export const TOOLS = CLONE + '/dev'
// What fs.stat finds: the clone (its own .git folder, dev/run-queue.sh) and worktrees of it (their .git a file)
const KINDS: Record<string, 'file' | 'dir'> = { [CLONE + '/.git']: 'dir', [TOOLS + '/run-queue.sh']: 'file',
  ...Object.fromEntries(['dev', 'bugs', 'tools'].flatMap((w) =>
    [[WORK + '/' + w + '/.git', 'file'], [WORK + '/' + w + '/dev/run-queue.sh', 'file']])) }
export const GATE = TOOLS + '/state/gate.json'
export const SESSIONS = HOME + '/.claude/sessions'
export const ME = 'this-session'                 // $.session.id()
export const READ = '/fixture/read.json'          // DEVBOARD_READ: each read of it is the next answer
export const SUITE_SHA = '83201e2a5c0d'           // the commit a release tag names, when its suite log is asked for

export const pane = (columns: number) => ({
  plugin: 'devboard',
  component: 'Pane',
  requestId: 'devboard',
  viewport: { columns: columns + 4, rows: 90 },
  props: { title: 'Dev board', isFocused: false, bodyColumns: columns, placement: 'dock', scroll: { offset: 0, bodyRows: 85 }, view: {} },
}) as const

type Options = { ask?: string; ends?: string; fail?: string; theme?: string; still?: boolean; mv?: string; clear?: string
  suite?: string | null // the release's suite log as written (null: its commit known, its log gone; unset: no commit)
  world?: { files: Record<string, string>; runs?: (argv: string[]) => string }   // no read given: the reader reads these
  ownStore?: boolean    // the test makes its own $.store (none is made here)
  version?: string      // plugin.json's version on disk (no fs.read answered without it or sessions)
  term?: string         // TERM_PROGRAM: the terminal the session runs in (unset: one that draws no pictures)
  ghostty?: boolean     // GHOSTTY_RESOURCES_DIR set: Ghostty's own variable, kept where TERM_PROGRAM is not
  sessions?: SessionRecord[]; gone?: number[]    // the records in ~/.claude/sessions; the pids whose process ended
  root?: string         // $.session.root(), where the session started ('' unset: only the folder it is in counts)
  slowRead?: number; slowMv?: number }   // ms a read takes (its answer is what holds when it starts), and the rename that writes gate.json
export type Calls = {
  runs: string[][]; reads: number; status: string[]; registered: string[]; toasts: string[]; asked: string[]; blits: string[]
  painted: Record<string, string>   // the cells each key was last repainted with
  writes: [string, string][]; opened: Record<string, unknown>[]; renamed: string[]; closed: string[]
}
type Answers = BoardData[] | ((calls: Calls) => BoardData)

// The stubs every test needs; `answers` is what the reader gives, read after read (the last one repeats)
export function stubs(on: On, answers: Answers, opts: Options = {}) {
  const calls: Calls = { runs: [], reads: 0, status: [], registered: [], toasts: [], asked: [], blits: [], painted: {}, writes: [], opened: [],
    renamed: [], closed: [] }
  const ok = (stdout: string, exitCode = 0, stderr = '') =>
    ({ value: { exitCode, stdout, stderr, isStdoutTruncated: false, isStderrTruncated: false } })
  if (!opts.ownStore) {                                   // $.store as a plain object; Usage on a calm week is folded at first on the board, tests meet it open
    const kept: Record<string, unknown> = { [FOLDS_KEY]: { 'usage-calm': false } }
    on('store.get', ($, e) => ({ value: kept[e.key] }) as never)
    on('store.set', ($, e) => {
      kept[e.key] = e.value
      return { value: undefined } as never
    })
  }
  on('fs.write', ($, e) => {
    calls.writes.push([e.path, String(e.text)])
    return { value: undefined }
  })
  let n = 0
  on('fs.read', async (_, e) => {
    if (e.path === READ) {
      calls.reads += 1
      if (opts.fail) throw new Error(opts.fail)
      const answer = typeof answers === 'function' ? answers(calls) : answers[Math.min(n++, answers.length - 1)]
      if (opts.slowRead) await clock.sleep(opts.slowRead)   // the mocked clock: it answers once a test advances past it
      return { value: JSON.stringify(answer) } as never
    }
    if (opts.version && e.path.endsWith('/.claude-plugin/plugin.json')) return { value: JSON.stringify({ name: 'devboard', version: opts.version }) } as never
    if (typeof opts.suite === 'string' && e.path === TOOLS + '/sessions/suite-' + SUITE_SHA.slice(0, 7) + '.log') return { value: opts.suite } as never
    if (opts.world && e.path in opts.world.files) return { value: opts.world.files[e.path] } as never
    const record = opts.sessions?.find((r) => e.path === SESSIONS + '/' + r.pid + '.json')
    if (!record) throw new Error('no such file: ' + e.path)
    return { value: JSON.stringify(record) } as never
  })
  on('fs.stat', ($, e) => {
    const kind = KINDS[e.path]
    if (!kind) throw new Error('no such file: ' + e.path)
    return { value: { kind, size: 1, mtimeMs: 0, isLink: false } } as never
  })
  on('fs.list', ($, e) => {
    if (!opts.sessions || e.path !== SESSIONS) throw new Error('no such folder: ' + e.path)
    return { value: opts.sessions.map((r) => ({ name: r.pid + '.json', kind: 'file', size: 1, mtimeMs: 0, isLink: false })) } as never
  })
  on('session.id', () => ({ value: ME }) as never)
  on('session.root', () => ({ value: opts.root ?? '' }) as never)
  on('command.run', { command: 'rename' }, ($, e) => {
    calls.renamed.push(e.args)
    return { text: '' }
  })
  const clock = mock.clock(on)
  mock.env(on, { ...(opts.world ? { HOME } : { HOME, DEVBOARD_READ: READ }), ...(opts.term ? { TERM_PROGRAM: opts.term } : {}),
    ...(opts.ghostty ? { GHOSTTY_RESOURCES_DIR: '/Applications/Ghostty.app/Contents/Resources/ghostty' } : {}) })
  on('session.start', ($, e) => ({ cwd: e.cwd }))
  on('command.register', ($, e) => {
    calls.registered.push(e.name)
    return { value: { command: e.name } }
  })
  on('config.list', () => ({ value: [{ key: 'theme', value: opts.theme || 'dark' }, ...(opts.still ? [{ key: 'prefersReducedMotion', value: true }] : [])] }) as never)
  on('process.run', ($, e) => {
    const argv = [...e.argv]
    calls.runs.push(argv)
    if (argv[0] === '/bin/kill') return ok('')
    if (argv[0] === '/bin/ps') {                    // ps -o pid= -p <pids>: the ones whose process runs
      const live = String(argv[4]).split(',').filter((p) => !(opts.gone || []).includes(Number(p)))
      return ok(live.map((p) => '  ' + p + '\n').join(''), live.length ? 0 : 1)
    }
    if (argv[2] === 'errorwatch') return ok(opts.clear ? '' : '1', opts.clear ? 1 : 0, opts.clear || '')   // --clear-shown
    if (argv[2] === 'endsession') return ok(opts.ends ?? '')   // what it printed: ended <pid>, gone <pid>
    if (argv[2] === 'set-setting') return ok('', opts.mv ? 1 : 0, opts.mv || '')   // run-queue.sh set-setting <runner> <part> <value>
    if (argv[0] === '/bin/mv') return opts.slowMv ? clock.sleep(opts.slowMv).then(() => ok('')) : ok('', opts.mv ? 1 : 0, opts.mv || '')
    if (argv.includes('rev-list')) return opts.suite === undefined ? ok('', 128, 'unknown revision') : ok(SUITE_SHA + '\n')
    return ok(opts.world?.runs?.(argv) ?? '')       // any other command: it ran and printed what the world says
  })
  on('ui.status', ($, e) => {
    calls.status.push(e.text ?? '')
    return { value: undefined }
  })
  on('ui.toast', ($, e) => {
    calls.toasts.push(e.text)
    return { value: undefined }
  })
  on('ui.blit', ($, e) => {
    calls.blits.push(e.key)
    if ('cells' in e) calls.painted[e.key] = String(e.cells)
    return { value: {} } as never
  })
  on('ui.log', () => ({ value: undefined }))
  on('ui.open', ($, e) => {
    calls.opened.push({ ...e })
    return { value: { isPlaced: true } } as never
  })
  on('ui.close', ($, e) => {
    calls.closed.push(e.id)
    return { value: undefined } as never
  })
  on('tool.call', ($, e) => {
    if (e.tool !== 'AskUserQuestion') return { result: '' } as never
    const question = (e as unknown as { questions: { question: string }[] }).questions[0]?.question || ''
    calls.asked.push(question)
    return { result: { answers: { [question]: opts.ask || 'Keep it running' } } } as never
  })
  return { calls, clock }
}

// Closes the board through its ui.close hook, as its ✕ does (but by a plugin: a selected list does not let go first).
// A test's own `$` has no ui.close; an inline plugin's has: `test(name, { plugins: [CLOSER] }, body)`
export const CLOSER: Plugin = {
  name: 'closer',
  register(on) {
    on('command.run', { command: 'close-board' }, async ($) => {
      await $.ui.close({ id: 'devboard' })
      return {}
    })
  },
}
export const closeBoard = ($: Engine) => $.command.run({ command: 'close-board', args: '' } as never)

export async function start($: Engine, cwd = CLONE, isInteractive = true) {
  await $.session.start({ surface: 'terminal', isInteractive, cwd } as never)
}

export async function opened($: Engine, columns = 80, surface: 'terminal' | 'desktop' = 'terminal') {
  await start($)
  await $.command.run({ command: 'devboard', args: '' } as never)
  return $.ui.mount({ ...pane(columns), surface } as never) as Promise<Mounted<'terminal' | 'desktop', 'Pane'>>
}

export type Ui = Awaited<ReturnType<typeof opened>>
// The pane drawn again scrolled to `offset`, a window 30 rows tall, as a scroll step draws it
export const scrollTo = (ui: Ui, offset: number, columns = 140) =>
  ui.redraw({ ...pane(columns).props, scroll: { offset, bodyRows: 30 } } as never)

export const has = async (ui: Pick<Mounted, 'find'>, text: string | RegExp) => expect(await ui.find({ type: 'Text', text })).toBeDefined()
// A click on a hit layer, at its row `y`: the second row of a card's layer is its title line (it folds the card), so a
// click in a card is on its third
// x 6: past a queue's numbers, where a click places a pause here (queuehit.tsx)
export const click = (ui: Ui, key: string, y = 2) => ui.pointer({ type: 'down', x: 6, y, button: 'left', in: 'hit-' + key })
export const clickTitle = (ui: Ui, key: string) => click(ui, key, 1)
// A dropdown's pick, as the person makes it: a click on its face opens its list, a click on the option picks it
export async function pick(ui: Ui, key: string, value: string) {
  await ui.press({ key })
  await ui.press({ key: optionKey(key, value) })
}
// What a button says as the terminal draws it: "[ Log ]", a plain one (a dropdown's face, "4 ▾") its label alone
export const face = (b: Node) => (b.props?.plain ? String(b.props?.label) : '[ ' + b.props?.label + ' ]')
// A list's title line as the terminal lays it: its parts one column apart, the words padded to their room
export const titleLine = (head: Node) =>
  inFlow(head).map((k) => (k.type === 'Button' ? face(k) : said(k).padEnd(Number(k.props?.width)))).join(' ')
export const drawn = async (ui: Ui, key: string) => (await ui.find({ key }))?.text || ''
export const edge = async (ui: Ui, key: string) => (await ui.find({ key }))?.props.borderColor

// A Raster's cells: [character, colour] each
export const colours = (b64: string) => {
  const bytes = Uint8Array.from(atob(b64), (c) => c.charCodeAt(0))
  const words = new Uint32Array(bytes.buffer)
  return Array.from({ length: words.length / 3 }, (_, i) => [String.fromCodePoint(words[i * 3] || 32), words[i * 3 + 1]] as [string, number])
}
export const rgb = (c: { r: number; g: number; b: number }) => (c.r << 16) | (c.g << 8) | c.b

// The board drawn on its own, as the pane draws it in the terminal: elements made by `h` (what every surface's table
// makes), the pane's folds, what its buttons opened and its lists as `ui` says: `sessions`, `notify`, `errors` and
// `tools` open those cards (folded at first), `folded` folds others (Usage on a calm week, "usage-calm", is open here, folded at first on the board); `log`, `watch`, `watchBugs` and `watchTests` as their buttons
const make = (type: string) => (props: Record<string, unknown>) => {
  const { children, ...rest } = props
  return h(type, rest, children) as RenderElement
}
const TABLE = Object.fromEntries(['Box', 'Text', 'Button', 'Input', 'Select', 'Link', 'Code', 'Markdown', 'Client', 'Raster', 'Image']
  .map((type) => [type, make(type)])) as unknown as Elements['terminal']
const NONE: BoardActions = { pause: () => {}, stop: () => {}, start: () => {}, startTests: () => {}, credit: () => {}, cloud: () => {}, toggle: () => {}, dismiss: () => {}, doneSeen: () => {}, clearError: () => {},
  end: () => {}, session: () => {}, sessions: () => {}, scroll: () => {}, rows: () => {}, chart: () => {}, day: () => {}, gateMode: () => {}, suiteLog: () => {}, setting: () => {} }

// What a test opens: Sessions (`away`: its other sessions on this Mac), Notifications, Errors and the Tools lane (folded at first), the log and each Watch card
// (their buttons'); `folded`: the cards it folds
type Opens = 'sessions' | 'away' | 'notify' | 'errors' | 'tools' | 'log' | 'watch' | 'watchBugs' | 'watchTests'
export type View = Partial<Record<Opens, boolean>> & Partial<Pick<BoardView, 'selected' | 'notes' | 'chart' | 'day' | 'dayHover' | 'updated'>> & { tops?: Partial<BoardView['tops']> }
  & { line?: { card: string; line: string }; picks?: Partial<Picks>; open?: string; pictures?: boolean; onOpen?: Dropdowns['onOpen']; folded?: string[] }   // `pictures`: drawn in a terminal that draws them (Ghostty)
// `list`: the open dropdown's, as its face drew it
export type Drawn = { tree: Node; moving: Moving[]; list: OpenList | null; pulsing: boolean }

export function drawBoard(d: BoardData | null, cols: number, ui: View = {}, problem = '', palette: Palette = PALETTES.dark): Drawn {
  const moving: Moving[] = []
  const view: BoardView = {
    toggles: { log: !!ui.log, watch: !!ui.watch, watchBugs: !!ui.watchBugs, watchTests: !!ui.watchTests },
    tops: { queue: 0, bugs: 0, testfix: 0, tools: 0, released: 0, done: 0, queueDone: 0, bugsDone: 0, testfixDone: 0, queueParked: 0, bugsParked: 0,
      testfixParked: 0, toolsParked: 0, ...ui.tops }, selected: ui.selected || null, picks: { ...FIRST_PICKS, ...ui.picks }, notes: ui.notes || [],
    chart: ui.chart || 'week', day: ui.day, dayHover: ui.dayHover, updated: ui.updated,
  }
  const dropdowns: Dropdowns = { open: ui.open || null, onOpen: ui.onOpen || (() => {}), list: null, room: cols }
  const folds: Folded = { sessions: !ui.sessions, 'sessions-away': !ui.away, notify: !ui.notify, errors: !ui.errors, 'group-tools': !ui.tools, 'usage-calm': false,
    ...Object.fromEntries((ui.folded || []).map((card) => [card, true])) }
  const context = { el: TABLE, terminal: true, pictures: !!ui.pictures, blocks: !!ui.pictures, palette, frame: 0, moves: true, moving, pulsing: false, dropdowns, folds, hover: ui.line }
  const tree = asNode(drawWith(context, () => <Board data={d} width={cols} view={view} on={NONE} problem={problem} />))
  return { tree, moving: drawnMoving(moving, tree), list: dropdowns.list, pulsing: context.pulsing }
}
export const board = (d: BoardData | null, cols: number, ui: View = {}) => drawBoard(d, cols, ui).tree

// One part of the board drawn on its own, as the board draws it
export const drawPart = (part: () => RenderElement) =>
  asNode(drawWith({ el: TABLE, terminal: true, palette: PALETTES.dark, frame: 0, moves: true, moving: [], pulsing: false, folds: { 'usage-calm': false } }, part))

// Reads of a drawn tree: an element by key (cards and lines keep their keys), the text it shows, run by run
export function find(n: Node, key: string): Node | undefined {
  if (n.props?.key === key) return n
  for (const c of n.children || []) {
    if (typeof c === 'string') continue
    const found = find(c, key)
    if (found) return found
  }
  return undefined
}
export const must = (n: Node, key: string) => {
  const found = find(n, key)
  if (!found) throw new Error('nothing keyed ' + key)
  return found
}
// A part's texts, what is drawn hidden in it left out (shown only under the pointer: a queue's pause line)
export const texts = (n: Node | undefined): string[] => (!n ? [] : n.type === 'Text' ? [textOf(n)]
  : (n.children || []).flatMap((c) => (typeof c === 'string' || c.props?.display === 'none' ? [] : texts(c))))
export const said = (n: Node | undefined) => texts(n).join('')
export const isCard = (n: Node | undefined) => n?.props?.borderStyle === 'round'
// A card's edge as the old board named it: dim, or the colour it is drawn in
export const edgeOf = (n: Node | undefined) => (n?.props?.borderDimColor ? 'dim' : n?.props?.borderColor)
// A line's runs of text, each as [text, colour]
export const runs = (n: Node | undefined) => (n ? shownAll(n, 'Text') : []).map((t) => [said(t), t.props?.color])
// findAll, what is drawn hidden left out (shown only under the pointer)
export const shownAll = (n: Node, type: string): Node[] => [...(n.type === type ? [n] : []),
  ...(n.children || []).filter((c): c is Node => typeof c !== 'string' && c.props?.display !== 'none').flatMap((c) => shownAll(c, type))]
export function findAll(n: Node, type: string): Node[] {
  const kids = (n.children || []).filter((c): c is Node => typeof c !== 'string')
  return [...(n.type === type ? [n] : []), ...kids.flatMap((c) => findAll(c, type))]
}
// The labels of a line's buttons: the line keeps their room, its block draws them over its hit layer
export function labels(tree: Node, line: string) {
  const head = must(tree, line)
  const rooms = (line.startsWith('group-') ? inFlow(head).filter((r) => r.props?.label !== undefined) : inFlow(head).slice(1)).map((r) => String(r.props?.key))   // a lane's border keeps its buttons in its row
  const buttons = findAll(tree, 'Button')
  return rooms.map((key) => String(buttons.find((b) => b.props?.key === key)?.props?.label))
}
// A runner's line in the NOW card ("now-runner", "now-bugs", "now-tools", "now-others"), its blanks run together:
// "● bug runner building ≈ 9 %"; "" when it has none
export const nowSaid = (tree: Node, key: string) => said(find(tree, key)).trim().replace(/ +/g, ' ')
// A block's own children on the board (cards, lines, columns, rows), its hit layers left out
export const blocks = (n: Node) => inFlow(n)
export const keyOf = (n: Node) => String(n.props?.key || '').replace(/^w-/, '')

// Nothing is wider than the room it is given: every element fits its parent, every line's text and buttons its width
export function fits(n: Node, room: number) {
  if (n.type !== 'Box') {
    expect([n.props?.key, natural(n)]).toEqual([n.props?.key, Math.min(natural(n), room)])
    return
  }
  const own = typeof n.props?.width === 'number' ? n.props.width : room
  expect([n.props?.key, own]).toEqual([n.props?.key, Math.min(own, room)])
  const inner = own - 2 * frame(n).x
  const kids = inFlow(n)
  if (!isRow(n)) return kids.forEach((k) => fits(k, inner))
  const gap = Number(n.props?.columnGap || 0) * Math.max(0, kids.length - 1)
  const used = kids.reduce((w, k) => w + natural(k), 0) + gap
  expect([n.props?.key, used]).toEqual([n.props?.key, Math.min(used, inner)])
  kids.forEach((k) => fits(k, natural(k)))
}
