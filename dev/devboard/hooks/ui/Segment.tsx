// One segment of a line: a run of text, something painted, or an element of its own (the gate's box)
import { isText, type Seg } from '../text.ts'
import { Painted } from './Painted.tsx'
import { Words } from './Words.tsx'

export function Segment({ seg }: { seg: Seg }) {
  if (isText(seg)) return <Words seg={seg} />
  if ('element' in seg) return seg.element
  return <Painted key={seg.key} draw={seg.draw} columns={seg.columns} />
}
