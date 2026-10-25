// state/api-credit.json for the SETTINGS card's API credit line (runner/ts/apicredit.ts writes it): each part checked,
// none when the file is missing
import type { ApiCredit } from '../model.ts'
import { hm, iso } from './clock.ts'
import { asRecord, readJson, type Io } from './io.ts'

const num = (v: unknown, or: number) => (typeof v === 'number' && Number.isFinite(v) && v >= 0 ? v : or)

export async function readCredit(io: Io, path: string): Promise<ApiCredit | undefined> {
  const json = await readJson(io, path)
  if (json === undefined) return undefined
  const o = asRecord(json)
  const at = iso(o.used_up_at)
  const list: unknown[] = Array.isArray(o.sessions) ? o.sessions : []
  const sessions = list.flatMap((e) => {
    const s = asRecord(e)
    const when = iso(s.at)
    return when && typeof s.usd === 'number' && s.usd >= 0 ? [{ at: when.getTime(), usd: s.usd }] : []
  })
  return { spent: num(o.spent, 0), used_up: at ? hm(at) : '', sessions }
}
