// ---------- Merge's line on a My PRs card, only when Merge does not go (bin/automerge/: the card's "merge" {kind, text}) ----------
// A row of the Not ready fold (ui/readyfold/) draws it for these kinds: a PR into another branch "not merged: its base is
// feature/x", muted; a PR whose story waits for someone "held: waits for Lena", in amber (ui/waitmark/); a merge
// GitHub refused says why in amber, and whether it is tried again; one GitHub blocks while nothing on its card holds
// it, in amber too: "GitHub blocks the merge: test never ran on this PR". The other kinds are the Merge step's
// one word (ui/minestrip/). The page's esc.
const mergeLine = {html: merge => merge && merge.text
  ? `<div class="mergeline ml-${esc(merge.kind)}">${esc(merge.text)}</div>` : ""};
