// The two buttons of the lanes' parking (the maintainer, 2026-10-24: "un park on hover, and park on hover from queue"): a
// queue row under the pointer says [ Park ] where its size · kind stood, a Parked row [ Unpark ] at its right end. A click
// on a hovered row's last CLICK columns presses it (queuehit.tsx, rowhit.tsx). Pure, no $.
export const PARK = '[ Park ]'
export const UNPARK = '[ Unpark ]'
export const CLICK = 12

// Build now (the maintainer, 2026-10-27): a hovered row ends with [ Build now ] after its [ Park ]; the columns a press on
// each takes (the button and a little over); a row already next by you has [ Park ] alone
export const NOW = '[ Build now ]'
export const NOW_CLICK = NOW.length + 1
export const BOTH_CLICK = PARK.length + 1 + NOW.length + 1
export const YES = '[ Yes ]'
export const NO = '[ No ]'
