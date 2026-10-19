#!/bin/bash
# release-mirror.sh: copies each release of the company repo that the personal copy (st4s1k/pr-watch, memory
# personal-github-copy) lacks: its notes, its DMG and .sha256, oldest first, the newest marked Latest. The tags are
# there already (origin pushes to both). bin/release.sh runs it after each release (git config prwatch.afterRelease, set by dev/setup.sh); by hand it
# catches up. Prints one line per release copied; a failure says which and exits 1.
set -eo pipefail
# both read from origin: its fetch address is the company repo, a second push address on github.com the personal copy;
# a checkout without one (a test sandbox, another Mac) copies nothing
cd "$(dirname "$0")/.."
from=$(git remote get-url origin) to=$(git remote get-url --push --all origin | grep -m1 '^https://github.com/' || true)
[ -n "$to" ] || { echo "personal copy: none in origin's push addresses"; exit 0; }
FROM_HOST=$(echo "$from" | sed -E 's#^(git@|https://)([^:/]+)[:/].*#\2#') FROM=$(echo "$from" | sed -E 's#^(git@|https://)[^:/]+[:/]##; s#\.git$##')
TO_HOST=github.com TO=$(echo "$to" | sed -E 's#^https://github.com/##; s#\.git$##')
have=$(GH_HOST=$TO_HOST gh release list -R $TO -L 1000 --json tagName -q '.[].tagName')
missing=$(GH_HOST=$FROM_HOST gh release list -R $FROM -L 1000 --exclude-drafts --json tagName -q '.[].tagName' \
  | grep -vxF -f <(printf '%s\n' "$have") | sort -V || true)
[ -n "$missing" ] || { echo "personal copy: releases in sync"; exit 0; }
newest=$(GH_HOST=$FROM_HOST gh release view -R $FROM --json tagName -q .tagName)
dir=$(mktemp -d); trap 'rm -rf "$dir"' EXIT
for v in $missing; do
  rm -f "$dir"/*
  GH_HOST=$FROM_HOST gh release view "$v" -R $FROM --json body -q .body > "$dir/notes"
  pre=$(GH_HOST=$FROM_HOST gh release view "$v" -R $FROM --json isPrerelease -q .isPrerelease)
  GH_HOST=$FROM_HOST gh release download "$v" -R $FROM -D "$dir" -p '*' 2>/dev/null || true
  args=(--title "$v" --notes-file "$dir/notes" --verify-tag)
  [ "$pre" = true ] && args+=(--prerelease)
  [ "$v" = "$newest" ] && args+=(--latest) || args+=(--latest=false)
  GH_HOST=$TO_HOST gh release create "$v" -R $TO "${args[@]}" $(find "$dir" -type f ! -name notes) > /dev/null \
    || { echo "personal copy: $v not copied"; exit 1; }
  echo "personal copy: $v copied"
done
