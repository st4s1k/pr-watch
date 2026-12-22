#!/bin/bash
# Builds the desktop app (the egui window of pr-watch-app, crates/app + crates/window; no Xcode project, no Swift) and, for a release, its DMG.
#   bin/build-app.sh [--plus | --reviews-only | --dev] [--version vX.Y.Z] [--out DIR] [--arch "arm64 x86_64"] [--no-dmg]
#       the app of a release: <out>/PR Watch.app (out: dist/ by default), built reviews-only (--no-default-features);
#       --plus builds PR Watch Plus.app (full workflow), --dev builds PR Watch (Dev).app. Its program, Contents/MacOS/PR Watch, is
#       pr-watch-app: started with no word it runs the single-process app. The app also carries
#       pr-watch, ticket-workflow and the session host (bin/pr-watch, bin/ticket-workflow and bin/pr-watch-session) and the
#       files they read (skills-prw, ...; no Python and no shell script) in Contents/Resources/pr-watch, its
#       version in the VERSION file there and the repo it takes updates from (host/owner/repo) in UPSTREAM. Then
#       <out>/PR-Watch-vX.Y.Z.dmg (the app and an Applications link: drag one onto the other), checked to open
#       (hdiutil verify; a broken one stops the build) and PR-Watch-vX.Y.Z.dmg.sha256; the last line printed is the
#       SHA-256. The version is this copy's by default (v1.2.0, v1.2.0+3 or a commit); Intel and Apple silicon.
#       bin/pr-watch and bin/ticket-workflow are built by cargo for each CPU and signed in the app; <out>/pr-watch-vX.Y.Z,
#       <out>/ticket-workflow-vX.Y.Z and their .sha256 are those same files, for bin/release.sh to attach. No cargo: the
#       build stops (install Rust from https://rustup.rs).
#   bin/build-app.sh --link <path>.app
#       the app of this git checkout: it runs the checkout's own files with its config
#       (~/.pr-watch/config.json, or $PR_WATCH_CONFIG). This Mac's CPU only, no DMG. The checkout's tools and session host
#       are built here with cargo into its bin/ (signed ad hoc); the app's first start runs switch/old-files cleanup
#       once. The old app is swapped out only once the new one is built. The programs carry
#       the release they were built from; the app's updater runs this again when the checkout has another one.
#   bin/build-app.sh --list
#       the files a release app carries from this copy, one a line, and nothing is built.
#   bin/build-app.sh --compile [--plus | --reviews-only | --dev] [--version vX.Y.Z] [--arch "arm64 x86_64"]
#       only the cargo builds of that app, into <target>/<triple>/release; no app is made, and no Mac tool is needed. To make
#       the app out of them: the same words without --compile, CARGO=/usr/bin/true and CARGO_TARGET_DIR=<target>.
# Signing: PR_WATCH_SIGN_IDENTITY (a "Developer ID Application: ..." identity in the keychain) signs the app with the
# hardened runtime, and the DMG; without it the app is signed ad hoc (macOS then asks once: Open Anyway).
# Notarizing, only when signed: PR_WATCH_NOTARY_PROFILE (a `notarytool store-credentials` profile), or
# PR_WATCH_NOTARY_APPLE_ID + PR_WATCH_NOTARY_PASSWORD (an app-specific password) + PR_WATCH_NOTARY_TEAM_ID.
# PR_WATCH_UPSTREAM (host/owner/repo) replaces the repo read from the origin remote. CARGO replaces cargo.
set -euo pipefail
REPO_DIR=$(cd "$(dirname "$0")/.." && pwd)
TARGET_DIR=${CARGO_TARGET_DIR:-$REPO_DIR/target}
NAME="PR Watch"
EXECUTABLE="PR Watch"
PREFIX="PR-Watch"
DEV=0
PLUS=0
REVIEWS_ONLY=0
VERSION=""; OUT="$REPO_DIR/dist"; ARCHS="arm64 x86_64"; DMG=1; LINK=""; LIST=0; COMPILE=0
while [ $# -gt 0 ]; do
  case "$1" in
    --dev) DEV=1 ;;
    --plus) PLUS=1 ;;
    --reviews-only) REVIEWS_ONLY=1 ;;
    --version) VERSION=${2:?--version needs vX.Y.Z}; shift ;;
    --out) OUT=${2:?--out needs a folder}; shift ;;
    --arch) ARCHS=${2:?--arch needs arm64, x86_64 or both}; shift ;;
    --no-dmg) DMG=0 ;;
    --link) LINK=${2:?--link needs the path of the app}; shift ;;
    --list) LIST=1 ;;
    --compile) COMPILE=1 ;;
    -h|--help) awk 'NR > 1 && /^#/ { sub(/^# ?/, ""); print; next } NR > 1 { exit }' "$0"; exit 0 ;;
    *) echo "unknown option $1 (see bin/build-app.sh --help)"; exit 2 ;;
  esac
  shift
done
if [ $((DEV + PLUS + REVIEWS_ONLY)) -gt 1 ]; then
  echo "choose at most one of --dev, --plus, or --reviews-only" >&2
  exit 2
fi
IDENTITY=${PR_WATCH_SIGN_IDENTITY:-}
if [ $DEV = 1 ]; then
  NAME="PR Watch (Dev)"
  EXECUTABLE="PR Watch (Dev)"
  PREFIX="PR-Watch-Dev"
elif [ $PLUS = 1 ]; then
  NAME="PR Watch Plus"
  EXECUTABLE="PR Watch Plus"
  PREFIX="PR-Watch-Plus"
fi
say()  { echo "• $*"; }
fail() { echo "✗ $*" >&2; exit 1; }

# What a release app carries from this copy (tracked or new, as they are here; never config.json or state): the files
# prw reads. No script (the shell scripts and the Python of the old app stay in the repo), no test of a plugin (the tests skill, skills-prw/prw-tests/, ships).
release_files() {
  (cd "$REPO_DIR" && git ls-files -z --cached --others --exclude-standard -- skills-prw \
      config.example.json CHANGELOG.md changelog LICENSE-MIT LICENSE-APACHE) |
    while IFS= read -r -d '' file; do
      case "$file" in skills-prw/prw-tests/*) ;; */tests/*|*.sh) continue ;; esac
      [ -e "$REPO_DIR/$file" ] && printf '%s\0' "$file"
    done
}
if [ $LIST = 1 ]; then release_files | tr '\0' '\n'; exit 0; fi

# pr-watch-app, pr-watch, ticket-workflow and the session host for each CPU in $1 (a list), in $TARGET_DIR/<triple>/release
compile_prw() {
  local archs=$1 cargo triple
  cargo=${CARGO:-$(command -v cargo || echo "$HOME/.cargo/bin/cargo")}
  [ -x "$cargo" ] || fail "no cargo: install Rust from https://rustup.rs"
  # The programs and their symbols show this machine's folders as /pr-watch, /cargo and /rustup (the same flags for every edition).
  # CFLAGS does the same for the C code of the crates (sqlite): rustc's flag does not reach clang.
  # RUSTFLAGS in the environment makes cargo ignore build.rustflags of any config.toml, so its words stay in front of ours.
  local remaps=("--remap-path-prefix=$REPO_DIR=/pr-watch" "--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo" "--remap-path-prefix=${RUSTUP_HOME:-$HOME/.rustup}=/rustup")
  local flags=("RUSTFLAGS=${RUSTFLAGS:+$RUSTFLAGS }${remaps[*]}" "CFLAGS=${CFLAGS:+$CFLAGS }-ffile-prefix-map=$REPO_DIR=/pr-watch -ffile-prefix-map=${CARGO_HOME:-$HOME/.cargo}=/cargo")
  [ -z "${CARGO_ENCODED_RUSTFLAGS:-}" ] || flags+=("CARGO_ENCODED_RUSTFLAGS=$CARGO_ENCODED_RUSTFLAGS$(printf '\x1f%s' "${remaps[@]}")")
  for arch in $archs; do
    case "$arch" in arm64) triple=aarch64-apple-darwin ;; x86_64) triple=x86_64-apple-darwin ;; *) fail "no Rust target for $arch" ;; esac
    local feature_flags=()
    if [ $DEV = 1 ]; then
      feature_flags=(--features dev)
    elif [ $PLUS = 0 ] && [ -z "$LINK" ]; then
      feature_flags=(--no-default-features)
    fi
    env "${flags[@]}" PRW_BUILT_FOR="$BUILT_FOR" CARGO_TARGET_DIR="$TARGET_DIR" "$cargo" build --release --locked -p prw-app -p pr-watch -p ticket-workflow -p prw-host ${feature_flags[@]+"${feature_flags[@]}"} --target "$triple" \
      --manifest-path "$REPO_DIR/Cargo.toml" \
      || fail "cargo failed (the lines above); both Mac targets: rustup target add aarch64-apple-darwin x86_64-apple-darwin"
  done
}

# What compile_prw left for each CPU in $1 (a list), as one file each in $2: lipo for both
join_prw() {
  local archs=$1 into=$2 triple name
  for name in pr-watch-app pr-watch ticket-workflow pr-watch-session; do
    local built=()
    for arch in $archs; do
      case "$arch" in arm64) triple=aarch64-apple-darwin ;; x86_64) triple=x86_64-apple-darwin ;; *) fail "no Rust target for $arch" ;; esac
      built+=("$TARGET_DIR/$triple/release/$name")
      # the dSYM's Relocations folder is dsymutil's note of the build output's own path: the copy drops it, the DWARF alone resolves symbols
      if [ $DEV = 0 ] && { [ "$name" = pr-watch ] || [ "$name" = ticket-workflow ]; } && [ -d "$TARGET_DIR/$triple/release/$name.dSYM" ]; then
        mkdir -p "$into/dSYM-$name/$arch" && ditto "$TARGET_DIR/$triple/release/$name.dSYM" "$into/dSYM-$name/$arch/$name.dSYM" &&
          rm -rf "$into/dSYM-$name/$arch/$name.dSYM/Contents/Resources/Relocations"
      fi
    done
    if [ ${#built[@]} = 1 ]; then cp "${built[0]}" "$into/$name"; else lipo -create -output "$into/$name" "${built[@]}"; fi
  done
}
# this copy's version: the newest release tag, "+N" for N commits after it (v1.2.0+3), or the commit with no tag yet
[ -n "$VERSION" ] || VERSION=$(git -C "$REPO_DIR" describe --tags --match 'v[0-9]*' --always 2>/dev/null |
  sed -E 's/-([0-9]+)-g[0-9a-f]+$/+\1/') || VERSION=v0.0.0
SHORT=$(sed -E 's/^v//; s/\+.*$//' <<<"$VERSION")
[[ "$SHORT" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || SHORT=0.0.0          # a commit: no release number yet

WORK=$(mktemp -d "${TMPDIR:-/tmp}/pr-watch-app.XXXXXX")
trap 'rm -rf "$WORK"' EXIT
BUILT_FOR=""
if [ -n "$LINK" ]; then
  ARCHS=$(uname -m); DMG=0
  BUILT_FOR=$(git -C "$REPO_DIR" describe --tags --abbrev=0 --match 'v[0-9]*' 2>/dev/null) || BUILT_FOR=""
  TITLE=$(basename "$LINK" .app); BUNDLE_ID=dev.prwatch.checkout
elif [ $DEV = 1 ]; then
  TITLE=$NAME; BUNDLE_ID=local.pr-watch.dev-edition
elif [ $PLUS = 1 ]; then
  TITLE=$NAME; BUNDLE_ID=dev.prwatch.plus
else
  TITLE=$NAME; BUNDLE_ID=dev.prwatch.app
fi
APP="$WORK/$TITLE.app"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"

# 1. pr-watch, ticket-workflow and the session host: one cargo build per CPU, then one file for both. A release carries
# them in the app (an app has no Rust to build them with); a checkout's app runs the ones in the checkout's bin/ (this Mac's CPU).
compile_prw "$ARCHS"
[ $COMPILE = 0 ] || exit 0
join_prw "$ARCHS" "$WORK"

# 1b. The app's own program is pr-watch-app: the one-process app with the egui window and background loops.
# Started by the system with no word it runs `window --app` (crates/app/src/runner.rs, by its name).
cp "$WORK/pr-watch-app" "$APP/Contents/MacOS/$EXECUTABLE"

# 2. Info.plist; the app of a checkout names the checkout and its config for the program the system starts (LSEnvironment)
sed -e "s|__NAME__|$TITLE|g" -e "s|__ID__|$BUNDLE_ID|g" -e "s|__EXECUTABLE__|$EXECUTABLE|g" -e "s|__SHORT_VERSION__|$SHORT|g" -e "s|__VERSION__|$SHORT|g" \
  "$REPO_DIR/crates/window/assets/Info.plist.template" > "$APP/Contents/Info.plist"
if [ -n "$LINK" ]; then
  plutil -insert LSEnvironment -dictionary "$APP/Contents/Info.plist"
  plutil -insert LSEnvironment.PRW_RELEASE_DIR -string "$REPO_DIR" "$APP/Contents/Info.plist"
  CONFIG=${PR_WATCH_CONFIG:-$HOME/.pr-watch/config.json}
  if [ "$CONFIG" != "$HOME/.pr-watch/config.json" ]; then   # only another one: the app finds ~/.pr-watch by itself
    plutil -insert LSEnvironment.PR_WATCH_CONFIG -string "$CONFIG" "$APP/Contents/Info.plist"
  fi
fi
plutil -lint -s "$APP/Contents/Info.plist"

# 3. The icon: pr-watch-app draws the .icns from the bundled SVG
"$WORK/pr-watch-app" window icon "$APP/Contents/Resources/AppIcon.icns" || fail "pr-watch-app could not draw the app icon"

# 4. A release carries a copy of the files the tools read (release_files), pr-watch, ticket-workflow and the session host
if [ -z "$LINK" ]; then
  RES="$APP/Contents/Resources/pr-watch"
  mkdir -p "$RES/bin"
  # through a file, not a pipe: the unpacking tar leaves at the end mark, and the packing one's last bytes then fail the build
  release_files | tar -C "$REPO_DIR" --null -T - -cf "$WORK/files.tar"
  tar -C "$RES" -xf "$WORK/files.tar"
  install -m 755 "$WORK/pr-watch" "$RES/bin/pr-watch"
  install -m 755 "$WORK/ticket-workflow" "$RES/bin/ticket-workflow"
  install -m 755 "$WORK/pr-watch-session" "$RES/bin/pr-watch-session"
  ln -sf ticket-workflow "$RES/bin/prw"                     # one release: sessions started before the split call bin/prw
  echo "$VERSION" > "$RES/VERSION"
  UPSTREAM=${PR_WATCH_UPSTREAM:-}
  if [ -z "$UPSTREAM" ]; then          # host/owner/repo of the origin remote: git@host:owner/repo(.git) or https://host/owner/repo(.git)
    UPSTREAM=$(git -C "$REPO_DIR" remote get-url origin 2>/dev/null |
      sed -E 's#^(ssh://)?(git@)?([^/:]+)[:/]([^/]+)/([^/]+)$#\3/\4/\5#; s#^https?://([^/]+)/([^/]+)/([^/]+)$#\1/\2/\3#; s#\.git$##') || UPSTREAM=""
    [[ "$UPSTREAM" =~ ^[^/]+/[^/]+/[^/]+$ ]] || UPSTREAM=""
  fi
  if [ -n "$UPSTREAM" ]; then echo "$UPSTREAM" > "$RES/UPSTREAM"
  else say "no GitHub origin remote: this app cannot look for updates (set PR_WATCH_UPSTREAM=host/owner/repo)"; fi
else                                                   # a checkout: tools and the host in its own bin/, where the app looks
  install -m 755 "$WORK/pr-watch" "$REPO_DIR/bin/pr-watch"
  install -m 755 "$WORK/ticket-workflow" "$REPO_DIR/bin/ticket-workflow"
  install -m 755 "$WORK/pr-watch-session" "$REPO_DIR/bin/pr-watch-session"
  ln -sf ticket-workflow "$REPO_DIR/bin/prw"
fi

# 4b. A release holds no folder of the machine that built it: its programs, files and symbols are read before anything is signed or packed.
if [ -z "$LINK" ]; then
  roots=("$APP")
  for symbols in "$WORK"/dSYM-*; do [ -d "$symbols" ] && roots+=("$symbols"); done
  needles=(-e "/Users/$(id -un)")
  [ -z "${HOME:-}" ] || [ "$HOME" = / ] || needles+=(-e "$HOME")
  found=$(grep -rlaF "${needles[@]}" "${roots[@]}" || true)
  found=${found%%$'\n'*}
  [ -z "$found" ] || fail "${found#"$WORK"/} holds a home folder path"
fi

# 5. Signed: Developer ID with the hardened runtime, or ad hoc; the tools and the host first, then the app that seals them
if [ -n "$LINK" ]; then bins=("$REPO_DIR/bin/pr-watch" "$REPO_DIR/bin/ticket-workflow" "$REPO_DIR/bin/pr-watch-session")
else bins=("$APP/Contents/Resources/pr-watch/bin/pr-watch" "$APP/Contents/Resources/pr-watch/bin/ticket-workflow" "$APP/Contents/Resources/pr-watch/bin/pr-watch-session"); fi
if [ -n "$IDENTITY" ]; then
  codesign --force --options runtime --timestamp --sign "$IDENTITY" "${bins[@]}"
  codesign --force --options runtime --timestamp --sign "$IDENTITY" "$APP"
else
  codesign --force --sign - "${bins[@]}"
  codesign --force --sign - "$APP"
fi
codesign --verify --strict "$APP"

if [ -n "$LINK" ]; then                                 # swap it in: the old app stays until the new one is ready
  stage="$(dirname "$LINK")/.$TITLE.new.app"; old="$(dirname "$LINK")/.$TITLE.old.app"
  mkdir -p "$(dirname "$LINK")"
  rm -rf "$stage" "$old"
  ditto "$APP" "$stage"
  if [ -e "$LINK" ]; then mv "$LINK" "$old"; fi
  mv "$stage" "$LINK"
  rm -rf "$old"
  say "app: $LINK"
  exit 0
fi
mkdir -p "$OUT"
rm -rf "${OUT:?}/$NAME.app"
ditto "$APP" "$OUT/$NAME.app"
say "app: $OUT/$NAME.app ($VERSION, $ARCHS)"
if [ $DEV = 0 ]; then
  for tool in pr-watch ticket-workflow; do
    rm -f "$OUT/$tool-$VERSION" "$OUT/$tool-$VERSION.sha256" "$OUT/$tool-$VERSION.dSYM.zip"
    install -m 755 "$OUT/$NAME.app/Contents/Resources/pr-watch/bin/$tool" "$OUT/$tool-$VERSION"
    (cd "$OUT" && shasum -a 256 "$tool-$VERSION") > "$OUT/$tool-$VERSION.sha256"
    say "$tool: $OUT/$tool-$VERSION"
    if [ -d "$WORK/dSYM-$tool" ]; then ditto -c -k "$WORK/dSYM-$tool" "$OUT/$tool-$VERSION.dSYM.zip"; say "symbols: $OUT/$tool-$VERSION.dSYM.zip"; fi
  done
fi
ZIP="$OUT/$PREFIX-$VERSION.zip"                                  # the archive the app's updater takes
rm -f "$ZIP" "$ZIP.sha256"
ditto -c -k --norsrc --noextattr --keepParent "$OUT/$NAME.app" "$ZIP"
(cd "$OUT" && shasum -a 256 "$(basename "$ZIP")") > "$ZIP.sha256"
say "zip: $ZIP"
[ $DMG = 1 ] || exit 0

# 6. The DMG: the app and a link to Applications; signed, notarized and stapled when the keys are there
DMG_FILE="$OUT/$PREFIX-$VERSION.dmg"
mkdir "$WORK/dmg"
ditto "$APP" "$WORK/dmg/$NAME.app"
ln -s /Applications "$WORK/dmg/Applications"
rm -f "$DMG_FILE" "$DMG_FILE.sha256"
hdiutil create -quiet -volname "$NAME" -srcfolder "$WORK/dmg" -fs HFS+ -format UDZO -imagekey zlib-level=9 -ov "$DMG_FILE"
if [ -n "$IDENTITY" ]; then
  codesign --force --timestamp --sign "$IDENTITY" "$DMG_FILE"
  notary=()
  if [ -n "${PR_WATCH_NOTARY_PROFILE:-}" ]; then notary=(--keychain-profile "$PR_WATCH_NOTARY_PROFILE")
  elif [ -n "${PR_WATCH_NOTARY_APPLE_ID:-}" ]; then
    notary=(--apple-id "$PR_WATCH_NOTARY_APPLE_ID" --password "${PR_WATCH_NOTARY_PASSWORD:?}" --team-id "${PR_WATCH_NOTARY_TEAM_ID:?}")
  fi
  if [ ${#notary[@]} -gt 0 ]; then
    say "notarizing (a few minutes)"
    xcrun notarytool submit "$DMG_FILE" "${notary[@]}" --wait
    xcrun stapler staple "$DMG_FILE"
  else
    say "signed, not notarized (no PR_WATCH_NOTARY_* credentials)"
  fi
fi
# 7. The DMG as it ships opens: a broken one gets no .sha256, so no release carries it (v1.152.2's would not attach)
hdiutil verify "$DMG_FILE" > /dev/null ||       # its reason goes to stderr, the build log
  { rm -f "$DMG_FILE"; fail "the DMG is broken (hdiutil verify, the lines above): no app could open it"; }
(cd "$OUT" && shasum -a 256 "$(basename "$DMG_FILE")") > "$DMG_FILE.sha256"
say "dmg: $DMG_FILE"
cut -d ' ' -f 1 "$DMG_FILE.sha256"
