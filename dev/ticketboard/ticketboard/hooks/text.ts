// Small words the hooks share. Pure.

// An error's message, whatever was thrown
export const message = (err: unknown) => (err instanceof Error ? err.message : String(err))

// The last line of a program's error output
export const lastLine = (text: string) => text.trim().split('\n').pop() || ''

// A time as HH:MM, and the pause line the status and the pane head show
const two = (n: number) => String(n).padStart(2, '0')
export const hhmm = (ms: number): string => {
  const d = new Date(ms)
  return two(d.getHours()) + ':' + two(d.getMinutes())
}
export const pausedLine = (at: number): string => 'Paused by you at ' + hhmm(at)
