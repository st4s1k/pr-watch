// A run of text, cut at its end, never wrapped
import type { TextSeg } from '../text.ts'
import { drawing } from './context.ts'

export function Words({ seg }: { seg: TextSeg }) {
  const { Text } = drawing().el
  return (
    <Text wrap="truncate-end" color={seg.c} backgroundColor={seg.bg} bold={seg.b || undefined} dimColor={seg.d || undefined}>
      {seg.t}
    </Text>
  )
}
