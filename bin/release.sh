#!/bin/bash
# Cuts a release of this repo. Installs update to releases only (ticket-workflow update), never to a branch head.
#   bin/release.sh vX.Y.Z                 check, then release
#   bin/release.sh vX.Y.Z --dry-run       every check (the tests and the DMG build too), then what it would do;
#                                         changes nothing
#   bin/release.sh vX.Y.Z --no-dmg        no desktop app: the release gets no DMG from this Mac
#   bin/release.sh vX.Y.Z --prerelease    a beta: published as a pre-release, which only installs with Beta updates
#                                         on take (crates/features/updates)
#   bin/release.sh vX.Y.Z --resume        builds and uploads files for an existing draft tag and publishes it
#   bin/release.sh --promote vX.Y.Z       makes that pre-release a full release (and GitHub's latest), once its full
#                                         tests passed: one GitHub call, never tried again once it reached GitHub;
#                                         no other check (the tests job runs it at the tag it tested)
# It stops at the first check that fails: the working tree is clean; this copy is level with its upstream branch
# (fetched first, with the release tags); the version is vX.Y.Z and newer than every release tag; CHANGELOG.md
# starts with a "## Unreleased" section that says something; the Keychain has a working GitHub token for the remote's
# host; the tests pass (cargo nextest at the root, or the command in RELEASE_TESTS); the upstream branch did not move
# meanwhile. Then that heading becomes "## vX.Y.Z · <today>" (its ### changes stay), those changelog files are
# committed as "Release vX.Y.Z", the desktop app is built from that commit (prw-bundle: the DMG and its .sha256),
# the commit is tagged vX.Y.Z, the commit and the tag are pushed together, `prw-dev run github-release create` makes the release with
# that section as its notes, a draft until `prw-dev run github-release upload` has attached the DMG and its .sha256 (no
# app sees a release without them), and then publishes it. So a release always has its DMG, also where GitHub Actions
# has no macOS runner
# (with the repo variable RELEASE_BUILDS set to on, GitHub builds the files from that commit in
# .github/workflows/release-build.yml, and this Mac only fetches, scans and publishes them: `prw-dev run release-build`.
# When GitHub does not build them, this Mac does, as with the switch off. A dry run always builds here). A build or a push that
# fails takes the commit and the tag back here: nothing is released, run it again. A DMG that does not build, attach
# or publish also goes to the dashboard's Errors panel (`ticket-workflow report`), with what to do. While GitHub is not reachable
# (a `git ls-remote` of the remote fails; RELEASE_REACH is another probe), a create, an upload or a publish that fails
# is tried again every minute (RELEASE_WAIT seconds), with no limit, as the runner's push.
# PR_WATCH_LOCAL_REMOTES_ONLY=1 refuses a remote that is not a local folder (the test sandbox).
set -euo pipefail
cd "$(dirname "$0")/.."
VERSION=""; DRY=0; DMG=1; PRE=0; PROMOTE=0; RESUME=0; AT_HEAD=0
for arg in "$@"; do
  case "$arg" in
    --dry-run) DRY=1 ;;
    --no-dmg) DMG=0 ;;
    --prerelease) PRE=1 ;;
    --promote) PROMOTE=1 ;;
    --resume) RESUME=1 ;;
    --at-head) AT_HEAD=1 ;;
    -h|--help) awk 'NR > 1 && /^#/ { sub(/^# ?/, ""); print; next } NR > 1 { exit }' "$0"; exit 0 ;;
    -*) echo "unknown option $arg (see bin/release.sh --help)"; exit 2 ;;
    *) VERSION=$arg ;;
  esac
done
[ -n "$VERSION" ] || { echo "usage: bin/release.sh vX.Y.Z [--dry-run] [--no-dmg] [--prerelease] [--resume]
       bin/release.sh --promote vX.Y.Z [--dry-run]"; exit 2; }
[ $PRE = 0 ] || [ $PROMOTE = 0 ] || { echo "--prerelease and --promote: one or the other"; exit 2; }
[ $PROMOTE = 0 ] || [ $RESUME = 0 ] || { echo "--promote and --resume: one or the other"; exit 2; }
say()  { echo "• $*"; }
fail() { echo "✗ $*" >&2; exit 1; }
report() {   # a release or DMG step that failed also goes to the dashboard's Errors panel: <what failed> <fix> [<log file>]
  local prw=${PRW:-"/Applications/PR Watch.app/Contents/Resources/pr-watch/bin/ticket-workflow"}
  [ -x "$prw" ] || prw=bin/ticket-workflow
  [ -x "$prw" ] || prw=bin/prw
  [ -x "$prw" ] || return 0
  "$prw" report "Release $VERSION: $1" --detail "$2${3:+ (log: $3)}" > /dev/null 2>&1 || true
}
prw_dev() {   # the dev CLI that talks to the GitHub REST API with the Keychain token
  if [ -n "${PRW_DEV:-}" ]; then
    [ -x "$PRW_DEV" ] || fail "PRW_DEV is not executable: $PRW_DEV"
    echo "$PRW_DEV"; return 0
  fi
  if command -v prw-dev > /dev/null 2>&1; then
    command -v prw-dev; return 0
  fi
  if [ -x ../pr-watch-dev/dev/board-window/target/release/prw-dev ]; then
    echo "../pr-watch-dev/dev/board-window/target/release/prw-dev"; return 0
  fi
  local common
  common=$(git rev-parse --path-format=absolute --git-common-dir 2>/dev/null || true)
  if [ -n "$common" ] && [ -x "$(dirname "$common")/../pr-watch-dev/dev/board-window/target/release/prw-dev" ]; then
    echo "$(dirname "$common")/../pr-watch-dev/dev/board-window/target/release/prw-dev"; return 0
  fi
  fail "prw-dev is not found: install prw-dev on PATH or set PRW_DEV"
}
remote_tags() {   # the v* tags on $remote
  (git ls-remote --tags --refs "$remote" 'refs/tags/v*' 2>/dev/null || true) \
    | awk '{ sub(/^refs\/tags\//, "", $2); print $2 }'
}
newest_tag() {   # the newest vX.Y.Z tag on $upstream or $remote, none when there is none
  { git tag --merged "$upstream" -l 'v*' 2>/dev/null || true; remote_tags; } \
    | awk -F'[v.]' '/^v[0-9]+\.[0-9]+\.[0-9]+$/ { printf "%06d%06d%06d %s\n", $2, $3, $4, $0 }' \
    | sort -u | tail -n 1 | cut -d' ' -f2
}
version_key() { echo "${1#v}" | awk -F. '{ printf "%06d%06d%06d", $1, $2, $3 }'; }
check_version() {   # why $VERSION cannot be the next release: not vX.Y.Z, on $upstream or $remote, not newer than every release tag
  [[ $VERSION =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]] || fail "${VERSION:-no version}: a release is named like v1.2.0"
  if git ls-remote --exit-code --tags "$remote" "refs/tags/$VERSION" > /dev/null 2>&1 \
    || git tag --merged "$upstream" -l "$VERSION" 2>/dev/null | grep -qxF "$VERSION"; then
    fail "$VERSION exists already"
  fi
  local newest; newest=$(newest_tag)
  [ -z "$newest" ] || [[ "$(version_key "$VERSION")" > "$(version_key "$newest")" ]] \
    || fail "$VERSION is not newer than $newest, the newest release"
  return 0
}
unreleased() {   # the notes under CHANGELOG.md's first heading, which must be "## Unreleased" and say something
  local first; first=$(grep -m 1 '^## ' CHANGELOG.md || true)
  [[ $first =~ ^##[[:space:]]+Unreleased[[:space:]]*$ ]] \
    || fail 'CHANGELOG.md does not start with a "## Unreleased" section: add the changes there'
  local notes
  notes=$(awk 'found && /^## / { exit } found { print } /^##[ \t]+Unreleased[ \t]*$/ && !found { found = 1 }' CHANGELOG.md | sed '/./,$!d')
  [ -n "$(echo "$notes" | tr -d '[:space:]')" ] || fail 'the "## Unreleased" section of CHANGELOG.md is empty'
  echo "$notes"
}
cut_section() {   # "## Unreleased" moves to changelog/$VERSION.md under "## $VERSION · <today>"; CHANGELOG.md keeps one line for it under its month
  local day month titles
  day=$(date +%Y-%m-%d); month=${day%-*}
  mkdir -p changelog
  { echo "## $VERSION · $day"
    awk 'found && /^## / { exit } found { print } /^##[ \t]+Unreleased[ \t]*$/ && !found { found = 1 }' CHANGELOG.md \
      | awk '{ line[NR] = $0 } END { n = NR; while (n > 0 && line[n] ~ /^[ \t]*$/) n--; for (i = 1; i <= n; i++) print line[i] }'
  } > "changelog/$VERSION.md"
  titles=$(awk '/^### / { sub(/^### /, ""); printf "%s%s", sep, $0; sep = "; " }' "changelog/$VERSION.md")
  # the line goes in by the environment: awk -v would read a backslash in a title as an escape
  LINE="- [$VERSION](changelog/$VERSION.md) · $day${titles:+ · $titles}" awk -v month="$month" '
    function put() { if (!placed) { print "## " month; print ""; print ENVIRON["LINE"]; print ""; placed = 1 } }
    !cut && /^##[ \t]+Unreleased[ \t]*$/ { cut = 1; skipping = 1; next }
    skipping && /^## / { skipping = 0 }
    skipping { next }
    cut && !placed && $0 == "## " month { print; print ""; print ENVIRON["LINE"]; placed = 1; after = 1; next }
    after && /^[ \t]*$/ { after = 0; next }
    cut && !placed && /^## / { put() }
    { after = 0; print }
    END { if (cut && !placed) { print "## " month; print ""; print ENVIRON["LINE"] } }
  ' CHANGELOG.md > CHANGELOG.md.cut && mv CHANGELOG.md.cut CHANGELOG.md
}
place() {   # host/owner/repo of a GitHub remote's address; fails for a folder on this computer
  local address=$1 host path
  if [[ $address == *://* ]]; then address=${address#*://}; host=${address%%/*}; path=${address#*/}
  elif [[ $address == *:* && $address != /* ]]; then host=${address%%:*}; path=${address#*:}
  else return 1; fi
  host=${host##*@}; host=${host%%:*}; path=${path%.git}; path=${path#/}; path=${path%/}
  [[ -n $host && $path =~ ^[^/]+/[^/]+$ ]] || return 1
  echo "$host/$path"
}

if [ $PROMOTE = 1 ]; then                    # a beta whose full tests passed: a full release, for every install
  [[ $VERSION =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]] || fail "$VERSION: a release is named like v1.2.0"
  PRW_DEV_BIN=$(prw_dev)
  promote=("$PRW_DEV_BIN" run github-release edit "$VERSION" --prerelease=false --latest)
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

NOTES=""; DIST=""; BASE=""; PUSHED=0; TAGGED=0
cleanup() {
  [ -z "$NOTES" ] || rm -f "$NOTES"
  [ -z "$DIST" ] || rm -rf "$DIST"
  if [ -n "$BASE" ] && [ "$PUSHED" = 0 ]; then
    git merge --abort > /dev/null 2>&1 || true
    [ "$TAGGED" = 0 ] || git tag -d "$VERSION" > /dev/null 2>&1 || true
    git reset --quiet --hard "$BASE" > /dev/null 2>&1 || true
    rm -f "changelog/$VERSION.md"
  fi
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

NOTES=$(mktemp "${TMPDIR:-/tmp}/pr-watch-release.XXXXXX")
setup_github_and_dist() {
  repo_args=()
  case "$url" in                               # the host the release goes to, and the repo there
    /*|file://*) host=${PRW_GITHUB_HOST:-github.com} ;;  # a local folder (the test sandbox): github.com by default
    *) PR_WATCH_UPSTREAM=$(place "$url") \
         || fail "cannot tell the GitHub host and repo of $remote ($url)"
       export PR_WATCH_UPSTREAM
       host=${PR_WATCH_UPSTREAM%%/*}
       repo_args=(--host "$host" --repo "${PR_WATCH_UPSTREAM#*/}") ;;   # the app built below takes its updates there
  esac
  PRW_DEV_BIN=$(prw_dev)
  "$PRW_DEV_BIN" run github-release auth --host "$host" >/dev/null 2>&1 \
    || fail "no working GitHub token for $host in the Keychain (pr-watch-github), so it cannot publish the release"
  say "GitHub token for $host is valid"
  if [ $DMG = 1 ]; then
    command -v cargo > /dev/null || [ -x "${CARGO:-$HOME/.cargo/bin/cargo}" ] \
      || fail "no cargo to build the desktop app's binaries: install Rust from https://rustup.rs (or --no-dmg)"
  fi
  DIST=$(mktemp -d "${TMPDIR:-/tmp}/pr-watch-dist.XXXXXX")
}
run_bundle() {
  if [ -n "${PRW_BUNDLE:-}" ]; then
    "$PRW_BUNDLE" "$@"
  else
    local cargo=${CARGO:-$HOME/.cargo/bin/cargo}
    "$cargo" run --release --locked -p prw-bundle -- "$@"
  fi
}
build_here() {   # both editions of this copy as it is now, into $DIST
  run_bundle --version "$VERSION" --out "$DIST" > "$DIST/build.log" 2>&1 || {
    tail -5 "$DIST/build.log" >&2
    report "the desktop app did not build" "Nothing is released. Fix what the build says (its log is the detail), \
then run bin/release.sh again; or release with --no-dmg." "$DIST/build.log"
    return 1
  }
  run_bundle --plus --version "$VERSION" --out "$DIST" > "$DIST/build-plus.log" 2>&1 || {
    tail -5 "$DIST/build-plus.log" >&2
    report "the Plus edition did not build" "Nothing is released. Fix what the build says (its log is the detail), \
then run bin/release.sh again; or release with --no-dmg." "$DIST/build-plus.log"
    return 1
  }
}
fetch_from_github() {   # the files GitHub built from HEAD, into $DIST: 0 they are there, 3 this Mac builds them, 1 a stop
  local said code=0
  said=$("$PRW_DEV_BIN" run release-build "$VERSION" --out "$DIST") || code=$?
  [ -z "$said" ] || say "$said" >&2
  case $code in
    0) return 0 ;;
    2|3) return 3 ;;                               # 3: the switch is off; 2: a prw-dev from before this command
    129|130|143) return 1 ;;                       # HUP, INT, TERM: no build here after a stop
  esac
  say "GitHub did not build the files, so this Mac does" >&2
  report "GitHub did not build the files, so this Mac does" "${said:-release-build ended with $code and said nothing}"
  return 3
}
build() {    # the files of this copy as it is now, into $DIST, from GitHub or built here: prints the base app DMG's path
  local source=3
  [ $DRY = 1 ] || { source=0; fetch_from_github || source=$?; }
  case $source in
    0) ;;
    3) build_here || return 1 ;;
    *) return 1 ;;
  esac
  local f                                          # a release no updater can take is never cut
  for f in "PR-Watch-$VERSION.dmg" "PR-Watch-$VERSION.dmg.sha256" "PR-Watch-$VERSION.zip" "PR-Watch-$VERSION.zip.sha256" \
           "PR-Watch-Plus-$VERSION.dmg" "PR-Watch-Plus-$VERSION.dmg.sha256" "PR-Watch-Plus-$VERSION.zip" "PR-Watch-Plus-$VERSION.zip.sha256" \
           "pr-watch-$VERSION" "pr-watch-$VERSION.sha256" "ticket-workflow-$VERSION" "ticket-workflow-$VERSION.sha256"; do
    [ -s "$DIST/$f" ] || { echo "the build made no $f, which the updater looks for" >&2; return 1; }
  done
  echo "$DIST/PR-Watch-$VERSION.dmg"
}
take_back() {
  local code=${3:-1}
  git merge --abort >/dev/null 2>&1 || true
  [ "$TAGGED" = 0 ] || git tag -d "$VERSION" >/dev/null 2>&1 || true
  git reset --quiet --hard "$BASE"
  rm -f "changelog/$VERSION.md"
  BASE=""
  echo "✗ $1, so nothing is released; the commit and the tag $VERSION are taken back here.
$2" >&2
  exit "$code"
}
stop_cut() {
  if [ -n "$BASE" ] && [ "$PUSHED" = 0 ]; then
    take_back "$@"
  fi
  local code=${3:-1}
  echo "✗ $1
$2" >&2
  exit "$code"
}
update_sign_key() {   # optional Ed25519 private key for signing .sha256 files (env var or macOS Keychain)
  if [ -n "${PR_WATCH_UPDATE_SIGN_KEY:-}" ]; then
    printf '%s' "$PR_WATCH_UPDATE_SIGN_KEY"
    return 0
  fi
  if [ "${PR_WATCH_LOCAL_REMOTES_ONLY:-}" != 1 ] || [ "${PR_WATCH_UPDATE_SIGN_KEYCHAIN:-}" = 1 ]; then
    if command -v security > /dev/null 2>&1; then
      security find-generic-password \
        -s "${PR_WATCH_UPDATE_SIGN_SERVICE:-pr-watch-update-sign-key}" \
        -a "${PR_WATCH_UPDATE_SIGN_ACCOUNT:-release}" \
        -w 2>/dev/null || true
    fi
  fi
}
sign_checksums() {   # signs each .sha256 in $DIST when a local signing key is configured
  sigs=()
  local key sha_files=() f
  key=$(update_sign_key)
  [ -n "$key" ] || return 0
  for f in "$DIST"/*"$VERSION"*.sha256; do
    [ -s "$f" ] || continue
    sha_files+=("$f")
  done
  [ ${#sha_files[@]} -gt 0 ] || return 0
  PR_WATCH_UPDATE_SIGN_KEY="$key" run_bundle --sign "${sha_files[@]}" > "$DIST/sign.log" 2>&1 || {
    tail -5 "$DIST/sign.log" >&2
    stop_cut "the checksums were not signed" "Fix PR_WATCH_UPDATE_SIGN_KEY or the Keychain entry, then run bin/release.sh again"
  }
  for f in "${sha_files[@]}"; do
    [ -s "$f.sig" ] || stop_cut "the checksums were not signed" "missing $f.sig after signing"
    sigs+=("$f.sig")
  done
  say "signed ${#sigs[@]} checksum files"
}
build_and_scan() {
  dmg=$(build) || stop_cut "the desktop app did not build (the lines above)" "Fix it, or release with --no-dmg"
  plus_dmg="$DIST/PR-Watch-Plus-$VERSION.dmg"
  pr_watch="$DIST/pr-watch-$VERSION"
  ticket_wf="$DIST/ticket-workflow-$VERSION"
  symbols=()
  for s in "$pr_watch.dSYM.zip" "$ticket_wf.dSYM.zip"; do
    [ ! -s "$s" ] || symbols+=("$s")
  done
  say "built $(basename "$dmg"), $(basename "$plus_dmg"), $(basename "$pr_watch") and $(basename "$ticket_wf")"
  sign_checksums
  # this Mac's own reader of built files, when there is one: what it finds must not be published. Its last line says what and where.
  # The files with the version in their name are the ones uploaded below; the logs beside them stay here.
  scan=${RELEASE_SCAN:-$HOME/.pr-watch-dev/release-scan}
  if [ -x "$scan" ]; then
    said=$("$scan" "$DIST"/*"$VERSION"* 2>&1 | tail -n 1) \
      || stop_cut "the scan of the built files stopped it" "${said:-it said nothing}" 3
    say "the built files are clean: $said"
  fi
}
reachable() {   # one probe: the remote answers
  bash -c "${RELEASE_REACH:-git ls-remote --quiet \"\$0\" HEAD}" "$remote" > /dev/null 2>&1
}
through_outage() {   # a GitHub call: while it fails and GitHub is not reachable, it is tried again, with no limit
  local told=0
  until "$@"; do
    ! reachable || return 1
    [ $told = 1 ] || say "GitHub is not reachable: trying again every 1 min"
    told=1; sleep "${RELEASE_WAIT:-60}"
  done
}
asked=0
create_release() {   # a later try that finds the release: the first call reached GitHub and only its answer was lost
  [ $asked = 0 ] || ! "$PRW_DEV_BIN" run github-release view "$VERSION" ${repo_args[@]+"${repo_args[@]}"} > /dev/null 2>&1 || return 0
  asked=1; "$PRW_DEV_BIN" run github-release create "$VERSION" "${create[@]}" ${repo_args[@]+"${repo_args[@]}"}
}
ensure_release_created() {
  create=(--title "$VERSION" --notes-file "$NOTES")
  [ $DMG = 0 ] || create+=(--draft)                  # published once its DMG is attached
  [ $PRE = 0 ] || create+=(--prerelease)             # a beta: only installs with Beta updates on take it
  asked=0
  through_outage create_release || {
    attach="" beta=""                                # app installs see it only with its DMG
    [ $DMG = 0 ] || attach="
  $PRW_DEV_BIN run github-release upload $VERSION $dmg $dmg.sha256 ${dmg%.dmg}.zip ${dmg%.dmg}.zip.sha256 $plus_dmg $plus_dmg.sha256 ${plus_dmg%.dmg}.zip ${plus_dmg%.dmg}.zip.sha256 $pr_watch $pr_watch.sha256 $ticket_wf $ticket_wf.sha256"
    [ $PRE = 0 ] || beta=" --prerelease"             # by hand too: a beta, or every install takes it untested
    report "github-release create failed" "The tag is pushed; app installs wait for the release$([ $DMG = 1 ] && echo " and \
its DMG"), and so do git checkouts that read the release list. Make it by hand with the commands bin/release.sh printed."
    fail "github-release create failed. The tag is pushed; publish its notes by hand:
  $PRW_DEV_BIN run github-release create $VERSION --notes-file changelog/$VERSION.md$beta$attach"
  }
}
upload_and_publish() {
  through_outage "$PRW_DEV_BIN" run github-release upload "$VERSION" --clobber \
    ${repo_args[@]+"${repo_args[@]}"} \
    "$dmg" "$dmg.sha256" "${dmg%.dmg}.zip" "${dmg%.dmg}.zip.sha256" \
    "$plus_dmg" "$plus_dmg.sha256" "${plus_dmg%.dmg}.zip" "${plus_dmg%.dmg}.zip.sha256" \
    "$pr_watch" "$pr_watch.sha256" \
    "$ticket_wf" "$ticket_wf.sha256" \
    ${symbols[@]+"${symbols[@]}"} \
    ${sigs[@]+"${sigs[@]}"} || {   # --clobber: a failed try's files
    report "the DMG was not attached, so it is still a draft" "Attach it and publish it by hand, with the two commands \
bin/release.sh printed."
    fail "the DMG was not attached, so $VERSION is still a draft; attach it and publish it by hand:
  cargo run --release --locked -p prw-bundle -- --version $VERSION && cargo run --release --locked -p prw-bundle -- --plus --version $VERSION && $PRW_DEV_BIN run github-release upload $VERSION dist/$(basename "$dmg") dist/$(basename "$dmg").sha256 dist/PR-Watch-$VERSION.zip dist/PR-Watch-$VERSION.zip.sha256 dist/$(basename "$plus_dmg") dist/$(basename "$plus_dmg").sha256 dist/PR-Watch-Plus-$VERSION.zip dist/PR-Watch-Plus-$VERSION.zip.sha256 dist/pr-watch-$VERSION dist/pr-watch-$VERSION.sha256 dist/ticket-workflow-$VERSION dist/ticket-workflow-$VERSION.sha256
  $PRW_DEV_BIN run github-release edit $VERSION --draft=false"
  }
  say "attached $(basename "$dmg"), $(basename "${dmg%.dmg}.zip"), $(basename "$plus_dmg"), $(basename "${plus_dmg%.dmg}.zip"), $(basename "$pr_watch"), $(basename "$ticket_wf") and their .sha256"
  through_outage "$PRW_DEV_BIN" run github-release edit "$VERSION" --draft=false ${repo_args[@]+"${repo_args[@]}"} > /dev/null || {
    report "it is still a draft" "Publish it by hand: $PRW_DEV_BIN run github-release edit $VERSION --draft=false"
    fail "$VERSION is still a draft; publish it by hand: $PRW_DEV_BIN run github-release edit $VERSION --draft=false"
  }
}

if [ $RESUME = 1 ]; then
  [[ $VERSION =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]] || fail "${VERSION:-no version}: a release is named like v1.2.0"
  git fetch --quiet --no-tags "$remote" "+refs/heads/$branch:refs/remotes/$upstream" '+refs/tags/v*:refs/tags/v*' \
    || fail "could not fetch $upstream"
  git ls-remote --exit-code --tags "$remote" "refs/tags/$VERSION" > /dev/null 2>&1 \
    || fail "$VERSION is not a tag on $remote"
  [ "$(git rev-parse HEAD)" = "$(git rev-parse "$VERSION^{commit}")" ] \
    || fail "HEAD is not at tag $VERSION"
  PUSHED=1
  setup_github_and_dist
  view_out=""
  view_state=""
  view_resume() {
    : > "$DIST/view.err"
    if view_out=$("$PRW_DEV_BIN" run github-release view "$VERSION" ${repo_args[@]+"${repo_args[@]}"} 2>"$DIST/view.err"); then
      view_state=found
      return 0
    fi
    if grep -q "not found" "$DIST/view.err"; then
      view_state=missing
      return 0
    fi
    return 1
  }
  through_outage view_resume || fail "github-release view failed for $VERSION: $(cat "$DIST/view.err")"
  if [ "$view_state" = found ] && [[ "$view_out" == *" published "* && "$view_out" != *"missing"* ]]; then
    say "$VERSION is already published: $view_out"
    exit 0
  fi
  if [ "$view_state" = missing ]; then
    [ -f "changelog/$VERSION.md" ] || fail "changelog/$VERSION.md is missing for $VERSION"
    sed '1{/^## /d;}' "changelog/$VERSION.md" | sed '/./,$!d' > "$NOTES"
  fi
  if [ $DRY = 1 ]; then
    if [ $DMG = 1 ]; then
      dmg=$(build) || fail "the desktop app did not build (the lines above)"
      plus_dmg="$DIST/PR-Watch-Plus-$VERSION.dmg"
      say "the desktop apps build: $(basename "$dmg") and $(basename "$plus_dmg")"
    fi
    say "dry run, every check passed. Resuming $VERSION would now:"
    if [ "$view_state" = missing ]; then
      echo "  run prw-dev run github-release create $VERSION$([ $PRE = 1 ] && echo " as a pre-release (beta)")$([ $DMG = 1 ] && echo " as a draft") with notes from changelog/$VERSION.md"
    fi
    if [ $DMG = 1 ]; then
      echo "  attach the DMGs ($(basename "$dmg"), $(basename "$plus_dmg")), zips, pr-watch-$VERSION, ticket-workflow-$VERSION and their .sha256 (prw-dev run github-release upload --clobber), then publish it (prw-dev run github-release edit --draft=false)"
    else
      echo "  publish $VERSION (prw-dev run github-release edit --draft=false)"
    fi
    exit 0
  fi
  if [ "$view_state" = missing ]; then
    dmg="$DIST/PR-Watch-$VERSION.dmg"; plus_dmg="$DIST/PR-Watch-Plus-$VERSION.dmg"; pr_watch="$DIST/pr-watch-$VERSION"; ticket_wf="$DIST/ticket-workflow-$VERSION"
    ensure_release_created
  fi
  if [ $DMG = 1 ]; then
    build_and_scan
    upload_and_publish
  else
    through_outage "$PRW_DEV_BIN" run github-release edit "$VERSION" --draft=false ${repo_args[@]+"${repo_args[@]}"} > /dev/null || {
      report "it is still a draft" "Publish it by hand: $PRW_DEV_BIN run github-release edit $VERSION --draft=false"
      fail "$VERSION is still a draft; publish it by hand: $PRW_DEV_BIN run github-release edit $VERSION --draft=false"
    }
  fi
  say "released $VERSION$([ $PRE = 1 ] && echo " as a pre-release (beta): bin/release.sh --promote $VERSION once its tests pass")"
  exit 0
fi

level || { [ $AT_HEAD = 1 ] && git merge-base --is-ancestor HEAD "$upstream"; } \
  || fail "this copy is not level with $upstream: a release is cut from what is pushed (push, or git pull --ff-only)"

check_version
unreleased > "$NOTES"                                      # the version and the changelog section
say "$VERSION: new, and CHANGELOG.md has its section"

setup_github_and_dist

cargo=${CARGO:-$HOME/.cargo/bin/cargo}
tests=${RELEASE_TESTS:-"\"$cargo\" nextest run && \"$cargo\" test --doc"}
say "running the tests: $tests"
bash -c "$tests" || fail "the tests failed: no release"
if [ $AT_HEAD = 0 ] && ! level; then   # main moved during the tests: by notes only (files that never ship), the release goes on
  moved=$(git diff --name-only HEAD "$upstream")
  git merge-base --is-ancestor HEAD "$upstream" && [ -n "$moved" ] \
    && ! grep -qvE '^WORK\.md$' <<< "$moved" \
    && git merge --quiet --ff-only "$upstream" \
    || fail "$upstream moved while the tests ran: git pull --ff-only, then run it again"
  say "$upstream moved by notes only ($(echo "$moved" | wc -l | tr -d ' ') files): the release goes on top of it"
fi

if [ $DRY = 1 ]; then
  if [ $DMG = 1 ]; then
    dmg=$(build) || fail "the desktop app did not build (the lines above)"
    plus_dmg="$DIST/PR-Watch-Plus-$VERSION.dmg"
    say "the desktop apps build: $(basename "$dmg") and $(basename "$plus_dmg")"
  fi
  say "dry run, every check passed. A release would now:"
  echo "  move \"## Unreleased\" of CHANGELOG.md to changelog/$VERSION.md as \"## $VERSION · $(date +%Y-%m-%d)\", and add the release's line to CHANGELOG.md"
  echo "  commit that as \"Release $VERSION\", tag it $VERSION$([ $DMG = 1 ] && echo ", build the DMGs from it"), push the commit and the tag to $upstream"
  echo "  run prw-dev run github-release create $VERSION$([ $PRE = 1 ] && echo " as a pre-release (beta)")$([ $DMG = 1 ] && echo " as a draft") with these notes:"
  sed 's/^/    /' "$NOTES"
  [ $DMG = 0 ] || echo "  attach the DMGs ($(basename "$dmg"), $(basename "$plus_dmg")), zips, pr-watch-$VERSION, ticket-workflow-$VERSION and their .sha256 (prw-dev run github-release upload), then publish it (prw-dev run github-release edit)"
  exit 0
fi
BASE=$(git rev-parse HEAD)
unreleased > "$NOTES"
cut_section
git add -- CHANGELOG.md "changelog/$VERSION.md"
git commit --quiet -m "Release $VERSION"
push_release() {
  local try=0
  while ! git push --quiet --atomic "$remote" "HEAD:refs/heads/$branch" "refs/tags/$VERSION"; do
    [ $AT_HEAD = 1 ] && [ $try -lt 5 ] || return 1
    try=$((try + 1))
    git fetch --quiet --no-tags "$remote" "+refs/heads/$branch:refs/remotes/$upstream" || return 1
    ! git merge-base --is-ancestor "$upstream" HEAD \
      && git merge-base --is-ancestor "$BASE" "$upstream" \
      || return 1
    git reset --quiet --hard "$upstream" || return 1
    git merge --quiet --no-edit -m "Merge release $VERSION into $upstream" "$VERSION^{commit}" || return 1
  done
}
if [ $DMG = 1 ]; then
  build_and_scan
fi
git tag -d "$VERSION" >/dev/null 2>&1 || true
TAGGED=1
git tag -a "$VERSION" -m "Release $VERSION"
push_release \
  || take_back "the push failed" "If $upstream moved meanwhile: git pull --ff-only, then run it again"
PUSHED=1
say "pushed $VERSION to $upstream"
ensure_release_created
if [ $DMG = 1 ]; then
  upload_and_publish
fi
say "released $VERSION$([ $PRE = 1 ] && echo " as a pre-release (beta): bin/release.sh --promote $VERSION once its tests pass")"
say "with the repo variable RELEASE_BUILDS set to on, GitHub builds the files (.github/workflows/release-build.yml) and this Mac fetches, scans and publishes them"
true
