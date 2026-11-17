---
name: reviews-read-the-reference-repos-at-their-latest
date: 2026-11-10
section: product
state: in force
---

# Reviews read the reference repos at their latest main

Reviews read the reference repos at their latest main, fetched just before the pass, never a stale local copy.
The tool never pulls, checks out or resets in those folders. A failed fetch does not stop the review. The record says
so, and findings that rest on that repo say "as of" the last good fetch.
Why: a local platform library checkout was found 3 days behind GitHub; the user may have their own work in those
folders.
Then (2026-11-10): the review lock lists the repos it read under step 2, one line each, "<repo> at <commit>".
The commit links to GitHub, from the folder's origin remote. Why: one flat line of names and commits was hard to read.
And there was no way to open what the review read. The maintainer picked this at 00:55.
Then (2026-11-10): a reference may also be a docs folder with no git, or a Confluence page. A docs folder is read live
from disk, so your own edits count. A hash of its files stands for the commit. A Confluence page uses its version
number. Settings refuses a folder it cannot read when you save, not at the first fetch. Web pages wait for a site with
no repo. Why: someone else, or the maintainer on another project, may keep docs in another way. It is a what-if for
later users. The maintainer picked this at 02:37.
