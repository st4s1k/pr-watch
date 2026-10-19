// The range of a gate box's number (gatebox.tsx draws it; gate.ts says each choice's top). Apart from the box, whose file
// is TSX, so the runners' plain Node can read gate.ts. Pure.
export const MIN = 0
export const MAX = 50                                  // the calendar's pause points, at most
export const TOP = 100                                 // the most a `max` may say: the builds' budget's
