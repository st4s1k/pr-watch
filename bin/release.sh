#!/bin/bash
# Cuts a release of this repo. Installs update to releases only (bin/update.py), never to a branch head.
#   bin/release.sh vX.Y.Z                 check, then release
#   bin/release.sh vX.Y.Z --dry-run       every check (the tests, the pictures and the DMG build too), then what
#                                         it would do; changes nothing
#   bin/release.sh vX.Y.Z --no-dmg        no desktop app: the release gets no DMG from this Mac
#   bin/release.sh vX.Y.Z --no-pictures   the README pictures stay as they are
#   bin/release.sh vX.Y.Z --prerelease    a beta: published as a pre-release, which only installs with Beta updates
#                                         on take (bin/updates/releases.py)
#   bin/release.sh --promote vX.Y.Z       makes that pre-release a full release (and GitHub's latest), once its full
#                                         tests passed: one GitHub call, never tried again once it reached GitHub;
#                                         no other check (the tests job runs it at the tag it tested)
# It stops at the first check that fails: the working tree is clean; this copy is level with its upstream branch
# (fetched first, with the release tags); the version is vX.Y.Z and newer than every release tag; CHANGELOG.md
# starts with a "## Unreleased" section that says something; gh is logged in to the remote's host; the tests pass
# (tests/run.sh, or the command in RELEASE_TESTS); the README pictures are taken again, with vX.Y.Z in their header
# (docs/development/make-theme-preview.sh and docs/development/make-screenshots.sh, or the command in
# RELEASE_PICTURES, into the temp folder $PICTURES; without Chrome they stay as they are, and a picture script that
# fails is logged, with its log, and the release goes on); the upstream branch did not move meanwhile. Then that heading becomes
# "## vX.Y.Z · <today>" (its ### changes stay) in a commit "Release vX.Y.Z", with the pictures that changed (each in
# the folder of the doc that shows it, docs/<doc>/ or docs/<doc>/<part>/: where it is already, a new
# settings-<section>.png in docs/configuration/<section>/, a new <part>.png or <part>-<what>.png in docs/using/<part>/,
# another new one in docs/using/), the tag
# vX.Y.Z goes on that commit, the desktop app is built from it (bin/build-app.sh: the DMG and its .sha256), the commit
# and the tag are pushed together, `gh release create` makes the release with that section as its notes, a draft until
# `gh release upload` has attached the DMG and its .sha256 (no app sees a release without them), and then publishes
# it. So a release always has its DMG, also where GitHub Actions has no macOS runner
# (.github/workflows/release-dmg.yml replaces it with its own build, signed when it can). A build or a push that
# fails takes the commit and the tag back here, the pictures too: nothing is released, run it again. A DMG that
# does not build, attach or publish also goes to the dashboard's Errors panel (errors.log), with what to do.
# PR_WATCH_LOCAL_REMOTES_ONLY=1 refuses a remote that is not a local folder (the test sandbox).
set -euo pipefail
cd "$(dirname "$0")/.."
PY=/usr/bin/python3
VERSION=""; DRY=0; DMG=1; PICS=1; PRE=0; PROMOTE=0
for arg in "$@"; do
  case "$arg" in
    --dry-run) DRY=1 ;;
    --no-dmg) DMG=0 ;;
    --no-pictures) PICS=0 ;;
    --prerelease) PRE=1 ;;
    --promote) PROMOTE=1 ;;
    -h|--help) awk 'NR > 1 && /^#/ { sub(/^# ?/, ""); print; next } NR > 1 { exit }' "$0"; exit 0 ;;
    -*) echo "unknown option $arg (see bin/release.sh --help)"; exit 2 ;;
    *) VERSION=$arg ;;
  esac
done
[ -n "$VERSION" ] || { echo "usage: bin/release.sh vX.Y.Z [--dry-run] [--no-dmg] [--no-pictures] [--prerelease]
       bin/release.sh --promote vX.Y.Z [--dry-run]"; exit 2; }
[ $PRE = 0 ] || [ $PROMOTE = 0 ] || { echo "--prerelease and --promote: one or the other"; exit 2; }
say()  { echo "• $*"; }
fail() { echo "✗ $*" >&2; exit 1; }
report() {   # a release or DMG step that failed also goes to the dashboard's Errors panel: <what failed> <fix> [<log file>]
  "$PY" -B bin/prwatch.py report release error "Release $VERSION: $1" "$2" ${3:+"$3"} > /dev/null 2>&1 || true
}

if [ $PROMOTE = 1 ]; then                    # a beta whose full tests passed: a full release, for every install
  [[ $VERSION =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]] || fail "$VERSION: a release is named like v1.2.0"
  promote=(gh release edit "$VERSION" --prerelease=false --latest)
  if [ $DRY = 1 ]; then
    say "dry run: would make $VERSION a full release: ${promote[*]}"
    exit 0
  fi
  "${promote[@]}" > /dev/null || {           # once: an edit that reached GitHub is never sent twice
    report "it is still a pre-release" "Only installs with Beta updates on take it. Make it a full release by hand: \
${promote[*]}"
    fail "$VERSION is still a pre-release; make it a full release by hand: ${promote[*]}"
  }
  say "$VERSION is a full release now: every install takes it"
  exit 0
fi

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

case "$url" in                               # the host gh publishes the release on, and the repo there
  /*|file://*) host=${GH_HOST:-github.com} ;;  # a local folder (the test sandbox): gh's own default
  *) PR_WATCH_UPSTREAM=$("$PY" bin/update.py place "$url") \
       || fail "cannot tell the GitHub host and repo of $remote ($url)"
     export PR_WATCH_UPSTREAM; host=${PR_WATCH_UPSTREAM%%/*} ;;   # the app built below takes its updates there
esac
gh auth status --hostname "$host" >/dev/null 2>&1 \
  || fail "gh is not logged in to $host, so it cannot publish the release: gh auth login --hostname $host"
say "gh is logged in to $host"
if [ $DMG = 1 ]; then
  command -v swiftc > /dev/null || fail "no swiftc to build the desktop app: xcode-select --install (or --no-dmg)"
  command -v cargo > /dev/null || [ -x "${CARGO:-$HOME/.cargo/bin/cargo}" ] \
    || fail "no cargo to build the desktop app's bin/prw: install Rust from https://rustup.rs (or --no-dmg)"
fi
DIST=$(mktemp -d "${TMPDIR:-/tmp}/pr-watch-dist.XXXXXX")
trap 'rm -f "$NOTES"; rm -rf "$DIST"' EXIT
build() {    # the desktop app of this copy as it is now, into $DIST: prints the DMG's path
  bin/build-app.sh --version "$VERSION" --out "$DIST" > "$DIST/build.log" 2>&1 || {
    tail -5 "$DIST/build.log" >&2
    report "the desktop app did not build" "Nothing is released. Fix what the build says (its log is the detail), \
then run bin/release.sh again; or release with --no-dmg." "$DIST/build.log"
    return 1
  }
  local f                                          # a release no updater can take is never cut
  for f in "PR-Watch-$VERSION.dmg" "PR-Watch-$VERSION.zip" "PR-Watch-$VERSION.zip.sha256" "prw-$VERSION"; do
    [ -s "$DIST/$f" ] || { echo "the build made no $f, which the updater looks for" >&2; return 1; }
  done
  ls "$DIST"/*.dmg
}

tests=${RELEASE_TESTS:-tests/run.sh}
say "running the tests: $tests"
bash -c "$tests" || fail "the tests failed: no release"
PICTURES="$DIST/pictures"; changed=()       # the README pictures this release changes: docs/<doc>/<name>.png
home() {                                    # where a picture lives: the doc folder that has it (docs/<doc>/ or
  local found section folder part best=""   # docs/<doc>/<part>/); a new settings-<section>.png in its section's
  found=$(ls docs/*/"$1" docs/*/*/"$1" 2>/dev/null | head -1 || true)   # folder of docs/configuration/; a new
  section=${1#settings-}; section=docs/configuration/${section%.png}    # <part>.png or <part>-<what>.png in
  [ -n "$found" ] || { [[ $1 == settings-* ]] && [ -d "$section" ] && found=$section/$1; } || true   # docs/using/<part>/
  if [ -z "$found" ]; then                  # (the longest part that fits); another in using/
    for folder in docs/using/*/; do
      part=${folder%/}; part=${part##*/}
      [[ $1 == "$part.png" || $1 == "$part"-* ]] && [ ${#part} -gt ${#best} ] && best=$part
    done
    [ -z "$best" ] || found=docs/using/$best/$1
  fi
  echo "${found:-docs/using/$1}"
}
chrome=${CHROME:-"/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"}
if [ $PICS = 0 ]; then
  say "the README pictures stay as they are (--no-pictures)"
elif [ ! -x "$chrome" ]; then
  say "no Chrome at $chrome, so the README pictures stay as they are (CHROME=/path/to/chrome for another one)"
else
  pictures=${RELEASE_PICTURES:-'docs/development/make-theme-preview.sh --version "$VERSION" "$PICTURES/themes.png" && docs/development/make-screenshots.sh --version "$VERSION" "$PICTURES"'}
  say "taking the README pictures: $pictures"
  mkdir "$PICTURES"
  log=$(mktemp "${TMPDIR:-/tmp}/pr-watch-pictures.XXXXXX")
  take_pictures() { PICTURES=$PICTURES VERSION=$VERSION bash -c "$pictures" > "$log" 2>&1; }
  take_pictures || {
    # a busy Mac can make Chrome miss one call (tests/browser.py): one more try, for that and nothing else
    if grep -qE "Chrome did not answer in time|Chrome stopped answering" "$log"; then
      say "Chrome did not answer: taking the pictures again"
      take_pictures
    else
      false
    fi
  } || {
    # the whole log, or its first 200 and last 40 lines: a temp file may vanish before it is read
    if [ "$(wc -l < "$log")" -le 240 ]; then cat "$log" >&2; else
      { head -200 "$log"; echo "... (lines cut) ..."; tail -40 "$log"; } >&2
    fi
    say "the README pictures failed (their log above): the release goes on, the pictures stay as they are"   # they are docs (the maintainer, 2026-10-23)
    rm -rf "$PICTURES"; mkdir "$PICTURES"
  }
  rm -f "$log"
  for png in "$PICTURES"/*.png; do
    [ -e "$png" ] || continue
    picture=$(home "${png##*/}")
    cmp -s "$png" "$picture" || changed+=("$picture")
  done
  say "README pictures: ${#changed[@]} changed${changed[*]:+ (${changed[*]})}"
fi
if ! level; then   # main moved during the tests or pictures: by notes only (files that never ship), the release goes on
  moved=$(git diff --name-only HEAD "$upstream")
  git merge-base --is-ancestor HEAD "$upstream" && [ -n "$moved" ] \
    && ! grep -qvE '^(DECISIONS\.md|WORK\.md|dev/)' <<< "$moved" \
    && git merge --quiet --ff-only "$upstream" \
    || fail "$upstream moved while the tests ran: git pull --ff-only, then run it again"
  say "$upstream moved by notes only ($(echo "$moved" | wc -l | tr -d ' ') files): the release goes on top of it"
fi

if [ $DRY = 1 ]; then
  if [ $DMG = 1 ]; then
    dmg=$(build) || fail "the desktop app did not build (the lines above)"
    say "the desktop app builds: $(basename "$dmg")"
  fi
  say "dry run, every check passed. A release would now:"
  echo "  turn \"## Unreleased\" in CHANGELOG.md into \"## $VERSION · $(date +%Y-%m-%d)\""
  [ ${#changed[@]} = 0 ] || echo "  put in the README pictures that changed: ${changed[*]}"
  echo "  commit that as \"Release $VERSION\", tag it $VERSION$([ $DMG = 1 ] && echo ", build the DMG from it"), push the commit and the tag to $upstream"
  echo "  run gh release create $VERSION$([ $PRE = 1 ] && echo " as a pre-release (beta)")$([ $DMG = 1 ] && echo " as a draft") with these notes:"
  sed 's/^/    /' "$NOTES"
  [ $DMG = 0 ] || echo "  attach the DMG, bin/prw (prw-$VERSION) and their .sha256 (gh release upload), then publish it (gh release edit)"
  exit 0
fi
"$PY" bin/update.py cut "$VERSION" > "$NOTES"
for picture in ${changed[@]+"${changed[@]}"}; do cp "$PICTURES/${picture##*/}" "$picture"; done
git add -- CHANGELOG.md ${changed[@]+"${changed[@]}"}
git commit --quiet -m "Release $VERSION" -- CHANGELOG.md ${changed[@]+"${changed[@]}"}
git tag -a "$VERSION" -m "Release $VERSION"
take_back() {
  git tag -d "$VERSION" >/dev/null
  git reset --quiet --keep HEAD~1
  fail "$1, so nothing is released; the commit and the tag $VERSION are taken back here.
$2"
}
if [ $DMG = 1 ]; then
  dmg=$(build) || take_back "the desktop app did not build (the lines above)" "Fix it, or release with --no-dmg"
  prw="$DIST/prw-$VERSION"
  say "built $(basename "$dmg") and $(basename "$prw")"
fi
git push --quiet --atomic "$remote" "HEAD:refs/heads/$branch" "refs/tags/$VERSION" \
  || take_back "the push failed" "If $upstream moved meanwhile: git pull --ff-only, then run it again"
say "pushed $VERSION to $upstream"
create=(--title "$VERSION" --notes-file "$NOTES" --verify-tag)
[ $DMG = 0 ] || create+=(--draft)                  # published once its DMG is attached
[ $PRE = 0 ] || create+=(--prerelease)             # a beta: only installs with Beta updates on take it
gh release create "$VERSION" "${create[@]}" || {
  attach="" beta=""                                # app installs see it only with its DMG
  [ $DMG = 0 ] || attach="
  gh release upload $VERSION $dmg $dmg.sha256 ${dmg%.dmg}.zip ${dmg%.dmg}.zip.sha256 $prw $prw.sha256"
  [ $PRE = 0 ] || beta=" --prerelease"             # by hand too: a beta, or every install takes it untested
  report "gh release create failed" "The tag is pushed; app installs wait for the release$([ $DMG = 1 ] && echo " and \
its DMG"), and so do git checkouts that read the release list. Make it by hand with the commands bin/release.sh printed."
  fail "gh release create failed. The tag is pushed; publish its notes by hand:
  gh release create $VERSION --notes-file <its section of CHANGELOG.md>$beta$attach"
}
if [ $DMG = 1 ]; then
  gh release upload "$VERSION" "$dmg" "$dmg.sha256" "${dmg%.dmg}.zip" "${dmg%.dmg}.zip.sha256" "$prw" "$prw.sha256" || {
    report "the DMG was not attached, so it is still a draft" "Attach it and publish it by hand, with the two commands \
bin/release.sh printed."
    fail "the DMG was not attached, so $VERSION is still a draft; attach it and publish it by hand:
  bin/build-app.sh --version $VERSION && gh release upload $VERSION dist/$(basename "$dmg") dist/$(basename "$dmg").sha256 dist/PR-Watch-$VERSION.zip dist/PR-Watch-$VERSION.zip.sha256 dist/prw-$VERSION dist/prw-$VERSION.sha256
  gh release edit $VERSION --draft=false"
  }
  say "attached $(basename "$dmg"), $(basename "${dmg%.dmg}.zip"), $(basename "$prw") and their .sha256"
  gh release edit "$VERSION" --draft=false > /dev/null || {
    report "it is still a draft" "Publish it by hand: gh release edit $VERSION --draft=false"
    fail "$VERSION is still a draft; publish it by hand: gh release edit $VERSION --draft=false"
  }
fi
say "released $VERSION$([ $PRE = 1 ] && echo " as a pre-release (beta): bin/release.sh --promote $VERSION once its tests pass")"
# a clone's own step after each release (git config prwatch.afterRelease, e.g. copying it to a second host); the
# release names no tool folder of its own; a failure only warns
after=$(git config --get prwatch.afterRelease || true)
[ -n "$after" ] && { bash -c "$after" \
  || say "the step after the release failed for $VERSION: run $after"; }
true
