#!/bin/sh
# Roy installer.
#
# Downloads a prebuilt Roy release from GitHub, verifies its SHA-256 checksum
# against the release's SHA256SUMS and installs the `roy` binary into a
# user-writable directory. Requires no Rust, Cargo, Git or sudo.
#
#   curl -fsSL https://github.com/<owner>/roy/releases/latest/download/install.sh | sh
#
# Environment overrides:
#   ROY_REPO              GitHub repository <owner>/<name> (default: set in the
#                         copy of this script attached to each GitHub Release)
#   ROY_VERSION           Release tag to install, e.g. v0.1.0 or 0.1.0 (default: latest)
#   ROY_INSTALL_DIR       Install directory (default: $HOME/.local/bin)
#   ROY_RELEASE_BASE_URL  Download base URL
#                         (default: https://github.com/$ROY_REPO/releases/download/<tag>)
#   ROY_RELEASE_API_URL   Latest-release API URL
#                         (default: https://api.github.com/repos/$ROY_REPO/releases/latest)
#
# Requirements: curl or wget, tar, and sha256sum or shasum.

set -eu

# Replaced with the real <owner>/<name> in the copy published with each release.
DEFAULT_REPO="__ROY_REPO__"

SUPPORTED_PLATFORMS="macOS (arm64, x86_64) and Linux (x86_64, aarch64)"

TMP_DIR=""
TMP_BIN=""

say() { printf '%s\n' "$*"; }
warn() { printf 'roy-install: warning: %s\n' "$*" >&2; }
err() {
  printf 'roy-install: error: %s\n' "$*" >&2
  exit 1
}

cleanup() {
  if [ -n "$TMP_BIN" ]; then rm -f "$TMP_BIN"; fi
  if [ -n "$TMP_DIR" ]; then rm -rf "$TMP_DIR"; fi
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

has() { command -v "$1" >/dev/null 2>&1; }

need() {
  has "$1" || err "required command '$1' was not found"
}

resolve_repo() {
  REPO="${ROY_REPO:-$DEFAULT_REPO}"
  case "$REPO" in
    __ROY_*)
      err "no release repository configured. Set ROY_REPO=<owner>/roy, or use the install.sh attached to a Roy GitHub Release."
      ;;
  esac
  printf '%s' "$REPO" | grep -Eq '^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+$' ||
    err "ROY_REPO must look like <owner>/<name>, got '$REPO'"
}

detect_target() {
  os=$(uname -s)
  arch=$(uname -m)

  case "$arch" in
    arm64 | aarch64) arch=aarch64 ;;
    x86_64 | amd64) arch=x86_64 ;;
    *) err "unsupported architecture '$arch'. Roy releases support $SUPPORTED_PLATFORMS." ;;
  esac

  case "$os" in
    Darwin)
      # An x86_64 shell under Rosetta 2 on Apple silicon: install the native build.
      if [ "$arch" = x86_64 ] &&
        [ "$(sysctl -n sysctl.proc_translated 2>/dev/null || echo 0)" = 1 ]; then
        arch=aarch64
      fi
      TARGET="$arch-apple-darwin"
      ;;
    Linux)
      TARGET="$arch-unknown-linux-musl"
      ;;
    *)
      err "unsupported operating system '$os'. Roy releases support $SUPPORTED_PLATFORMS."
      ;;
  esac
}

detect_tools() {
  if has curl; then
    DOWNLOADER=curl
  elif has wget; then
    DOWNLOADER=wget
  else
    err "either curl or wget is required to download Roy"
  fi

  if has sha256sum; then
    SHA_TOOL=sha256sum
  elif has shasum; then
    SHA_TOOL=shasum
  else
    err "either sha256sum or shasum is required to verify the download"
  fi

  need tar
  need awk
  need grep
  need sed
  need mktemp
}

# download <url> <destination file>
download() {
  if [ "$DOWNLOADER" = curl ]; then
    curl --proto '=https,file' --proto-redir '=https' -fsSL --retry 3 -o "$2" "$1" ||
      err "failed to download $1"
  else
    case "$1" in
      https://*) ;;
      *) err "wget can only download https:// URLs, got $1 (install curl to use other URLs)" ;;
    esac
    wget -q -O "$2" "$1" || err "failed to download $1"
  fi
}

sha256_of() {
  if [ "$SHA_TOOL" = sha256sum ]; then
    sha256sum "$1" | awk '{ print $1 }'
  else
    shasum -a 256 "$1" | awk '{ print $1 }'
  fi
}

is_tag() {
  printf '%s' "$1" | grep -Eq '^v[0-9]+\.[0-9]+\.[0-9]+$'
}

resolve_tag() {
  if [ -n "${ROY_VERSION:-}" ]; then
    case "$ROY_VERSION" in
      v*) TAG="$ROY_VERSION" ;;
      *) TAG="v$ROY_VERSION" ;;
    esac
    is_tag "$TAG" || err "ROY_VERSION must look like v1.2.3 or 1.2.3, got '$ROY_VERSION'"
    return
  fi

  api_url="${ROY_RELEASE_API_URL:-https://api.github.com/repos/$REPO/releases/latest}"
  say "Looking up the latest Roy release from $api_url"
  download "$api_url" "$TMP_DIR/latest.json"
  TAG=$(sed -n 's/.*"tag_name"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' "$TMP_DIR/latest.json" | head -n 1)
  [ -n "$TAG" ] ||
    err "could not find the latest release tag at $api_url. Set ROY_VERSION=v<x.y.z> to pick a release."
  is_tag "$TAG" || err "latest release tag '$TAG' is not of the form vMAJOR.MINOR.PATCH"
}

verify_checksum() {
  file="$1"
  name="$2"
  sums="$3"

  expected=$(awk -v f="$name" 'NF == 2 { n = $2; sub(/^\*/, "", n); if (n == f) { print $1; exit } }' "$sums")
  [ -n "$expected" ] || err "SHA256SUMS has no entry for $name; refusing to install"
  case "$expected" in
    *[!0-9a-fA-F]*) err "SHA256SUMS entry for $name is not a SHA-256 hash; refusing to install" ;;
  esac
  [ "${#expected}" -eq 64 ] || err "SHA256SUMS entry for $name is not a SHA-256 hash; refusing to install"

  actual=$(sha256_of "$file")
  expected=$(printf '%s' "$expected" | tr 'A-F' 'a-f')
  actual=$(printf '%s' "$actual" | tr 'A-F' 'a-f')
  if [ "$actual" != "$expected" ]; then
    err "checksum mismatch for $name (expected $expected, got $actual); refusing to install"
  fi
}

print_path_help() {
  display="$INSTALL_DIR"
  if [ -n "${HOME:-}" ]; then
    case "$INSTALL_DIR" in
      "$HOME"/*) display="\$HOME${INSTALL_DIR#"$HOME"}" ;;
    esac
  fi
  say ""
  say "$INSTALL_DIR is not on your PATH. Add it by appending this line to your shell profile:"
  say ""
  say "  sh/bash (~/.profile or ~/.bashrc), zsh (~/.zshrc):"
  say "    export PATH=\"$display:\$PATH\""
  say ""
  say "  fish (~/.config/fish/config.fish):"
  say "    fish_add_path \"$display\""
  say ""
  say "Then open a new terminal, or run the line above in your current shell."
}

main() {
  resolve_repo
  detect_target
  detect_tools

  TMP_DIR=$(mktemp -d 2>/dev/null || mktemp -d -t roy-install)
  [ -d "$TMP_DIR" ] || err "could not create a temporary directory"

  resolve_tag
  version="${TAG#v}"

  if [ -n "${ROY_INSTALL_DIR:-}" ]; then
    INSTALL_DIR="$ROY_INSTALL_DIR"
  else
    [ -n "${HOME:-}" ] || err "HOME is not set; set ROY_INSTALL_DIR to choose an install directory"
    INSTALL_DIR="$HOME/.local/bin"
  fi

  asset="roy-$TAG-$TARGET"
  base_url="${ROY_RELEASE_BASE_URL:-https://github.com/$REPO/releases/download/$TAG}"
  base_url="${base_url%/}"

  say "Installing Roy $TAG for $TARGET"
  download "$base_url/$asset.tar.gz" "$TMP_DIR/$asset.tar.gz"
  download "$base_url/SHA256SUMS" "$TMP_DIR/SHA256SUMS"

  # Nothing from the archive is extracted or executed before this check passes.
  verify_checksum "$TMP_DIR/$asset.tar.gz" "$asset.tar.gz" "$TMP_DIR/SHA256SUMS"
  say "Verified SHA-256 checksum of $asset.tar.gz"

  mkdir "$TMP_DIR/extract"
  tar -xzf "$TMP_DIR/$asset.tar.gz" -C "$TMP_DIR/extract" || err "failed to extract $asset.tar.gz"
  bin="$TMP_DIR/extract/$asset/roy"
  [ -f "$bin" ] || err "archive $asset.tar.gz does not contain $asset/roy"
  chmod 755 "$bin"

  if ! reported=$("$bin" --version 2>&1); then
    err "the downloaded roy binary failed to run on this system: $reported"
  fi
  [ "$reported" = "roy $version" ] ||
    err "the downloaded binary reports '$reported', expected 'roy $version'"

  mkdir -p "$INSTALL_DIR" || err "could not create install directory $INSTALL_DIR"
  INSTALL_DIR=$(CDPATH='' cd -- "$INSTALL_DIR" && pwd) || err "could not access install directory $INSTALL_DIR"
  dest="$INSTALL_DIR/roy"
  [ ! -d "$dest" ] || err "$dest is a directory; remove it or set ROY_INSTALL_DIR"

  # Atomic replace: stage next to the destination, then rename over it.
  TMP_BIN="$INSTALL_DIR/.roy.tmp.$$"
  cp "$bin" "$TMP_BIN" || err "could not write to $INSTALL_DIR (set ROY_INSTALL_DIR to a writable directory)"
  chmod 755 "$TMP_BIN"
  mv -f "$TMP_BIN" "$dest" || err "could not install $dest"
  TMP_BIN=""

  say "Installed $reported to $dest"

  case ":${PATH:-}:" in
    *":$INSTALL_DIR:"*)
      found=$(command -v roy 2>/dev/null || true)
      if [ -n "$found" ] && [ "$found" != "$dest" ]; then
        warn "another roy at $found comes before $dest on your PATH"
      fi
      ;;
    *)
      print_path_help
      ;;
  esac
}

main "$@"
