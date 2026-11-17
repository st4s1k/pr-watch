---
name: a-queue-item-is-a-json-file-in-its-states-folder
date: 2026-10-27
section: how-we-build
state: in force
---

# A queue item is a JSON file in its state's folder that points to its markdown content (2026-10-27).

Content:
`dev/queue/items/<id>.md`, prose, never moves, never parsed. State: `dev/queue/<lane>|parked|later|done/.../<id>.json`
with fixed, checked keys (title, size, kind, lane, content, queued, pinned, confirmed, waits, valuable, parked, cut,
done). The folder is the state, the JSON has no state field. One module reads and writes it; an orphan or invalid file
is refused and shown. No index: the folders are. Why: the maintainer, "can we rely on structure in markdown?",
"structure and predictability are important for the programmatic approach to work", then "queue folders store only the
json metadata items which point to the markdown content somewhere".
Then (2026-10-27): `content` is a list of markdown files, and `needs` a list of item ids (replaces "Waits: item X" and
"Needs:" text). `group` is an optional id, and `steps` an optional ordered list of parts that each ship alone. All
optional fields default to empty. The maintainer: "this way one item can hold more than one markdown", then "add steps
from the start".
Then (2026-10-27): seven verbs (add, park, unpark, later, queue-it, done, delete) replace drop, remove, cut, parkinbox
and the second unpark. `pinned` means first or nothing. "Pinned: after X" becomes `needs`, "last" becomes the later
folder. The maintainer: "7".
