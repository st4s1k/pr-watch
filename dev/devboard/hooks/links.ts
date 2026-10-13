// Where the board's links go, opened by the terminal on ⌘Click (the maintainer, 2026-10-09, after a link test in
// Ghostty, IntelliJ's terminal and Terminal.app: "ok" to links): a release's GitHub page and a commit's, from
// pr-watch's origin; a queue item's spec, a file on this Mac. An error record brings its own link. Pure, no $.

// A repo's web address from its origin: git@host:owner/repo.git, ssh://git@host/owner/repo and
// https://host/owner/repo.git all give https://host/owner/repo; '' for anything else
export function webOf(origin: string) {
  const url = origin.trim().replace(/\/$/, '').replace(/\.git$/, '')
  const m = /^[\w.-]+@([\w.-]+):(?!\/)(.+)$/.exec(url)                          // git@host:owner/repo
    || /^(?:ssh|https?|git):\/\/(?:[^@/]+@)?([\w.-]+)(?::\d+)?\/(.+)$/.exec(url)   // ssh://, https://, git://
  return m && /^[^/\s]+\/[^/\s]+$/.test(m[2]!) ? 'https://' + m[1] + '/' + m[2] : ''
}

// A release's page ("v1.72.3"); none without the repo's address
export const releaseLink = (web: string | null | undefined, tag: string) =>
  (web && tag ? web + '/releases/tag/' + encodeURIComponent(tag) : undefined)

// A commit's page, by its hash, short or full
export const commitLink = (web: string | null | undefined, sha: string) =>
  (web && /^[0-9a-f]{4,40}$/.test(sha) ? web + '/commit/' + sha : undefined)

// A file on this Mac, by its full path
export const fileLink = (path: string | null | undefined) =>
  (path && path.startsWith('/') ? 'file://' + path.split('/').map(encodeURIComponent).join('/') : undefined)

// A web page as given (an error record's link), only http or https
export const pageLink = (url: string | null | undefined) => (url && /^https?:\/\//.test(url) ? url : undefined)
