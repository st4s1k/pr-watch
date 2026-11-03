// Which story this session is on: the key it was given, else the checked-out branch's, else the newest local branch's
// with a story folder; and that folder's WORK.md, exports, story and subtask keys. Also the probe at session start
// (is this a service repo, and on which story) and the repos beside this one that carry a subtask's key.
import type { Facts } from './facts.ts'
import { readTickets, readXml, storyFolder, type Tickets, type Xml } from './tickets.ts'
import { parseWork, type Work } from './work.ts'
import { basename, join, keyOf, keysIn } from './words.ts'

export type Located = {
  ok: true; root: string; service: string; head: string; pinned: boolean; folder: string; used: string; tickets: Tickets
  workPath: string; workText: string; work: Work | null; xmls: Map<string, Xml>; storyKey: string; sx: Partial<Xml>
  rows: Record<string, string>[]; order: string[]; subsKeys: string[]; away: boolean
  own: string                                  // the session's own repo: root, or the one it was read from when away
}
export type NotFound = { ok: false; why: string; service?: string; root?: string; head?: string; tickets?: Tickets; away?: boolean }

// A service repo: its name has a folder under the tickets folder
const isService = async (facts: Facts, ticketsRoot: string, name: string) => (await facts.list(join(ticketsRoot, name))) !== null

// Outside a service repo (the architecture repo, say): the repo of the story `key`, the one beside this one that its
// story folder's first folder names (tickets/<service>/…); else why there is none
async function storyRepo(facts: Facts, root: string, tickets: Tickets, key: string): Promise<{ repo: string } | { why: string }> {
  const here = basename(root)
  if (!key) return { why: here + ' has no tickets folder in ' + tickets.root + '. Type /ticketboard with a ticket key, such as ABC-123.' }
  const folder = storyFolder(tickets, key)
  if (!folder) return { why: key + ' has no story folder in ' + tickets.root + '. Save the export with the jira-ticket skill.' }
  const service = folder.slice(tickets.root.length + 1).split('/')[0]!
  const repo = await siblingRepo(facts, root, service)
  const top = repo && (await facts.root(repo))
  return top ? { repo: top } : { why: key + ' belongs to ' + service + ', and no repo of that name is beside ' + here + '.' }
}

export async function locate(facts: Facts, cwd: string, key: string, ticketsRoot: string): Promise<Located | NotFound> {
  let root = await facts.root(cwd)
  if (!root) return { ok: false, why: cwd + ' is not a git repository. Open the board in a service repo.' }
  const own: string = root
  const tickets = await readTickets(facts, ticketsRoot)
  const away = !(await isService(facts, ticketsRoot, basename(root)))
  if (away) {
    const found = await storyRepo(facts, root, tickets, key)
    if ('why' in found) return { ok: false, why: found.why, away }
    root = found.repo
  }
  const service = basename(root)
  const head = await facts.head(root)
  // A picked key holds until the next pick: sessions sharing one folder switch its branch, so a checkout may be
  // another session's
  const keys = key ? [key] : [...new Set([...keysIn(head), ...(await facts.local(root)).flatMap(keysIn)])]
  let folder: string | null = null
  let used = ''
  for (const k of keys) {
    folder = storyFolder(tickets, k)
    if (folder) {
      used = k
      break
    }
  }
  if (!folder) {
    return { ok: false, service, root, head, tickets, why: keys.length ? keys.slice(0, 3).join(', ') + (keys.length > 1 ? ' have' : ' has') + ' no story folder in ' + tickets.root + '. Save the export with the jira-ticket skill.'
      : 'This branch has no ticket key. Check out a ticket\'s branch, or type /ticketboard with a key.' }
  }
  const workPath = join(folder, 'WORK.md')
  const workText = (await facts.read(workPath)) || ''
  const work = workText ? parseWork(workText) : null
  const xmls = new Map<string, Xml>()
  for (const f of [...(tickets.files.get(folder) || [])].filter((n) => n.endsWith('.xml')).sort((a, b) => Number(a > b) - Number(a < b))) {
    const x = readXml(await facts.read(join(folder, f)))
    if (x && x.key) xmls.set(x.key, x)
  }
  const u = xmls.get(used)
  const storyKey = work?.key || [...xmls.values()].find((x) => x.subtasks.length)?.key ||
    (u && u.type.toLowerCase().startsWith('sub') ? u.parent : used)
  const sx: Partial<Xml> = xmls.get(storyKey) || {}
  const table = work?.table.length ? work.table : (sx.subtasks || []).map((k) => ({ subtask: k, title: xmls.get(k)?.summary || '' }))
  // A ticket with no subtasks (a task, a bug) is its own one subtask: its branch, PRs and ACs are that row's
  const rows = table.length ? table : [{ subtask: storyKey, title: '' }]
  const order = work?.order || []
  const listed = rows.map((r) => r['subtask'] || '')
  const subsKeys = [...order.filter((k) => listed.includes(k)), ...listed.filter((k) => !order.includes(k))]
  return { ok: true, root, service, head, pinned: Boolean(key), folder, used, tickets, workPath, workText, work, xmls, storyKey, sx, rows, order, subsKeys, away, own }
}

// At session start: the folder's repo, whether it is a service repo (away when not), and the story of its checked-out
// branch if it has one
export async function probe(facts: Facts, cwd: string, ticketsRoot: string) {
  const root = await facts.root(cwd)
  if (!root) return { service: null, key: null, away: false }
  const service = basename(root)
  if (!(await isService(facts, ticketsRoot, service))) return { service, key: null, away: true }
  const head = await facts.head(root)
  const tickets = await readTickets(facts, ticketsRoot)
  const headKeys = keysIn(head)
  for (const k of [...headKeys, ...(await facts.local(root)).flatMap(keysIn)]) {
    if (storyFolder(tickets, k)) return { service, key: headKeys.includes(k) ? k : null, branch: head, away: false }
  }
  return { service, key: null, branch: head, away: false }
}

// The repos beside this one with a branch carrying one of `keys`, by key
export async function foundIn(facts: Facts, root: string, keys: string[]): Promise<Map<string, string[]>> {
  const out = new Map<string, string[]>()
  for (const repo of await facts.siblings(root)) {
    if (repo === root) continue
    for (const k of new Set((await facts.keyBranches(repo, keys)).map((n) => keyOf(n, keys)))) out.set(k, [...(out.get(k) || []), repo])
  }
  return out
}

// A repo beside this one named `alias`, or ending in `-alias` (a platform repo next to a service repo)
export async function siblingRepo(facts: Facts, root: string, alias: string): Promise<string | null> {
  return (await facts.siblings(root)).find((p) => basename(p) === alias || basename(p).endsWith('-' + alias)) || null
}
