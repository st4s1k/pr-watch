// Where the board runs: ~/Workspace/pr-watch, ~/Workspace/pr-watch-tools and any folder under them (pr-watch/bin,
// pr-watch-tools/runner), so a session whose folder drifted into one still has /devboard (seen 2026-10-10; the
// maintainer, 2026-10-13: "I think your picks are reasonable"). A sibling with the same start stays out:
// pr-watch-dev, pr-watch-bugs and pr-watch-tools.wt are build folders.
const PLACES = ['/Workspace/pr-watch', '/Workspace/pr-watch-tools']

export function isPlace(home: string, cwd: string) {
  const folder = cwd.replace(/\/+$/, '')                    // a trailing / changes nothing
  return !!home && PLACES.some((p) => folder === home + p || folder.startsWith(home + p + '/'))
}
