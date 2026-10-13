// ---------- Merge's line on a My PRs card, while Merge is on (bin/automerge/: the card's "merge" {kind, text}) ----------
// Nothing waits: a green "merges when approved and green". Else what it waits for, muted ("waits for an approval",
// "waits for checks"); a PR into another branch "not merged: its base is feature/x", muted; a PR whose story waits
// for someone "held: waits for Lena", in amber (ui/waitmark/); a merge GitHub refused says why in amber, and whether
// it is tried again; one GitHub blocks while nothing on its card holds it, in amber too: "GitHub blocks the merge: test
// never ran on this PR"; merged by it, in violet, until the next check. Off: no line.
// The page's esc.
const mergeLine = {html: merge => merge && merge.text
  ? `<div class="mergeline ml-${esc(merge.kind)}">${esc(merge.text)}</div>` : ""};
