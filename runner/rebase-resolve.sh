#!/bin/bash
# rebase-resolve.sh <worktree>: finishes a stopped rebase when every conflict is a docs picture (docs/**/*.png).
# Releases retake those pictures, so a picture both sides changed keeps main's (the merge driver keepmain does
# that); here the cases a driver cannot: deleted by the item and changed by main → deleted; deleted by main and
# changed by the item → the item's. Any other conflict: exit 1, the rebase left as it is (the caller aborts).
D=$1
going() { [ -d "$(git -C "$D" rev-parse --git-path rebase-merge)" ] || [ -d "$(git -C "$D" rev-parse --git-path rebase-apply)" ]; }
going || exit 1                     # no rebase stopped here: nothing to settle (the step before failed some other way)
for _ in 1 2 3 4 5; do
  going || exit 0
  conflicts=$(git -C "$D" status --porcelain | grep -E '^(UU|AA|DU|UD|AU|UA|DD) ')
  [ -n "$conflicts" ] || { GIT_EDITOR=true git -C "$D" rebase --continue >/dev/null 2>&1 && continue; exit 1; }
  echo "$conflicts" | cut -c4- | grep -v -E '^docs/.*\.png$' | grep -q . && exit 1
  while read -r code path; do
    case "$code" in
      UD|DD) git -C "$D" rm -q -- "$path" ;;                        # the item deleted it: deleted
      DU) git -C "$D" checkout -q --theirs -- "$path" && git -C "$D" add -- "$path" ;;   # main deleted it: the item's
      *) git -C "$D" checkout -q --ours -- "$path" && git -C "$D" add -- "$path" ;;      # both changed: main's
    esac
  done <<< "$conflicts"
  GIT_EDITOR=true git -C "$D" rebase --continue >/dev/null 2>&1 || true
done
exit 1
