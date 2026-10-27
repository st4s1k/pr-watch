// The hit layer over the Usage card's week chart (components/WeekChart.tsx), a Client in the chart's own box, as rowhit.tsx
// is a card's: the pointer on a day's columns posts { dayAt: <the day's first hour, ms> } (the chart then lights that
// day and shows its numbers), away { dayAt: -1 }; a click on a day posts { dayPick: <ms> } (the Day view opens on it,
// input.ts), a click elsewhere on the chart { down: true, y }; each key { key }. `days`: the columns of each day offered
// and its first hour. Draws nothing: the chart shows through.
import type { ClientPointerEvent, ClientSurface } from 'claude-code'

export type HitDay = { left: number; right: number; start: number }
type Props = { days: HitDay[]; hover?: number }

export default function DayHit(props: Partial<Props> | null, surface: ClientSurface<object>) {
  const { Box } = surface.elements
  const dayAt = (x: number) => props?.days?.find((d) => x >= d.left && x < d.right)
  const show = (start: number) => {
    if ((props?.hover ?? -1) !== start) surface.post({ dayAt: start })
  }
  surface.onPointer((e: ClientPointerEvent) => {
    if (e.type === 'down') {
      if (e.button && e.button !== 'left') return
      const day = dayAt(e.x)
      return day ? surface.post({ dayPick: day.start }) : surface.post({ down: true, y: e.y })
    }
    if (e.type === 'leave') return show(-1)
    if (e.type === 'move' || e.type === 'enter') show(dayAt(e.x)?.start ?? -1)
  })
  surface.onKey((k) => surface.post({ key: k.key }))
  return <Box width={surface.columns || 1} height={surface.rows || 1} />
}
