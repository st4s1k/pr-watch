// A fold's build says it finished part N (run-queue.sh part-built <N> <words>): one line in the runner log, which the board's In
// flight row shows as "part N of M". The fold is the item the lane started last (its start: line; the lines come from the kept days too, oldest first).
export interface PartBuiltWorld {
  lines(): string[]                                   // this lane's own queue.log lines
  parts(title: string): number                        // the fold's part files (0: the lane has no such item)
  say(line: string): void
  warn(line: string): void                            // why nothing was said (stderr)
}

const WHILE = / \(while the item before is tested\)$/

// The exit code: 0 said, 1 when there is no fold, N is out of range or no words came
export function partBuilt(w: PartBuiltWorld, n: string, words: string): number {
  const start = w.lines().filter((l) => l.includes(' start: ')).pop()
  const no = (why: string) => { w.warn(`part-built: ${why}`); return 1 }
  if (!start) return no('this lane started no item')
  const title = start.slice(start.indexOf(' start: ') + ' start: '.length).replace(WHILE, '').trim()
  const total = w.parts(title)
  if (total < 2) return no(`${title} is no fold`)
  const part = /^\d+$/.test(n) ? Number(n) : 0
  if (part < 1 || part > total) return no(`part ${n} is not 1..${total}`)
  if (!words.trim()) return no('no words')
  w.say(`  part ${part} of ${total} built: ${words.trim()}`)
  return 0
}
