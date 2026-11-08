import { BOLD, plain } from './text.ts'

// An item file's title: the first bold words of its file
export const inboxTitle = (text: string) => plain(new RegExp(BOLD).exec(text)?.[1] ?? '')
