// The suite log of a release in its own pane: its name and file, Close; what failed first (each failed test or check
// in red, its first error lines under it), then the whole log, a line each, cut at the pane's width (the pane scrolls
// it). While it is read, one line; with no log, why
import type { SuiteLog as Log } from '../model.ts'
import { cut, plural } from '../text.ts'
import { drawing } from '../ui/context.ts'
import { Gap, Line } from '../ui/Line.tsx'

type SuiteLogProps = { log: Log | null; tag: string; width: number; onClose: () => void }

const tone = (l: string) => (/^(FAIL|ERROR)\b|^SOME CHECKS FAILED|FAILED \(/.test(l) ? 'error' as const
  : /^(ALL CHECKS PASSED|ok\b)/.test(l) ? 'success' as const : /^== /.test(l) ? undefined : 'inactive' as const)

export function SuiteLog({ log, tag, width, onClose }: SuiteLogProps) {
  const { Box, Text } = drawing().el
  const head = <Line key="sl-h" width={width} segs={[{ t: 'SUITE LOG', d: true, b: true }, { t: '  ' + tag, b: true }]}
    right={log?.path ? [{ t: log.path, c: 'inactive' }] : undefined} buttons={[{ key: 'sl-close', label: 'Close', onPress: onClose }]} />
  if (!log || log.missing) {
    return <Box key="suite" flexDirection="column" width={width}>{head}
      <Line key="sl-none" width={width} segs={[{ t: log ? log.missing : 'Reading the suite log…', c: log ? 'warning' : 'inactive' }]} /></Box>
  }
  const n = log.log.length + log.cut
  return (
    <Box key="suite" flexDirection="column" width={width}>
      {head}
      <Gap key="sl-g1" />
      <Line key="sl-f" width={width} segs={[{ t: 'WHAT FAILED FIRST', d: true, b: true }, { t: '  ' + (log.failed.length || 'nothing named'), c: 'error' }]} />
      {log.failed.flatMap((f, i) => [
        <Line key={'sl-f' + i} width={width} segs={[{ t: '✕ ', c: 'error', b: true }, { t: f.name, c: 'error', b: true }]} />,
        ...f.lines.map((l, k) => <Line key={'sl-f' + i + '-' + k} width={width} segs={[{ t: '    ' + l, c: 'inactive' }]} />),
      ])}
      <Gap key="sl-g2" />
      <Line key="sl-w" width={width} segs={[{ t: 'THE WHOLE LOG', d: true, b: true }, { t: '  ' + plural(n, 'line'), c: 'inactive' },
        ...(log.cut ? [{ t: ' · the first ' + log.cut + ' left out', c: 'inactive' as const }] : [])]} />
      {log.log.map((l, i) => <Text key={'sl-' + i} wrap="truncate-end" color={tone(l)} bold={/^== /.test(l) || undefined}>{cut(l, width) || ' '}</Text>)}
    </Box>
  )
}
