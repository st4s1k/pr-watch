#!/bin/bash
# Cuts a release of this repo. Installs update to releases only (bin/update.py), never to a branch head.
#   bin/release.sh vX.Y.Z             check, then release
#   bin/release.sh vX.Y.Z --dry-run   every check (the tests too), then what it would do; changes nothing
# It stops at the first check that fails: the working tree is clean; this copy is level with its upstream branch
# (fetched first, with the release tags); the version is vX.Y.Z and newer than every release tag; CHANGELOG.md
# starts with a "## Unreleased" section that says something; gh is logged in to the remote's host; the tests pass
# (tests/run.sh, or the command in RELEASE_TESTS); the upstream branch did not move while they ran. Then that
# heading becomes "## vX.Y.Z · <today>" (its ### changes stay) in a commit "Release vX.Y.Z", the tag vX.Y.Z goes
# on that commit, both are pushed together, and `gh release create` publishes the release with that section as
# its notes. A push that fails takes the commit and the tag back here: nothing is released, run it again.
# PR_WATCH_LOCAL_REMOTES_ONLY=1 refuses a remote that is not a local folder (the test sandbox).
set -euo pipefail
cd "$(dirname "$0")/.."
PY=/usr/bin/python3
VERSION=""; DRY=0
for arg in "$@"; do
  case "$arg" in
    --dry-run) DRY=1 ;;
    -h|--help) awk 'NR > 1 && /^#/ { sub(/^# ?/, ""); print; next } NR > 1 { exit }' "$0"; exit 0 ;;
    -*) echo "unknown option $arg (see bin/release.sh --help)"; exit 2 ;;
    *) VERSION=$arg ;;
  esac
done
[ -n "$VERSION" ] || { echo "usage: bin/release.sh vX.Y.Z [--dry-run]"; exit 2; }
say()  { echo "• $*"; }
fail() { echo "✗ $*" >&2; exit 1; }

changes=$(git status --porcelain)
[ -z "$changes" ] || fail "the working tree has changes; commit or remove them first:
$changes"

upstream=$(git rev-parse --abbrev-ref --symbolic-full-name '@{u}' 2>/dev/null) \
  || fail "this branch has no upstream branch (git branch -u origin/main)"
remote=${upstream%%/*}; branch=${upstream#*/}
url=$(git remote get-url "$remote")
if [ "${PR_WATCH_LOCAL_REMOTES_ONLY:-}" = 1 ] && [[ "$url" != /* && "$url" != file://* ]]; then
  fail "$remote is not a local folder (test sandbox)"
fi
level() {   # fetches the upstream branch and the release tags; true when this copy is where the upstream is
  git fetch --quiet --no-tags "$remote" "+refs/heads/$branch:refs/remotes/$upstream" '+refs/tags/v*:refs/tags/v*' \
    || fail "could not fetch $upstream"
  [ "$(git rev-parse HEAD)" = "$(git rev-parse "$upstream")" ]
}
level || fail "this copy is not level with $upstream: a release is cut from what is pushed (push, or git pull --ff-only)"

NOTES=$(mktemp -t pr-watch-release)
trap 'rm -f "$NOTES"' EXIT
"$PY" bin/update.py cut "$VERSION" --dry-run > "$NOTES" || exit 1     # the version and the changelog section
say "$VERSION: new, and CHANGELOG.md has its section"

case "$url" in                               # the host gh publishes the release on
  /*|file://*) host=${GH_HOST:-github.com} ;;  # a local folder (the test sandbox): gh's own default
  *) host=$(sed -E 's#^[a-z+]+://##; s#^[^@/]*@##; s#[:/].*##' <<<"$url") ;;
esac
gh auth status --hostname "$host" >/dev/null 2>&1 \
  || fail "gh is not logged in to $host, so it cannot publish the release: gh auth login --hostname $host"
say "gh is logged in to $host"

tests=${RELEASE_TESTS:-tests/run.sh}
say "running the tests: $tests"
bash -c "$tests" || fail "the tests failed: no release"
level || fail "$upstream moved while the tests ran: git pull --ff-only, then run it again"

if [ $DRY = 1 ]; then
  say "dry run, every check passed. A release would now:"
  echo "  turn \"## Unreleased\" in CHANGELOG.md into \"## $VERSION · $(date +%Y-%m-%d)\""
  echo "  commit that as \"Release $VERSION\", tag it $VERSION, push the commit and the tag to $upstream"
  echo "  run gh release create $VERSION with these notes:"
  sed 's/^/    /' "$NOTES"
  exit 0
fi
"$PY" bin/update.py cut "$VERSION" > "$NOTES"
git commit --quiet -m "Release $VERSION" -- CHANGELOG.md
git tag -a "$VERSION" -m "Release $VERSION"
if ! git push --quiet --atomic "$remote" "HEAD:refs/heads/$branch" "refs/tags/$VERSION"; then
  git tag -d "$VERSION" >/dev/null
  git reset --quiet --keep HEAD~1
  fail "the push failed, so nothing is released; the commit and the tag $VERSION are taken back here.
If $upstream moved meanwhile: git pull --ff-only, then run it again"
fi
say "pushed $VERSION to $upstream"
gh release create "$VERSION" --title "$VERSION" --notes-file "$NOTES" --verify-tag \
  || fail "gh release create failed. The tag is pushed, so installs update to $VERSION; publish its notes by hand:
  gh release create $VERSION --notes-file <its section of CHANGELOG.md>"
say "released $VERSION"
