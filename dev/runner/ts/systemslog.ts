// What a failed system's job log says, for the queue.log line (the check of the three systems, systems.ts): the failed
// step's name, the first `error` line without "error: ", and the file and line of the `-->` line that follows it. No
// `error` line: the `##[error]` line. Pure.
const STAMP = /^\S+Z\s+/                            // the time gh puts before each log line

export type Step = { name: string; conclusion: string }

export function firstError(stepsOf: Step[], log: string): string {
  const step = stepsOf.find((s) => s.conclusion === 'failure')?.name
  const lines = log.split('\n').map((l) => l.replace(STAMP, '').trimEnd())
  const at = lines.findIndex((l) => l.startsWith('error'))
  let what = ''
  if (at >= 0) {
    what = lines[at]!.replace(/^error(\[\w+\])?:\s*/, '')
    const place = lines.slice(at + 1, at + 6).find((l) => l.trimStart().startsWith('-->'))
    const file = place?.replace(/^\s*-->\s*/, '').replace(/(:\d+):\d+$/, '$1')   // drop the column
    if (file) what += `, ${file}`
  } else {
    what = lines.find((l) => l.startsWith('##[error]'))?.slice('##[error]'.length) ?? ''
  }
  return [step, what].filter(Boolean).join(': ')
}
