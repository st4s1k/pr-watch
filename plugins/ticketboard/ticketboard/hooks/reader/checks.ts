// The checks a story declares in WORK.md (ABC-4766-pricing, 2026-10-13: "the last step of a story often happens outside
// Jira and GitHub. A DevOps hand edit, a schema registry delete, a topic purge. Today every session writes its own
// poller for that, and the poller dies with the session"). A line, a bullet or not, anywhere in WORK.md:
//   Check: AC 5 waits on 404 from https://registry.example/a, https://registry.example/b
// and the URLs may go on in the lines right under it that hold nothing else (a bullet, backticks, commas). Pure.
import type { UrlCheck } from '../model.ts'

const LINE = /^[ \t]*(?:[-*][ \t]+(?:\[[ xX]\][ \t]+)?)?Check:[ \t]*(.*?)[ \t]+waits on[ \t]+(\d{3})[ \t]+from\b(.*)$/i
const URL = /https?:\/\/[^\s,;<>`'"()]+/g
const onlyUrls = (line: string) => /https?:\/\//.test(line) && !line.replace(URL, '').replace(/[-*\s,;`]/g, '')

export function checksOf(text: string | null): UrlCheck[] {
  const lines = (text || '').split(/\r?\n/)
  const found: UrlCheck[] = []
  lines.forEach((line, i) => {
    const m = LINE.exec(line)
    if (!m) return
    const urls = [...m[3]!.matchAll(URL)].map((u) => u[0])
    for (let j = i + 1; j < lines.length && onlyUrls(lines[j]!); j++) urls.push(...[...lines[j]!.matchAll(URL)].map((u) => u[0]))
    if (urls.length) found.push({ what: m[1]!.replace(/[*_`]/g, '').trim() || 'WORK.md', want: m[2]!, urls: [...new Set(urls)] })
  })
  return found
}
