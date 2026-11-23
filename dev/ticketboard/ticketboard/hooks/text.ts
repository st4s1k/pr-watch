// Small words the hooks share. Pure.

// An error's message, whatever was thrown
export const message = (err: unknown) => (err instanceof Error ? err.message : String(err))

// The last line of a program's error output
export const lastLine = (text: string) => text.trim().split('\n').pop() || ''
