// The tickets folder: where each ticket's Jira export sits, which story folder it belongs to, and what an export says.
// One listing of the whole folder per read (Facts.files), walked top-down: a folder's own files first,
// then its sub-folders by name, dot folders left out.
import type { Facts } from './facts.ts'
import { basename, dirname, isKey } from './words.ts'

export type Xml = { key: string; summary: string; type: string; parent: string; status: string; subtasks: string[]; updated: string }

// The tickets folder as folder → its file names, and its folders in walk order
export type Tickets = { root: string; files: Map<string, string[]>; order: string[] }

export async function readTickets(facts: Facts, root: string): Promise<Tickets> {
  const files = new Map<string, string[]>()
  for (const path of await facts.files(root)) {
    const dir = dirname(path)
    files.set(dir, [...(files.get(dir) || []), basename(path)])
    for (let d = dirname(dir); d.startsWith(root) && d.length > root.length && !files.has(d); d = dirname(d)) files.set(d, [])
  }
  if (!files.has(root)) files.set(root, [])
  // walk order: a folder, then its sub-folders by name, each the same way
  const kids = new Map<string, string[]>()
  for (const dir of files.keys()) if (dir !== root) kids.set(dirname(dir), [...(kids.get(dirname(dir)) || []), dir])
  const order: string[] = []
  const walk = (dir: string) => {
    order.push(dir)
    for (const k of (kids.get(dir) || []).sort((a, b) => (basename(a) < basename(b) ? -1 : 1))) walk(k)
  }
  walk(root)
  return { root, files, order }
}

export const has = (t: Tickets, dir: string, name: string) => (t.files.get(dir) || []).includes(name)

// The folder holding <key>.xml, the first in walk order
export const findXml = (t: Tickets, key: string) => t.order.find((d) => has(t, d, key + '.xml')) || null

// The story folder for a story or subtask key: the XML's folder, or the nearest one above it with a WORK.md
export function storyFolder(t: Tickets, key: string): string | null {
  const where = findXml(t, key)
  if (!where) return null
  for (let d = where; d.startsWith(t.root) && d !== t.root; d = dirname(d)) if (has(t, d, 'WORK.md')) return d
  return where
}

// Every ticket export: {key: the story folder it belongs to}, as storyFolder finds it
export function storyIndex(t: Tickets): Map<string, string> {
  const out = new Map<string, string>()
  for (const dir of t.order) {
    for (const f of t.files.get(dir) || []) {
      const key = f.slice(0, -4)
      if (!f.endsWith('.xml') || !isKey(key) || out.has(key)) continue
      let d = dir
      while (d.startsWith(t.root) && d !== t.root && !has(t, d, 'WORK.md')) d = dirname(d)
      out.set(key, d.startsWith(t.root) && d !== t.root ? d : dir)
    }
  }
  return out
}

const ENTITIES: Record<string, string> = { amp: '&', lt: '<', gt: '>', quot: '"', apos: "'" }
const unescape = (s: string) => s.replace(/&(#x[0-9a-f]+|#\d+|\w+);/gi, (m, e: string) => (e[0] === '#'
  ? String.fromCodePoint(e[1]?.toLowerCase() === 'x' ? Number.parseInt(e.slice(2), 16) : Number.parseInt(e.slice(1), 10)) : ENTITIES[e] ?? m))

// What a Jira XML export says of its ticket: the first <item>'s own fields. No XML parser in a mod: the export's
// fields are flat, and the description and comments inside it are escaped, so a tag is found by its name.
export function readXml(text: string | null): Xml | null {
  const at = text ? text.indexOf('<item>') : -1
  if (!text || at < 0) return null
  const item = text.slice(at, text.indexOf('</item>', at) + 1 || undefined)
  const tag = (name: string) => {
    const m = new RegExp('<' + name + '(?:\\s[^>]*)?>([\\s\\S]*?)</' + name + '>').exec(item)
    return m ? unescape(m[1]!).trim() : ''
  }
  const subs = /<subtasks>([\s\S]*?)<\/subtasks>/.exec(item)
  return {
    key: tag('key'), summary: tag('summary'), type: tag('type'), parent: tag('parent'), status: tag('status'),
    subtasks: subs ? [...subs[1]!.matchAll(/<subtask(?:\s[^>]*)?>([\s\S]*?)<\/subtask>/g)].map((m) => unescape(m[1]!).trim()) : [],
    updated: tag('updated'),
  }
}
