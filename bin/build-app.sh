#!/bin/bash
# Builds the desktop app (app/*.swift, compiled with swiftc; no Xcode project) and, for a release, its DMG.
#   bin/build-app.sh [--version vX.Y.Z] [--out DIR] [--arch "arm64 x86_64"] [--no-dmg]
#       the app of a release: <out>/PR Watch.app (out: dist/ by default) with this copy's runtime files (bin,
#       dashboard, launchd, skills, ...) in Contents/Resources/pr-watch, its version in the VERSION file there and the
#       repo it takes updates from (host/owner/repo) in UPSTREAM. Then <out>/PR-Watch-vX.Y.Z.dmg (the app and an
#       Applications link: drag one onto the other), checked to open (hdiutil verify; a broken one stops the build)
#       and PR-Watch-vX.Y.Z.dmg.sha256; the last line printed is the SHA-256. The version is this copy's by default
#       (v1.2.0, v1.2.0+3 or a commit); Intel and Apple silicon. Its bin/prw (PR Watch's commands, rust/prw) is built
#       by cargo for each CPU and signed in the app; <out>/prw-vX.Y.Z and prw-vX.Y.Z.sha256 are that same file, for
#       the checkouts that have no cargo (bin/updates/prwbinary.py). No cargo: the build stops (install Rust from https://rustup.rs).
#   bin/build-app.sh --link <path>.app
#       the app of this git checkout (install.sh puts it on the Desktop, bin/reapply.py rebuilds it): it runs the
#       checkout's own files with its config (~/.pr-watch/config.json, or $PR_WATCH_CONFIG). This Mac's CPU only, no DMG, no
#       bin/prw of its own (the checkout's: install.sh); the old app is swapped out only once the new one is built.
# Signing: PR_WATCH_SIGN_IDENTITY (a "Developer ID Application: ..." identity in the keychain) signs the app with the
# hardened runtime, and the DMG; without it the app is signed ad hoc (macOS then asks once: Open Anyway).
# Notarizing, only when signed: PR_WATCH_NOTARY_PROFILE (a `notarytool store-credentials` profile), or
# PR_WATCH_NOTARY_APPLE_ID + PR_WATCH_NOTARY_PASSWORD (an app-specific password) + PR_WATCH_NOTARY_TEAM_ID.
# PR_WATCH_UPSTREAM (host/owner/repo) replaces the repo read from the origin remote. SWIFTC replaces swiftc, CARGO cargo.
set -euo pipefail
REPO_DIR=$(cd "$(dirname "$0")/.." && pwd)
PY=/usr/bin/python3
NAME="PR Watch"
VERSION=""; OUT="$REPO_DIR/dist"; ARCHS="arm64 x86_64"; DMG=1; LINK=""
while [ $# -gt 0 ]; do
  case "$1" in
    --version) VERSION=${2:?--version needs vX.Y.Z}; shift ;;
    --out) OUT=${2:?--out needs a folder}; shift ;;
    --arch) ARCHS=${2:?--arch needs arm64, x86_64 or both}; shift ;;
    --no-dmg) DMG=0 ;;
    --link) LINK=${2:?--link needs the path of the app}; shift ;;
    -h|--help) awk 'NR > 1 && /^#/ { sub(/^# ?/, ""); print; next } NR > 1 { exit }' "$0"; exit 0 ;;
    *) echo "unknown option $1 (see bin/build-app.sh --help)"; exit 2 ;;
  esac
  shift
done
SWIFTC=${SWIFTC:-swiftc}
IDENTITY=${PR_WATCH_SIGN_IDENTITY:-}
say()  { echo "• $*"; }
fail() { echo "✗ $*" >&2; exit 1; }
command -v "$SWIFTC" > /dev/null || fail "no swiftc: install Apple's Command Line Tools (xcode-select --install)"
[ -n "$VERSION" ] || VERSION=$("$PY" -B -c 'import sys; sys.path.insert(0, sys.argv[1]); from updates import api; print(api.version()[0])' \
  "$REPO_DIR/bin" 2>/dev/null) || VERSION=v0.0.0
SHORT=$(sed -E 's/^v//; s/\+.*$//' <<<"$VERSION")
[[ "$SHORT" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || SHORT=0.0.0          # a commit: no release number yet

WORK=$(mktemp -d "${TMPDIR:-/tmp}/pr-watch-app.XXXXXX")
trap 'rm -rf "$WORK"' EXIT
if [ -n "$LINK" ]; then
  ARCHS=$(uname -m); DMG=0
  TITLE=$(basename "$LINK" .app); BUNDLE_ID=dev.prwatch.checkout
else
  TITLE=$NAME; BUNDLE_ID=dev.prwatch.app
fi
APP="$WORK/$TITLE.app"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"

# 1. The binary: one swiftc per CPU, side by side, then one file for both
pids=(); binaries=()
for arch in $ARCHS; do
  "$SWIFTC" -O -swift-version 5 -target "$arch-apple-macos13.0" -o "$WORK/PRWatch-$arch" "$REPO_DIR"/app/*.swift &
  pids+=($!); binaries+=("$WORK/PRWatch-$arch")
done
for pid in "${pids[@]}"; do wait "$pid" || fail "swiftc failed (the lines above)"; done
if [ ${#binaries[@]} = 1 ]; then cp "${binaries[0]}" "$APP/Contents/MacOS/PR Watch"
else lipo -create -output "$APP/Contents/MacOS/PR Watch" "${binaries[@]}"; fi

# 1b. bin/prw for a release: one cargo build per CPU, then one file for both (an app has no Rust to build it with)
if [ -z "$LINK" ]; then
  CARGO=${CARGO:-$(command -v cargo || echo "$HOME/.cargo/bin/cargo")}
  [ -x "$CARGO" ] || fail "no cargo: install Rust from https://rustup.rs"
  prws=()
  for arch in $ARCHS; do
    case "$arch" in arm64) triple=aarch64-apple-darwin ;; x86_64) triple=x86_64-apple-darwin ;; *) fail "no Rust target for $arch" ;; esac
    CARGO_TARGET_DIR="$REPO_DIR/rust/target" "$CARGO" build --release --locked -p prw --target "$triple" --manifest-path "$REPO_DIR/rust/Cargo.toml" \
      || fail "cargo failed (the lines above); both Mac targets: rustup target add aarch64-apple-darwin x86_64-apple-darwin"
    prws+=("$REPO_DIR/rust/target/$triple/release/prw")
  done
  if [ ${#prws[@]} = 1 ]; then cp "${prws[0]}" "$WORK/prw"; else lipo -create -output "$WORK/prw" "${prws[@]}"; fi
fi

# 2. Info.plist; the app of a checkout names the checkout and its config
sed -e "s|__NAME__|$TITLE|g" -e "s|__ID__|$BUNDLE_ID|g" -e "s|__SHORT_VERSION__|$SHORT|g" -e "s|__VERSION__|$SHORT|g" \
  "$REPO_DIR/app/Info.plist.template" > "$APP/Contents/Info.plist"
if [ -n "$LINK" ]; then
  plutil -insert PRWatchHome -string "$REPO_DIR" "$APP/Contents/Info.plist"
  CONFIG=$("$PY" -B "$REPO_DIR/bin/prwatch.py" config-path)
  if [ "$CONFIG" != "$HOME/.pr-watch/config.json" ]; then   # only another one: the app finds ~/.pr-watch by itself
    plutil -insert PRWatchConfig -string "$CONFIG" "$APP/Contents/Info.plist"
  fi
fi
plutil -lint -s "$APP/Contents/Info.plist"

# 3. The icon: the app draws it, sips and iconutil make the .icns
"$APP/Contents/MacOS/PR Watch" --icon "$WORK/icon.png" || fail "the app could not draw its icon"
mkdir "$WORK/AppIcon.iconset"
for size in 16 32 128 256 512; do
  sips -z $size $size "$WORK/icon.png" --out "$WORK/AppIcon.iconset/icon_${size}x${size}.png" > /dev/null
  sips -z $((size * 2)) $((size * 2)) "$WORK/icon.png" --out "$WORK/AppIcon.iconset/icon_${size}x${size}@2x.png" > /dev/null
done
iconutil -c icns -o "$APP/Contents/Resources/AppIcon.icns" "$WORK/AppIcon.iconset"

# 4. A release carries a copy of the runtime files (tracked or new, as they are here; never config.json or state)
if [ -z "$LINK" ]; then
  RES="$APP/Contents/Resources/pr-watch"
  mkdir -p "$RES"
  (cd "$REPO_DIR" && git ls-files -z --cached --others --exclude-standard -- bin dashboard launchd skills presets .claude-plugin \
      plugins/ticketboard/ticketboard support.json config.example.json CHANGELOG.md install.sh uninstall.sh) |
    while IFS= read -r -d '' file; do
      case "/$file" in */tests/*) continue ;; esac     # a plugin's own tests stay in the repo, as tests/ does
      [ -e "$REPO_DIR/$file" ] && printf '%s\0' "$file"
    done |
    tar -C "$REPO_DIR" --null -T - -cf - | tar -C "$RES" -xf -
  install -m 755 "$WORK/prw" "$RES/bin/prw"
  echo "$VERSION" > "$RES/VERSION"
  # What it ships in skills/: an update keeps the files a person changed there before it swaps the app (update.py)
  (cd "$RES" && find skills ! -type d ! -name .DS_Store -print0 | xargs -0 shasum -a 256) > "$RES/skills.sha256"
  UPSTREAM=${PR_WATCH_UPSTREAM:-}
  if [ -z "$UPSTREAM" ]; then
    origin=$(git -C "$REPO_DIR" remote get-url origin 2>/dev/null) || origin=""
    UPSTREAM=$("$PY" -B "$REPO_DIR/bin/update.py" place "$origin") || UPSTREAM=""
  fi
  if [ -n "$UPSTREAM" ]; then echo "$UPSTREAM" > "$RES/UPSTREAM"
  else say "no GitHub origin remote: this app cannot look for updates (set PR_WATCH_UPSTREAM=host/owner/repo)"; fi
fi

# 5. Signed: Developer ID with the hardened runtime, or ad hoc; bin/prw first, then the app that seals it
if [ -n "$IDENTITY" ]; then
  [ -z "$LINK" ] && codesign --force --options runtime --timestamp --sign "$IDENTITY" "$APP/Contents/Resources/pr-watch/bin/prw"
  codesign --force --options runtime --timestamp --sign "$IDENTITY" "$APP"
else
  [ -z "$LINK" ] && codesign --force --sign - "$APP/Contents/Resources/pr-watch/bin/prw"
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
rm -f "$OUT/prw-$VERSION" "$OUT/prw-$VERSION.sha256"             # bin/prw as signed, for a checkout with no cargo
install -m 755 "$OUT/$NAME.app/Contents/Resources/pr-watch/bin/prw" "$OUT/prw-$VERSION"
(cd "$OUT" && shasum -a 256 "prw-$VERSION") > "$OUT/prw-$VERSION.sha256"
say "prw: $OUT/prw-$VERSION"
[ $DMG = 1 ] || exit 0

# 6. The DMG: the app and a link to Applications; signed, notarized and stapled when the keys are there
DMG_FILE="$OUT/PR-Watch-$VERSION.dmg"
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
