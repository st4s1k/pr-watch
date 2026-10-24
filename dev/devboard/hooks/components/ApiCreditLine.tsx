// The API credit switch, one line at the foot of the SETTINGS card (the maintainer, 2026-10-24: "Add an API credit
// switch"): its name, the slim switch for every runner (the same as workflows and cloud), then the dollars spent. A press
// runs run-queue.sh api-credit on|off (switches.ts); it is shown at once
import type { BoardData } from '../model.ts'
import { creditWords } from '../apicredit.ts'
import { drawing } from '../ui/context.ts'
import { Line } from '../ui/Line.tsx'
import { Words } from '../ui/Words.tsx'

const HEAD = 'API credit  '
const SWITCH = 5                                // "● on" or "○ off"
const GAP = '  '

export function ApiCreditLine({ data: d, width, onPress }: { data: BoardData; width: number; onPress: () => void }) {
  const { Box, Button } = drawing().el
  const on = !!d.api_credit
  const mark = on ? '● on' : '○ off'
  return <Box key="api-credit-line" flexDirection="row" width={width}>
    <Line key="api-credit-name" width={HEAD.length} segs={[{ t: HEAD, c: 'warning' }]} />
    <Box key="api-credit-col" width={SWITCH} flexShrink={0}>
      <Button key="api-credit" plain label={mark} onPress={onPress}><Words seg={{ t: mark, c: on ? 'success' : 'inactive' }} /></Button></Box>
    <Line key="api-credit-words" width={Math.max(1, width - HEAD.length - SWITCH)} segs={[{ t: GAP + creditWords(on, d.credit), d: true }]} />
  </Box>
}
