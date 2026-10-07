// The few text cuts every part of the reader makes, Python's split(sep, 1) and rstrip(".") in one place.

// A title without its closing dots
export const plain = (t: string) => t.replace(/\.+$/, '')

// The text after the first <sep>, "" when it is not there
export const after = (s: string, sep: string) => (s.includes(sep) ? s.slice(s.indexOf(sep) + sep.length) : '')

// A commit subject is its title, then the whole story
export const title = (subject: string) => plain(subject.split('. ')[0]!)

// A release tag: vX.Y.Z
export const RELEASE = /^v\d+\.\d+\.\d+$/

// The first release tag in git's list of tags, newest first ("git tag --sort=-v:refname"); "" for none
export const newestRelease = (tags: string) => tags.split('\n').find((t) => RELEASE.test(t)) || ''
