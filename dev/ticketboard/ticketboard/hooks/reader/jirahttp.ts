// Jira over HTTP, for the reader's Facts (real.ts): the login from the credentials file and the pr-watch config, every
// answer cached 2 minutes in the temp folder, shared by every session; the issues with their links, and a ticket's
// changes and comments.
import { JiraError, type Facts, type JiraEvent, type JiraIssue } from './facts.ts'
import { adfFirstLine } from './jira.ts'
import type { Io } from './real.ts'
import { join } from './words.ts'

const JIRA_CACHE_S = 120
const NO_CREDENTIALS = 'No Jira credentials. Put JIRA_EMAIL and JIRA_TOKEN in ~/.config/jira/credentials.'

export type Cached = <T>(name: string, maxS: number, ask: () => Promise<T | null>) => Promise<T | null>

export function jiraFacts(io: Io, cached: Cached, config: (key: string) => Promise<string>, home: () => Promise<string>):
  Pick<Facts, 'jiraSite' | 'jiraIssues' | 'jiraEvents' | 'jiraProbe'> {
  let login: Promise<[string, string]> | null = null
  const jiraLogin = () => (login ||= (async (): Promise<[string, string]> => {
    const path = (await io.vars()).JIRA_CREDENTIALS || join(await home(), '.config/jira/credentials')
    const text = await io.read(path)
    if (text === null) throw new JiraError(NO_CREDENTIALS)
    const values: Record<string, string> = {}
    for (const line of text.split(/\r?\n/)) {
      if (!line.includes('=') || line.trimStart().startsWith('#')) continue
      const [k, ...v] = line.trim().split('=')
      values[k!] = v.join('=').trim().replace(/^["']|["']$/g, '')
    }
    const site = ((await config('jira_site')) || values['JIRA_SITE'] || '').replace(/\/+$/, '')
    if (!site || !values['JIRA_EMAIL'] || !values['JIRA_TOKEN']) throw new JiraError(NO_CREDENTIALS)
    return [site, 'Basic ' + btoa(values['JIRA_EMAIL'] + ':' + values['JIRA_TOKEN'])]
  })())
  const ask = async <T>(path: string, params: Record<string, string | number>): Promise<T> => {
    const [site, auth] = await jiraLogin()
    const query = new URLSearchParams(Object.entries(params).map(([k, v]) => [k, String(v)])).toString()
    try {
      const r = await io.fetch(site + path + (query ? '?' + query : ''), { Authorization: auth, Accept: 'application/json' })
      if (r.status >= 400) throw new Error('HTTP ' + r.status)
      return JSON.parse(r.text) as T
    } catch (failure) {
      throw new JiraError('Jira did not answer (' + String(failure instanceof Error ? failure.message : failure).slice(0, 100) + '). The board asks again in 2 minutes.')
    }
  }
  const jira = async <T>(path: string, params: Record<string, string | number>): Promise<T> => {
    const value = await cached<T>(JSON.stringify(['jira', path, Object.entries(params).sort(([a], [b]) => Number(a > b) - Number(a < b))]), JIRA_CACHE_S, () => ask<T>(path, params))
    if (value === null) throw new JiraError('Jira did not answer. The board asks again in 2 minutes.')
    return value
  }
  const me = () => jira<{ accountId?: string }>('/rest/api/3/myself', {}).then((m) => m.accountId || '')
  return {
    jiraSite: async () => (await jiraLogin())[0],
    async jiraIssues(keys): Promise<JiraIssue[]> {
      if (!keys.length) return []
      const account = await me()
      const found = await jira<{ issues?: Record<string, any>[] }>('/rest/api/3/search/jql', {
        jql: 'key in (' + [...keys].sort((a, b) => Number(a > b) - Number(a < b)).join(',') + ')', fields: 'summary,issuetype,status,assignee,updated,issuelinks', maxResults: keys.length })
      return (found.issues || []).map((i) => {
        const f = i.fields || {}
        const links: string[] = []
        const how: Record<string, string> = {}
        for (const l of f.issuelinks || []) {
          const other = (l.outwardIssue || l.inwardIssue || {}).key
          if (!other) continue
          // Jira's own words, read from this issue: "implements", "is blocked by", "relates to"
          const words = (l.type || {})[l.outwardIssue ? 'outward' : 'inward'] || 'linked'
          links.push(other)
          if (!(other in how)) how[other] = words.replace(/^is\s+/, '')
        }
        return { key: i.key, summary: f.summary || '', type: f.issuetype?.name || '', status: f.status?.name || '',
          assignee: account && f.assignee?.accountId === account ? 'you' : f.assignee?.displayName || '', updated: f.updated || '', links, how }
      })
    },
    // The change probe (jira.ts): one search, only `updated`, asked every time, never read from the cache or written to it
    async jiraProbe(keys, parent) {
      const found = await ask<{ issues?: { key: string; fields?: { updated?: string } }[] }>('/rest/api/3/search/jql', {
        jql: `key in (${keys.join(',')}) OR parent = ${parent}`, fields: 'updated', maxResults: 100 })
      return Object.fromEntries((found.issues || []).map((i) => [i.key, i.fields?.updated || '']))
    },
    async jiraEvents(key): Promise<JiraEvent[]> {
      const account = await me()
      const site = (await jiraLogin())[0]
      const who = (a: { accountId?: string; displayName?: string } | null) => (a?.accountId === account ? 'you' : a?.displayName || '?')
      const events: JiraEvent[] = []
      for (let start = 0; ;) {
        const page = await jira<{ values?: Record<string, any>[]; isLast?: boolean }>(`/rest/api/3/issue/${key}/changelog`, { startAt: start, maxResults: 100 })
        for (const h of page.values || []) {
          for (const item of h.items || []) {
            const to = item.field === 'assignee' && account && item.to === account ? 'you' : item.toString || ''
            events.push({ at: h.created || '', who: who(h.author), kind: 'change', field: item.field || '', from: item.fromString || '', to, url: site + '/browse/' + key })
          }
        }
        if (page.isLast ?? true) break
        if (!(page.values || []).length) break
        start += page.values!.length
      }
      const comments = await jira<{ comments?: Record<string, any>[] }>(`/rest/api/3/issue/${key}/comment`, { orderBy: '-created', maxResults: 30 })
      for (const c of comments.comments || []) {
        events.push({ at: c.updated || c.created || '', who: who(c.author), kind: 'comment', what: adfFirstLine(c.body),
          url: `${site}/browse/${key}?focusedCommentId=${c.id || ''}` })
      }
      return events.sort((a, b) => (a.at < b.at ? -1 : a.at > b.at ? 1 : 0))
    },
  }
}
