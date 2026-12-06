#!/bin/bash
# Builds the desktop app (the egui window of prw, crates/window; no Xcode project, no Swift) and, for a release, its DMG.
#   bin/build-app.sh [--version vX.Y.Z] [--out DIR] [--arch "arm64 x86_64"] [--no-dmg]
#       the app of a release: <out>/PR Watch.app (out: dist/ by default). Its program, Contents/MacOS/PR Watch, is prw
#       itself: started with no word it runs `prw window --app`. The app also carries prw and the session host (bin/prw and
#       bin/pr-watch-session) and the files prw reads (dashboard, skills-prw, ...; no Python and no shell
#       script) in Contents/Resources/pr-watch, its version in the VERSION file there and the repo it takes updates
#       from (host/owner/repo) in UPSTREAM. Then <out>/PR-Watch-vX.Y.Z.dmg (the app and an
#       Applications link: drag one onto the other), checked to open (hdiutil verify; a broken one stops the build)
#       and PR-Watch-vX.Y.Z.dmg.sha256; the last line printed is the SHA-256. The version is this copy's by default
#       (v1.2.0, v1.2.0+3 or a commit); Intel and Apple silicon. Its bin/prw (PR Watch's commands, crates/prw) is built
#       by cargo for each CPU and signed in the app; <out>/prw-vX.Y.Z and prw-vX.Y.Z.sha256 are that same file, for
#       bin/release.sh to attach. No cargo: the build stops (install Rust from https://rustup.rs).
#   bin/build-app.sh --link <path>.app
#       the app of this git checkout: it runs the checkout's own files with its config
#       (~/.pr-watch/config.json, or $PR_WATCH_CONFIG). This Mac's CPU only, no DMG. The checkout's prw and session host
#       are built here with cargo into its bin/ (signed ad hoc); the app's first start runs `prw install --switch`
#       once, as every prw serve does. The old app is swapped out only once the new one is built. The programs carry
#       the release they were built from; the app's prw serve runs this again when the checkout has another one.
#   bin/build-app.sh --list
#       the files a release app carries from this copy, one a line, and nothing is built.
# Signing: PR_WATCH_SIGN_IDENTITY (a "Developer ID Application: ..." identity in the keychain) signs the app with the
# hardened runtime, and the DMG; without it the app is signed ad hoc (macOS then asks once: Open Anyway).
# Notarizing, only when signed: PR_WATCH_NOTARY_PROFILE (a `notarytool store-credentials` profile), or
# PR_WATCH_NOTARY_APPLE_ID + PR_WATCH_NOTARY_PASSWORD (an app-specific password) + PR_WATCH_NOTARY_TEAM_ID.
# PR_WATCH_UPSTREAM (host/owner/repo) replaces the repo read from the origin remote. CARGO replaces cargo.
set -euo pipefail
REPO_DIR=$(cd "$(dirname "$0")/.." && pwd)
NAME="PR Watch"
EXECUTABLE="PR Watch"
PREFIX="PR-Watch"
DEV=0
VERSION=""; OUT="$REPO_DIR/dist"; ARCHS="arm64 x86_64"; DMG=1; LINK=""; LIST=0
while [ $# -gt 0 ]; do
  case "$1" in
    --dev) DEV=1 ;;
    --version) VERSION=${2:?--version needs vX.Y.Z}; shift ;;
    --out) OUT=${2:?--out needs a folder}; shift ;;
    --arch) ARCHS=${2:?--arch needs arm64, x86_64 or both}; shift ;;
    --no-dmg) DMG=0 ;;
    --link) LINK=${2:?--link needs the path of the app}; shift ;;
    --list) LIST=1 ;;
    -h|--help) awk 'NR > 1 && /^#/ { sub(/^# ?/, ""); print; next } NR > 1 { exit }' "$0"; exit 0 ;;
    *) echo "unknown option $1 (see bin/build-app.sh --help)"; exit 2 ;;
  esac
  shift
done
IDENTITY=${PR_WATCH_SIGN_IDENTITY:-}
if [ $DEV = 1 ]; then
  NAME="PR Watch (Dev)"
  EXECUTABLE="PR Watch (Dev)"
  PREFIX="PR-Watch-Dev"
fi
say()  { echo "• $*"; }
fail() { echo "✗ $*" >&2; exit 1; }

# What a release app carries from this copy (tracked or new, as they are here; never config.json or state): the files
# prw reads. No script (the shell scripts and the Python of the old app stay in the repo), no test of a plugin (the tests skill, skills-prw/prw-tests/, ships).
release_files() {
  (cd "$REPO_DIR" && git ls-files -z --cached --others --exclude-standard -- dashboard skills-prw \
      support.json config.example.json CHANGELOG.md changelog) |
    while IFS= read -r -d '' file; do
      case "$file" in skills-prw/prw-tests/*) ;; */tests/*|*.sh) continue ;; esac
      [ -e "$REPO_DIR/$file" ] && printf '%s\0' "$file"
    done
}
if [ $LIST = 1 ]; then release_files | tr '\0' '\n'; exit 0; fi

# prw and the session host for each CPU in $1 (a list), as one file each in $2: cargo, then lipo for both
build_prw() {
  local archs=$1 into=$2 cargo triple name program
  cargo=${CARGO:-$(command -v cargo || echo "$HOME/.cargo/bin/cargo")}
  [ -x "$cargo" ] || fail "no cargo: install Rust from https://rustup.rs"
  for name in prw pr-watch-session; do
    local built=()
    for arch in $archs; do
      case "$arch" in arm64) triple=aarch64-apple-darwin ;; x86_64) triple=x86_64-apple-darwin ;; *) fail "no Rust target for $arch" ;; esac
      local feat=()
      [ $DEV = 0 ] || feat=(--features dev)
      PRW_BUILT_FOR="$BUILT_FOR" CARGO_TARGET_DIR="$REPO_DIR/target" "$cargo" build --release --locked -p prw -p prw-host ${feat[@]+"${feat[@]}"} --target "$triple" \
        --manifest-path "$REPO_DIR/Cargo.toml" \
        || fail "cargo failed (the lines above); both Mac targets: rustup target add aarch64-apple-darwin x86_64-apple-darwin"
      built+=("$REPO_DIR/target/$triple/release/$name")
      # prw's debug symbols (a packed .dSYM), kept per CPU in $into/dSYM: the release attaches them, so a `sample` of an
      # installed prw resolves to function names after the next build has overwritten target/
      if [ $DEV = 0 ] && [ "$name" = prw ] && [ -d "$REPO_DIR/target/$triple/release/prw.dSYM" ]; then
        mkdir -p "$into/dSYM/$arch" && ditto "$REPO_DIR/target/$triple/release/prw.dSYM" "$into/dSYM/$arch/prw.dSYM"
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
else
  TITLE=$NAME; BUNDLE_ID=dev.prwatch.app
fi
APP="$WORK/$TITLE.app"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"

# 1. prw and the session host: one cargo build per CPU, then one file for both. A release carries them in the app (an
# app has no Rust to build them with); a checkout's app runs the ones in the checkout's bin/ (this Mac's CPU).
build_prw "$ARCHS" "$WORK"

# 1b. The app's own program is prw too: the egui window. Started by the system with no word it runs `prw window --app`
# (crates/prw/src/main.rs, by its name). It must be a file of its own in Contents/MacOS: the system knows the app, and its
# notifications, by the program in the bundle.
cp "$WORK/prw" "$APP/Contents/MacOS/$EXECUTABLE"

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

# 3. The icon: prw draws the .icns from the bundled SVG (or sips/iconutil from the dev icon PNG for --dev)
if [ $DEV = 1 ]; then
  ICON_PNG="$REPO_DIR/dev/board-window/assets/devboard-app-icon.png"
  ICONSET="$WORK/AppIcon.iconset"
  mkdir -p "$ICONSET"
  for px in 16 32 128 256 512; do
    sips -z "$px" "$px" "$ICON_PNG" --out "$ICONSET/icon_${px}x${px}.png" >/dev/null
    px2=$((px * 2))
    sips -z "$px2" "$px2" "$ICON_PNG" --out "$ICONSET/icon_${px}x${px}@2x.png" >/dev/null
  done
  iconutil -c icns "$ICONSET" -o "$APP/Contents/Resources/AppIcon.icns" || fail "iconutil could not build the dev app icon"
else
  "$WORK/prw" window icon "$APP/Contents/Resources/AppIcon.icns" || fail "prw could not draw the app icon"
fi

# 4. A release carries a copy of the files prw reads (release_files), prw and the session host
if [ -z "$LINK" ]; then
  RES="$APP/Contents/Resources/pr-watch"
  mkdir -p "$RES/bin"
  release_files | tar -C "$REPO_DIR" --null -T - -cf - | tar -C "$RES" -xf -
  install -m 755 "$WORK/prw" "$RES/bin/prw"
  install -m 755 "$WORK/pr-watch-session" "$RES/bin/pr-watch-session"
  echo "$VERSION" > "$RES/VERSION"
  UPSTREAM=${PR_WATCH_UPSTREAM:-}
  if [ -z "$UPSTREAM" ]; then          # host/owner/repo of the origin remote: git@host:owner/repo(.git) or https://host/owner/repo(.git)
    UPSTREAM=$(git -C "$REPO_DIR" remote get-url origin 2>/dev/null |
      sed -E 's#^(ssh://)?(git@)?([^/:]+)[:/]([^/]+)/([^/]+)$#\3/\4/\5#; s#^https?://([^/]+)/([^/]+)/([^/]+)$#\1/\2/\3#; s#\.git$##') || UPSTREAM=""
    [[ "$UPSTREAM" =~ ^[^/]+/[^/]+/[^/]+$ ]] || UPSTREAM=""
  fi
  if [ -n "$UPSTREAM" ]; then echo "$UPSTREAM" > "$RES/UPSTREAM"
  else say "no GitHub origin remote: this app cannot look for updates (set PR_WATCH_UPSTREAM=host/owner/repo)"; fi
else                                                   # a checkout: prw and the host in its own bin/, where the app looks
  install -m 755 "$WORK/prw" "$REPO_DIR/bin/prw"
  install -m 755 "$WORK/pr-watch-session" "$REPO_DIR/bin/pr-watch-session"
fi

# 5. Signed: Developer ID with the hardened runtime, or ad hoc; prw and the host first, then the app that seals them
if [ -n "$LINK" ]; then bins=("$REPO_DIR/bin/prw" "$REPO_DIR/bin/pr-watch-session")
else bins=("$APP/Contents/Resources/pr-watch/bin/prw" "$APP/Contents/Resources/pr-watch/bin/pr-watch-session"); fi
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
  rm -f "$OUT/prw-$VERSION" "$OUT/prw-$VERSION.sha256"             # bin/prw as signed, for a checkout with no cargo
  install -m 755 "$OUT/$NAME.app/Contents/Resources/pr-watch/bin/prw" "$OUT/prw-$VERSION"
  (cd "$OUT" && shasum -a 256 "prw-$VERSION") > "$OUT/prw-$VERSION.sha256"
  say "prw: $OUT/prw-$VERSION"
  rm -f "$OUT/prw-$VERSION.dSYM.zip"                                 # its symbols, one .dSYM per CPU
  if [ -d "$WORK/dSYM" ]; then ditto -c -k "$WORK/dSYM" "$OUT/prw-$VERSION.dSYM.zip"; say "symbols: $OUT/prw-$VERSION.dSYM.zip"; fi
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
