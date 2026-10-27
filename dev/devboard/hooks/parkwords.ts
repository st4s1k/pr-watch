// The two buttons of the lanes' parking (the maintainer, 2026-10-24: "un park on hover, and park on hover from queue"): a
// queue row under the pointer says [ Park ] where its size · kind stood, a Parked row [ Unpark ] at its right end. A click
// on a hovered row's last CLICK columns presses it (queuehit.tsx, rowhit.tsx). Pure, no $.
export const PARK = '[ Park ]'
export const UNPARK = '[ Unpark ]'
export const CLICK = 12

// VIP (the maintainer, 2026-10-27): a hovered row ends with [ VIP ] after its [ Park ], a VIP row with [ un-VIP ]; the columns
// a press on each takes (the button and a little over). <on>: the row is VIP already
export const VIP = '[ VIP ]'
export const UNVIP = '[ un-VIP ]'
export const vipClick = (on: boolean) => (on ? UNVIP : VIP).length + 1
export const bothClick = (on: boolean) => PARK.length + 1 + vipClick(on)
