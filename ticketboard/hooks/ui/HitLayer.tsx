// A hit layer over its parent, the whole of it: a Client (hit.tsx) that draws nothing and tells scroll.ts of a click and
// of the keys after it, by its key `hit-<key>`, as devboard's do
import { drawing } from './context.ts'

export function HitLayer({ key }: { key: string }) {
  const { Box, Client } = drawing().el
  return (
    <Box key={'hl-' + key} position="absolute" top={0} left={0} right={0} bottom={0}>
      <Client key={'hit-' + key} module="../hit.tsx" width="100%" height="100%" />
    </Box>
  )
}
