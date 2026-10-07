// A story's WORK.md as the ticket-workflow skill writes it (its section "What the ticket board reads" is the contract):
// the heading, the subtask table, the blocker, the build order, Done, In progress, Todo per subtask, Acceptance. Pure.
import { firstClause, keysIn, plain } from './words.ts'

export type Bullet = { text: string; box: boolean | null; more: string[]; full: string; loose?: boolean }
export type TodoBlock = { heading: string; items: Bullet[]; notes: string[]; base: string; text: string }
export type AcRow = { n: number; nfr: string; what: string; in: string; tests: [string, string][]; ignored: string; other: string }
export type Work = {
  key: string; code: string; title: string; kind: string
  table: Record<string, string>[]; sections: string[]
  blocker: { keys: string[]; why: Record<string, string>; said: Record<string, string> } | null
  order: string[]; covers: Record<string, number[]>; stack: string; done: Bullet[]
  progress: Record<string, string>; todo: Record<string, TodoBlock>; todoBlocks: Record<string, TodoBlock[]>
  acceptance: AcRow[]; acTotal: number
}

const lines = (text: string) => text.split(/\r?\n/)

// The `## ` sections in order: [heading, lines]; the lines before the first one are under ''
export function sections(text: string): [string, string[]][] {
  const out: [string, string[]][] = [['', []]]
  for (const line of lines(text)) {
    if (line.startsWith('## ')) out.push([line.slice(3).trim(), []])
    else out.at(-1)![1].push(line)
  }
  return out
}

export function section(secs: [string, string[]][], prefix: string): [string | null, string[]] {
  const found = secs.find(([name]) => name.toLowerCase().startsWith(prefix))
  return found ? found : [null, []]
}

// Top-level list items with their continuation lines
export function bullets(ls: string[]): Bullet[] {
  const items: Bullet[] = []
  for (const line of ls) {
    const m = /^- (\[( |x|X)\] )?(.*)$/.exec(line)
    if (m) items.push({ text: m[3]!, box: m[1] ? m[2]!.toLowerCase() === 'x' : null, more: [], full: '' })
    else if (items.length && (line.startsWith('  ') || line.startsWith('\t')) && line.trim()) items.at(-1)!.more.push(line.trim())
    else if (line.trim() && !line.startsWith('#')) items.push({ text: line.trim(), box: null, more: [], full: '', loose: true })
  }
  for (const it of items) it.full = [it.text, ...it.more.filter((m) => !m.startsWith('- '))].join(' ')
  return items
}

// `### ` blocks inside a section
export function subsections(ls: string[]): [string, string[]][] {
  const out: [string, string[]][] = []
  for (const line of ls) {
    if (line.startsWith('### ')) out.push([line.slice(4).trim(), []])
    else if (out.length) out.at(-1)![1].push(line)
  }
  return out
}

// The first markdown table whose header's first column starts with `first`: [{column: cell}]
export function table(ls: string[], first = 'subtask'): Record<string, string>[] {
  const rows: Record<string, string>[] = []
  let header: string[] | null = null
  for (const line of ls) {
    if (!line.startsWith('|')) {
      if (header && rows.length) break
      continue
    }
    const cells = line.trim().replace(/^\|+|\|+$/g, '').split('|').map((c) => c.trim())
    if (!header) {
      if (cells.length && cells[0]!.toLowerCase().startsWith(first)) header = cells.map((c) => c.toLowerCase())
      continue
    }
    if (/^[-: ]*$/.test(cells.join(''))) continue
    const row: Record<string, string> = {}
    header.forEach((h, i) => { if (i < cells.length) row[h] = cells[i]! })
    rows.push(row)
  }
  return rows
}

// Every AC a line names: "AC 1–6", "AC 1+6", "ACs 2, 3", "AC 1–4, 7"
export function acMentions(text: string): number[] {
  const out = new Set<number>()
  for (const m of text.matchAll(/\bACs?\s+(\d+(?:\s*(?:[–-]|\+|,|and|&)\s*\d+)*)/g)) {
    for (const part of m[1]!.split(/\s*(?:\+|,|and|&)\s*/)) {
      const r = /^(\d+)\s*[–-]\s*(\d+)/.exec(part)
      if (r) for (let n = Number(r[1]); n <= Number(r[2]); n++) out.add(n)
      else if (/^\d+$/.test(part.trim())) out.add(Number(part))
    }
  }
  return [...out].sort((a, b) => a - b)
}

// The ACs an AC item covers: the one before its colon ("AC 2: ..."), else every AC it names
export function acNumbers(text: string): number[] {
  const one = /^AC (\d+)\s*(\([^)]*\))?\s*:/.exec(text)
  if (one) return [Number(one[1])]
  return [...new Set([...text.matchAll(/\bAC (\d+)\b/g)].map((m) => Number(m[1])))].sort((a, b) => a - b)
}

// "AC 1–4, 7"
export function ranges(ns: number[]): string {
  const sorted = [...new Set(ns)].sort((a, b) => a - b)
  const out: string[] = []
  for (let i = 0; i < sorted.length;) {
    let j = i
    while (j + 1 < sorted.length && sorted[j + 1] === sorted[j]! + 1) j += 1
    out.push(i === j ? String(sorted[i]) : `${sorted[i]}–${sorted[j]}`)
    i = j + 1
  }
  return 'AC ' + out.join(', ')
}

const trimChars = (s: string, chars: string) => {
  let a = 0
  let b = s.length
  while (a < b && chars.includes(s[a]!)) a += 1
  while (b > a && chars.includes(s[b - 1]!)) b -= 1
  return s.slice(a, b)
}

function blocker(secs: [string, string[]][]): Work['blocker'] {
  const [bname, blines] = section(secs, 'blocker')
  const why: Record<string, string> = {}
  const said: Record<string, string> = {}                     // the short reason (the row), and the blocker's own words
  if (bname && !/\bnone\b/i.test(bname)) {
    const rest = plain(bname.replace(/^blockers?\W*/i, ''))
    const first = bullets(blines).map((b) => plain(b.full))[0] || ''
    for (const k of keysIn(bname)) {
      why[k] = rest
      said[k] = first || rest
    }
    for (const b of bullets(blines)) {
      const k = /\b([A-Z][A-Z0-9]+-\d+)\b/.exec(b.text)
      if (k && k.index < 4) {                                   // the bullet is about that subtask
        if (!(k[1]! in said)) said[k[1]!] = plain(b.full)
        if (!(k[1]! in why)) why[k[1]!] = trimChars(firstClause(b.text.slice(k.index + k[0].length)), ' *:—-')
      }
    }
  }
  for (const [name] of subsections(section(secs, 'todo')[1])) {
    const k = keysIn(name)[0]
    const on = /\(blocked\s+(on [^)]+)\)/i.exec(name)
    if (k && on) why[k] = plain(on[1]!)
  }
  return Object.keys(why).length ? { keys: Object.keys(why).sort(), why, said } : null
}

export function parseWork(text: string): Work {
  const secs = sections(text)
  const head = secs[0]![1]
  const h1 = head.find((l) => l.startsWith('# ')) || '# '
  const m = /^#\s+([A-Z][A-Z0-9]+-\d+)\s*[—–-]\s*(?:([A-Z]+-\d+):\s*)?(.*)/.exec(h1)
  const at = head.indexOf(h1)
  const meta = at >= 0 ? head.slice(at + 1).find((l) => l.trim()) || '' : ''
  const order: string[] = []
  const covers: Record<string, number[]> = {}                 // the ACs a build-order line says it covers
  for (const line of section(secs, 'build order')[1]) {
    const k = /^\d+\.\s+\**([A-Z][A-Z0-9]+-\d+)/.exec(line)
    if (k) {
      order.push(k[1]!)
      covers[k[1]!] = acMentions(line)
    }
  }
  const progress: Record<string, string> = {}
  for (const b of bullets(section(secs, 'in progress')[1])) {
    const k = /^\**([A-Z][A-Z0-9]+-\d+)\**/.exec(b.text)
    if (k) progress[k[1]!] = [b.text, ...b.more].join(' ')
  }
  const todo: Record<string, TodoBlock> = {}
  const todoBlocks: Record<string, TodoBlock[]> = {}          // every block of a key: one per repo when it has several
  for (const [name, ls] of subsections(section(secs, 'todo')[1])) {
    const k = keysIn(name)[0]
    if (!k) continue
    const base = /from\s+`?([\w/.-]+)`?/.exec(name)
    const all = bullets(ls)
    const block = { heading: name, items: all.filter((b) => b.box !== null), notes: all.filter((b) => b.box === null).map((b) => b.full),
      base: base ? base[1]! : '', text: ls.join('\n') }
    if (!(k in todo)) todo[k] = block
    ;(todoBlocks[k] ||= []).push(block)
  }
  const acceptance: AcRow[] = []
  for (const r of table(section(secs, 'acceptance')[1], 'ac')) {
    const cell = plain(r['ac'] || '')
    const n = /\d+/.exec(cell)
    const nfr = /^NFR\b\s*(.*)/i.exec(cell)
    if (!n && !nfr) continue
    const proven = r['proven by'] || ''
    acceptance.push({
      n: nfr ? 0 : Number(n![0]), nfr: nfr ? nfr[1]!.trim() || 'NFR' : '', what: plain(r['what'] || ''), in: keysIn(r['in'] || '')[0] || '',
      tests: [...proven.matchAll(/`([\w.$]+)#(\w+)`/g)].map((t) => [t[1]!, t[2]!]),
      ignored: /^\W*ignored/i.test(proven) ? plain(proven) : '',
      other: ['', '—', '-'].includes(plain(proven)) ? '' : plain(proven),
    })
  }
  const acs = new Set([...[...text.matchAll(/\bAC (\d+)\b/g)].map((x) => Number(x[1])), ...acMentions(text)])
  return {
    key: m ? m[1]! : '', code: m ? m[2] || '' : '', title: m ? plain(m[3]!) : '',
    kind: meta.includes('·') ? plain(meta.split('·')[0]!).toLowerCase() : '',
    table: table(head), sections: secs.slice(1).map(([n]) => n), blocker: blocker(secs),
    order, covers, stack: section(secs, 'stack')[1].join('\n'),
    done: bullets(section(secs, 'done')[1]).filter((b) => b.box !== null),
    progress, todo, todoBlocks, acceptance, acTotal: acs.size ? Math.max(...acs) : 0,
  }
}
