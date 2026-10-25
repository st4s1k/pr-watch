// The two master switches, a line each at the foot of the SETTINGS card (the maintainer, 2026-10-25: "Global is a master
// gate", "Separate switches"; before, 2026-10-24: "Add an API credit switch"): the name, the slim switch for every runner
// (the same as workflows), then the words (apicredit.ts). Off, no runner uses that source. A press runs run-queue.sh
// api-credit|cloud on|off (switches.ts); it is shown at once
import type { BoardData } from '../model.ts'
import { cloudSegs, creditSegs } from '../apicredit.ts'
import { pad, type TextSeg } from '../text.ts'
import { drawing } from '../ui/context.ts'
import { Line } from '../ui/Line.tsx'
import { Words } from '../ui/Words.tsx'

const HEAD = 13                                 // the name's column, "API credit" and blanks
const SWITCH = 5                                // "● on" or "○ off"
const GAP = 2

type Master = { name: string; key: string; line: string; on: boolean; segs: TextSeg[]; onPress: () => void }

function MasterLine({ m, width }: { m: Master; width: number }) {
  const { Box, Button } = drawing().el
  const mark = m.on ? '● on' : '○ off'
  return <Box key={m.line} flexDirection="row" width={width}>
    <Line key={m.key + '-name'} width={HEAD} segs={[{ t: pad(m.name, HEAD), c: 'warning' }]} />
    <Box key={m.key + '-col'} width={SWITCH} flexShrink={0}>
      <Button key={m.key} plain label={mark} onPress={m.onPress}><Words seg={{ t: mark, c: m.on ? 'success' : 'inactive' }} /></Button></Box>
    <Line key={m.key + '-words'} width={Math.max(1, width - HEAD - SWITCH)} segs={[{ t: ' '.repeat(GAP) }, ...m.segs]} />
  </Box>
}

export function MasterLines({ data: d, width, onCredit, onCloud }: { data: BoardData; width: number; onCredit: () => void; onCloud: () => void }) {
  const { Box } = drawing().el
  const api = !!d.api_credit
  return <Box key="master-lines" flexDirection="column" width={width}>
    <MasterLine width={width} m={{ name: 'API credit', key: 'api-credit', line: 'api-credit-line', on: api, segs: creditSegs(api, d.credit), onPress: onCredit }} />
    <MasterLine width={width} m={{ name: 'cloud', key: 'cloud-master', line: 'cloud-master-line', on: !!d.cloud_on, segs: cloudSegs(), onPress: onCloud }} />
  </Box>
}
