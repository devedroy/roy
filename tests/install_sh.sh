#!/bin/sh
# End-to-end test for install.sh against a fake local release served over file://.
#
# Builds roy in release mode, packages it per the release artifact contract
# (roy-<tag>-<target>.tar.gz + SHA256SUMS) and checks pinned installs, checksum
# failures and latest-tag resolution. HOME and ROY_INSTALL_DIR point into a
# temporary directory, so the real ~/.local/bin is never touched.
#
#   sh tests/install_sh.sh

set -eu

ROOT=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
INSTALLER="$ROOT/install.sh"

unset ROY_REPO ROY_VERSION ROY_INSTALL_DIR ROY_RELEASE_BASE_URL ROY_RELEASE_API_URL

TMP=$(mktemp -d 2>/dev/null || mktemp -d -t roy-install-test)
trap 'rm -rf "$TMP"' EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

FAILURES=0
pass() { printf 'ok   - %s\n' "$*"; }
fail() {
  printf 'FAIL - %s\n' "$*"
  FAILURES=$((FAILURES + 1))
}

sha256() {
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$@"
  else
    shasum -a 256 "$@"
  fi
}

# run_install <log file> [VAR=value ...]: runs install.sh with only HOME and the given overrides.
run_install() {
  log="$1"
  shift
  env HOME="$TMP" "$@" sh "$INSTALLER" >"$log" 2>&1
}

show_log() { sed 's/^/    | /' "$1"; }

# --- Build and package a fake release ---------------------------------------

VERSION=$(sed -n 's/^version = "\(.*\)"$/\1/p' "$ROOT/Cargo.toml" | head -n 1)
[ -n "$VERSION" ] || { echo "could not read version from Cargo.toml" >&2; exit 1; }
TAG="v$VERSION"

HOST=$(rustc -vV | sed -n 's/^host: //p')
case "$HOST" in
  *-apple-darwin) TARGET="$HOST" ;;
  x86_64-unknown-linux-*) TARGET=x86_64-unknown-linux-musl ;;
  aarch64-unknown-linux-*) TARGET=aarch64-unknown-linux-musl ;;
  *) echo "unsupported host target $HOST" >&2; exit 1 ;;
esac

(cd "$ROOT" && cargo build --release --locked)
BIN="${CARGO_TARGET_DIR:-$ROOT/target}/release/roy"
[ -x "$BIN" ] || { echo "built binary not found at $BIN" >&2; exit 1; }

NAME="roy-$TAG-$TARGET"
REL="$TMP/release"

# package <release dir> <roy executable>
package() {
  mkdir -p "$1/stage/$NAME"
  cp "$2" "$1/stage/$NAME/roy"
  chmod 755 "$1/stage/$NAME/roy"
  cp "$ROOT/LICENSE" "$ROOT/README.md" "$1/stage/$NAME/"
  COPYFILE_DISABLE=1 tar -C "$1/stage" -czf "$1/$NAME.tar.gz" "$NAME"
  rm -rf "$1/stage"
}

package "$REL" "$BIN"
cp "$INSTALLER" "$REL/install.sh"
(cd "$REL" && sha256 "$NAME.tar.gz" install.sh) >"$TMP/SHA256SUMS.good"
cp "$TMP/SHA256SUMS.good" "$REL/SHA256SUMS"
printf '{\n  "url": "https://api.github.com/repos/test/roy/releases/1",\n  "tag_name": "%s",\n  "name": "Roy %s"\n}\n' \
  "$TAG" "$TAG" >"$REL/latest.json"

SENTINEL="$TMP/sentinel"
printf '#!/bin/sh\necho sentinel\n' >"$SENTINEL"

no_staging_leftovers() {
  for f in "$1"/.roy.tmp.*; do
    [ -e "$f" ] && return 1
  done
  return 0
}

# --- 1. Pinned version install ----------------------------------------------

if run_install "$TMP/pinned.log" ROY_REPO=test/roy ROY_VERSION="$TAG" \
  ROY_RELEASE_BASE_URL="file://$REL" ROY_INSTALL_DIR="$TMP/bin"; then
  out=$("$TMP/bin/roy" --version 2>&1 || true)
  if [ "$out" = "roy $VERSION" ]; then
    pass "pinned install ($TAG) installs a working roy"
  else
    fail "pinned install: '$TMP/bin/roy --version' printed '$out'"
  fi
  if grep -Fq "export PATH=\"\$HOME/bin:\$PATH\"" "$TMP/pinned.log" &&
    grep -Fq "fish_add_path \"\$HOME/bin\"" "$TMP/pinned.log"; then
    pass "PATH guidance printed for sh/bash/zsh and fish"
  else
    fail "PATH guidance missing"
    show_log "$TMP/pinned.log"
  fi
else
  fail "pinned install exited non-zero"
  show_log "$TMP/pinned.log"
fi

# --- 2. Version without the v prefix ----------------------------------------

if run_install "$TMP/novprefix.log" ROY_REPO=test/roy ROY_VERSION="$VERSION" \
  ROY_RELEASE_BASE_URL="file://$REL" ROY_INSTALL_DIR="$TMP/bin-novprefix" &&
  [ "$("$TMP/bin-novprefix/roy" --version 2>&1)" = "roy $VERSION" ]; then
  pass "ROY_VERSION=$VERSION (no v prefix) installs $TAG"
else
  fail "ROY_VERSION without v prefix"
  show_log "$TMP/novprefix.log"
fi

# --- 3. Corrupted checksum: fail and keep the existing binary ---------------

cp "$SENTINEL" "$TMP/bin/roy"
{
  printf '%s  %s\n' 0000000000000000000000000000000000000000000000000000000000000000 "$NAME.tar.gz"
  grep ' install.sh$' "$TMP/SHA256SUMS.good"
} >"$REL/SHA256SUMS"
if run_install "$TMP/corrupt.log" ROY_REPO=test/roy ROY_VERSION="$TAG" \
  ROY_RELEASE_BASE_URL="file://$REL" ROY_INSTALL_DIR="$TMP/bin"; then
  fail "install succeeded despite a corrupted checksum"
elif ! grep -q 'checksum mismatch' "$TMP/corrupt.log"; then
  fail "corrupted checksum: unexpected error"
  show_log "$TMP/corrupt.log"
elif ! cmp -s "$SENTINEL" "$TMP/bin/roy" || ! no_staging_leftovers "$TMP/bin"; then
  fail "corrupted checksum: existing binary was modified or staging file left behind"
else
  pass "corrupted checksum aborts and leaves the existing binary untouched"
fi

# --- 4. Missing SHA256SUMS entry -------------------------------------------

grep ' install.sh$' "$TMP/SHA256SUMS.good" >"$REL/SHA256SUMS"
if run_install "$TMP/missing.log" ROY_REPO=test/roy ROY_VERSION="$TAG" \
  ROY_RELEASE_BASE_URL="file://$REL" ROY_INSTALL_DIR="$TMP/bin"; then
  fail "install succeeded without a SHA256SUMS entry"
elif grep -q 'has no entry' "$TMP/missing.log" && cmp -s "$SENTINEL" "$TMP/bin/roy"; then
  pass "missing SHA256SUMS entry aborts and leaves the existing binary untouched"
else
  fail "missing SHA256SUMS entry: unexpected result"
  show_log "$TMP/missing.log"
fi

# --- 5. Tampered archive is never executed ----------------------------------

EVIL="$TMP/evil"
MARKER="$TMP/evil-was-executed"
printf '#!/bin/sh\ntouch "%s"\necho "roy %s"\n' "$MARKER" "$VERSION" >"$TMP/evil-roy"
package "$EVIL" "$TMP/evil-roy"
cp "$TMP/SHA256SUMS.good" "$EVIL/SHA256SUMS"
if run_install "$TMP/evil.log" ROY_REPO=test/roy ROY_VERSION="$TAG" \
  ROY_RELEASE_BASE_URL="file://$EVIL" ROY_INSTALL_DIR="$TMP/bin"; then
  fail "install succeeded with a tampered archive"
elif [ -e "$MARKER" ]; then
  fail "tampered archive's binary was executed before verification"
elif ! cmp -s "$SENTINEL" "$TMP/bin/roy"; then
  fail "tampered archive replaced the existing binary"
else
  pass "tampered archive is rejected without being executed"
fi

# --- 6. Latest release via the API, replacing an existing binary ------------

cp "$TMP/SHA256SUMS.good" "$REL/SHA256SUMS"
if run_install "$TMP/latest.log" ROY_REPO=test/roy ROY_RELEASE_API_URL="file://$REL/latest.json" \
  ROY_RELEASE_BASE_URL="file://$REL" ROY_INSTALL_DIR="$TMP/bin" &&
  [ "$("$TMP/bin/roy" --version 2>&1)" = "roy $VERSION" ] &&
  no_staging_leftovers "$TMP/bin"; then
  pass "latest tag resolved from API JSON and existing binary replaced"
else
  fail "latest-tag install"
  show_log "$TMP/latest.log"
fi

# --- 7. Unconfigured repository placeholder ---------------------------------

if run_install "$TMP/norepo.log" ROY_VERSION="$TAG" ROY_INSTALL_DIR="$TMP/bin-norepo"; then
  fail "install succeeded without ROY_REPO"
elif grep -q 'ROY_REPO=<owner>/roy' "$TMP/norepo.log" && [ ! -e "$TMP/bin-norepo" ]; then
  pass "unconfigured repository fails with ROY_REPO guidance"
else
  fail "unconfigured repository: unexpected result"
  show_log "$TMP/norepo.log"
fi

if [ "$FAILURES" -ne 0 ]; then
  printf '%s install.sh test(s) failed\n' "$FAILURES"
  exit 1
fi
echo "all install.sh tests passed"
