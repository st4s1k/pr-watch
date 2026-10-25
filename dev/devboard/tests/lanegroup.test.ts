// The lane box's top border (components/LaneGroup.tsx) in the real pane: the terminal's layout shrinks a row's children
// when their natural widths do not fit, so each part of the head row is fixed (flexShrink 0, or a width) and the widths
// add up to the lane's width, with and without buttons (the maintainer, 2026-10-25: the border drawn garbled at 78 columns).
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { LaneGroup } from '../hooks/components/LaneGroup.tsx'
import { buttonsWidth } from '../hooks/text.ts'
import { find, drawPart } from './kit.tsx'

const STATUS = [{ t: '● building · 4 waiting · 7 done · 0 parked' }]
const none = () => {}

test('every part of the lane box head row cannot shrink, and the parts add up to the lane width', () => {
  for (const width of [78, 120]) {
    for (const buttons of [[], [{ key: 'p', label: 'Pause', onPress: none }, { key: 'l', label: 'Log', onPress: none }]]) {
      const lane = drawPart(() => LaneGroup({ key: 'g', title: 'Tests', status: STATUS, buttons, width, body: () => [] }))
      const head = find(lane, 'g-head')!
      const kids = (head.children || []).filter((c) => typeof c !== 'string' && c.props?.position !== 'absolute')
      let sum = 0
      for (const c of kids) {
        if (typeof c === 'string') continue
        const label = c.props?.label as string | undefined
        if (label) { sum += buttonsWidth([label]) - 1; continue }      // a button: its label's box, fixed by its text
        expect([c.props?.key, c.props?.flexShrink]).toEqual([c.props?.key, 0])
        sum += Number(c.props?.width)
      }
      expect(sum).toBe(width)
    }
  }
})
