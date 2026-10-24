// The API credit line at the foot of the SETTINGS card (the maintainer, 2026-10-24): the switch's words after its name.
// Pure; reader/apicredit.ts reads state/api-credit.json, switches.ts runs the switch (run-queue.sh api-credit on|off).
import type { ApiCredit } from './model.ts'

const MONTHS = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec']
const dollars = (n: number) => '$' + (Number.isInteger(n) ? String(n) : n.toFixed(2))

// "2026-11-25" as "Nov 25"
export function dayOf(iso: string) {
  const m = /^\d{4}-(\d{2})-(\d{2})$/.exec(iso)
  return m && MONTHS[Number(m[1]) - 1] ? `${MONTHS[Number(m[1]) - 1]} ${Number(m[2])}` : iso
}

// What the line says after the switch: on, the dollars; off, why or nothing to say
export function creditWords(on: boolean, c: ApiCredit | undefined) {
  if (on) {
    const spent = `$${(c?.spent ?? 0).toFixed(2)} spent of ${dollars(c?.limit ?? 200)}`
    return `${spent} · ends ${dayOf(c?.ends ?? '2026-11-25')} · then the subscription`
  }
  return c?.used_up ? `used up at ${c.used_up}: back on the subscription` : 'on the subscription'
}
