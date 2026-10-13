// A run of text, cut at its end, never wrapped; a run with an href is a link inside it, the same width (the terminal
// opens it on ⌘Click; one that draws no links shows the words plain)
import type { TextSeg } from '../text.ts'
import { drawing } from './context.ts'

export function Words({ seg }: { seg: TextSeg }) {
  const { Link, Text } = drawing().el
  return (
    <Text wrap="truncate-end" color={seg.c} backgroundColor={seg.bg} bold={seg.b || undefined} dimColor={seg.d || undefined}>
      {seg.href ? <Link href={seg.href}>{seg.t}</Link> : seg.t}
    </Text>
  )
}
