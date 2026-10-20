// The range of a gate box's number (gatebox.tsx draws it; gate.ts says each choice's top). Apart from the box, whose file
// is TSX, so the runners' plain Node can read gate.ts. Pure.
export const MIN = 0
export const MAX = 50                                  // the calendar's pause points, at most
export const TOP = 100                                 // the most a `max` may say: the builds' budget's

// A number on a box's steps: the corner's tenths (the maintainer, 2026-10-20: "the corner goes from 0 to 1, in steps of
// 0.1"), the others' whole numbers
export const snap = (n: number, step = 1) => Number((Math.round(n / step) * step).toFixed(6))
