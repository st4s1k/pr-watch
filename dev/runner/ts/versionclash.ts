// A tools item's rebase on main whose only clash is the board's version line settles it itself (2026-10-14 and
// 2026-10-15: three items parked on that line alone, the item and a hand commit on main had both bumped it; the
// maintainer, 2026-10-15: "yes to all three", to "when the version is the only clash, the tools runner takes main's
// version and bumps it"): main's version, bumped as the item bumped its own (major, minor or patch), the rest of
// plugin.json merged as git would. A clash in any other line or file is given up, as before. Pure: the git it needs
// comes in as a ClashWorld, the real one in clashworld.mjs.

export const PLUGIN = 'devboard/.claude-plugin/plugin.json'   // from the tools root
export const SETTLES = 50                           // the version settled at most this often in one rebase (once per
                                                    // commit): more is a rebase that does not go on

const VERSION = /("version"\s*:\s*")([^"]*)(")/      // the file's first "version": the board's own
const SEMVER = /^(\d+)\.(\d+)\.(\d+)$/

export type ClashWorld = {
  rebaseOnMain(): string[] | null                   // the worktree's rebase on main begun: null when it finished; else
                                                    // the files in conflict, the rebase stopped there
  stages(path: string): [string, string, string]    // a file in conflict: its text before the item's commit, on
                                                    // main (with the item's commits so far), in the item's commit;
                                                    // '' for none
  merge(base: string, main: string, item: string): string | null   // the three merged as git would; null: they clash
  settle(path: string, text: string): string[] | null   // <path> written so, the rebase gone on: as rebaseOnMain
  giveUp(): void                                    // the stopped rebase given up
  say(line: string): void                           // a queue.log line
}

export const versionOf = (text: string) => VERSION.exec(text)?.[2] ?? ''
const withVersion = (text: string, version: string) => text.replace(VERSION, `$1${version}$3`)
const numbers = (version: string) => SEMVER.exec(version)?.slice(1).map(Number) ?? null

// Which part <to> bumps of <from>: 0 major, 1 minor, 2 patch; -1 when it bumps none or one is not x.y.z
export function bumpOf(from: string, to: string) {
  const [a, b] = [numbers(from), numbers(to)]
  if (!a || !b) return -1
  const part = a.findIndex((n, i) => n !== b[i])
  return part >= 0 && (b[part] ?? 0) > (a[part] ?? 0) ? part : -1
}

// <version> bumped at <part>, the parts after it back to 0 (1.42.0 at minor: 1.43.0)
export const bumped = (version: string, part: number) =>
  (numbers(version) ?? []).map((n, i) => (i < part ? n : i === part ? n + 1 : 0)).join('.')

// plugin.json settled: main's version bumped as the item bumped its own, the rest merged; null when a version is
// missing, the item did not bump it, or another line clashes
export function settleVersion(base: string, main: string, item: string, merge: ClashWorld['merge']) {
  const part = bumpOf(versionOf(base), versionOf(item))
  if (part < 0 || !numbers(versionOf(main))) return null
  const version = bumped(versionOf(main), part)
  const text = merge(withVersion(base, version), withVersion(main, version), withVersion(item, version))
  return text === null ? null : { text, version }
}

// The worktree rebased on main, a clash in the version line alone settled at each commit it stops at: null; else
// the files that clash, the rebase given up
export function rebaseSettled(w: ClashWorld): string[] | null {
  let clash = w.rebaseOnMain()
  for (let n = 0; clash; n++) {
    const versionOnly = clash.length === 1 && clash[0] === PLUGIN && n < SETTLES
    const [base, main, item] = versionOnly ? w.stages(PLUGIN) : ['', '', '']   // none: nothing to settle
    const settled = settleVersion(base, main, item, w.merge)
    if (!settled) {
      w.giveUp()
      return clash
    }
    w.say(`  only the board's version clashed with main: ${versionOf(main)} bumped to ${settled.version}, as the ` +
      'item bumped its own')
    clash = w.settle(PLUGIN, settled.text)
  }
  return null
}
