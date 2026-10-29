#!/bin/bash
# release-mirror.sh: copies each release of the company repo that the personal copy (st4s1k/pr-watch, memory
# git-and-github) lacks: its notes, its DMG and .sha256, oldest first, the newest marked Latest. First the tags and
# branches it lacks (origin pushes to both, but a push that failed only there leaves one behind). bin/release.sh runs
# it after each release (git config prwatch.afterRelease, set by dev/setup.sh); by hand it catches up. Prints one line per release copied; a failure says which and exits 1.
set -eo pipefail
# both read from origin: its fetch address is the company repo, a second push address on github.com the personal copy;
# a checkout without one (a test sandbox, another Mac) copies nothing
cd "$(dirname "$0")/.."
from=$(git remote get-url origin) to=$(git remote get-url --push --all origin | grep -m1 '^https://github.com/' || true)
[ -n "$to" ] || { echo "personal copy: none in origin's push addresses"; exit 0; }
FROM_HOST=$(echo "$from" | sed -E 's#^(git@|https://)([^:/]+)[:/].*#\2#') FROM=$(echo "$from" | sed -E 's#^(git@|https://)[^:/]+[:/]##; s#\.git$##')
TO_HOST=github.com TO=$(echo "$to" | sed -E 's#^https://github.com/##; s#\.git$##')
# the refs first: a push that failed only on github.com leaves a tag or a branch behind there (2026-10-29: tags
# v1.209.3 and v1.263.4, one tools branch), and a release needs its tag (the maintainer: "make sure personal github is
# synced and releases are up to date there", "and I want it to be automated on release")
git fetch -q origin --tags --prune
git push -q "$to" --tags || echo "personal copy: tags not pushed"
there=$(git ls-remote --heads "$to" | sed 's#.*refs/heads/##')
for branch in $(git for-each-ref refs/remotes/origin --format='%(refname:lstrip=3)' | grep -vx HEAD); do
  printf '%s\n' "$there" | grep -qxF "$branch" && continue
  git push -q "$to" "refs/remotes/origin/$branch:refs/heads/$branch" && echo "personal copy: branch $branch pushed" \
    || echo "personal copy: branch $branch not pushed"
done
have=$(GH_HOST=$TO_HOST gh release list -R $TO -L 5000 --json tagName -q '.[].tagName')
missing=$(GH_HOST=$FROM_HOST gh release list -R $FROM -L 5000 --exclude-drafts --json tagName -q '.[].tagName' \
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
