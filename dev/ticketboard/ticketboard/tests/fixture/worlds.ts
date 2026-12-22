// The worlds of boards.js, each put together from the base and what differs from it. As answer.rs `whole`, line for line:
// objects differ key by key, a key that went holds GONE; a list of the same length holds its changed items by their place
// under ITEMS; anything else stands whole. The keys come out sorted, as the program writes them
import type { Data, Jira } from '../../hooks/model.ts'
import RECORDED from './boards.js'

const GONE = '<gone>'
const ITEMS = '<items>'

type Answers = { probe: Record<string, unknown>; board: Data; jira: Jira; moves?: string[] | null }
type Fields = Record<string, unknown>
const isFields = (v: unknown): v is Fields => typeof v === 'object' && v !== null && !Array.isArray(v)

function whole(base: unknown, apart: unknown): unknown {
  if (!isFields(apart)) return apart
  if (Array.isArray(base) && ITEMS in apart) {
    const items = apart[ITEMS] as Fields
    return base.map((b, at) => at in items ? whole(b, items[at]) : b)
  }
  if (!isFields(base)) return apart
  const found = { ...base }
  for (const [name, v] of Object.entries(apart)) {
    if (v === GONE) delete found[name]
    else found[name] = name in base ? whole(base[name], v) : v
  }
  return Object.fromEntries(Object.entries(found).sort(([a], [b]) => (a < b ? -1 : 1)))
}

const BOARDS = Object.fromEntries(
  Object.entries(RECORDED.worlds).map(([name, apart]) => [name, whole(RECORDED.base, apart)]),
) as Record<string, Answers>
export default BOARDS
