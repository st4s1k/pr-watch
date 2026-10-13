// A queue item's spec, for the board's link to it: the specs/<name>.md its own text names after "Spec:", in the tools'
// folder (PR Watch's items keep their specs there too: its WORK.md's intro), when the file is there. The maintainer
// ⌘Clicks the item's title to open it.
import type { Io } from './io.ts'
import { itemText } from './parts.ts'

const SPEC = /\bSpecs?:\s+(specs\/[\w.-]+\.md)\b/

// The spec's full path; '' when the item's text names none
export function specOf(root: string, text: string, item: string) {
  const name = SPEC.exec(itemText(text, item))?.[1]
  return name ? root + '/' + name : ''
}

// The item with its spec, when it names one (and the folder is known)
export const withSpec = <T extends { title: string }>(root: string, text: string, item: T) => {
  const spec = root ? specOf(root, text, item.title) : ''
  return spec ? { ...item, spec } : item
}

// The items, a spec named but not there taken off (no link that opens nothing)
export async function specsFound<T extends { spec?: string }>(io: Io, items: T[]): Promise<T[]> {
  const out: T[] = []
  for (const i of items) {
    if (!i.spec || (await io.stat(i.spec))?.kind === 'file') out.push(i)
    else {
      const { spec: _gone, ...rest } = i
      out.push(rest as T)
    }
  }
  return out
}
