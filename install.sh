#!/bin/sh
# Install a prebuilt skillhub binary from GitHub Releases.
#
#   curl -fsSL https://raw.githubusercontent.com/lexingsen/skillshub/main/install.sh | sh
#
# Environment:
#   SKILLHUB_REPO     owner/repo (defaults to the value below)
#   SKILLHUB_VERSION  tag to install, e.g. v0.1.0 (default: latest release)
#   PREFIX            install directory (default: $HOME/.local/bin)
set -eu

REPO="${SKILLHUB_REPO:-lexingsen/skillshub}"
VERSION="${SKILLHUB_VERSION:-latest}"
PREFIX="${PREFIX:-$HOME/.local/bin}"

say() { printf '%s\n' "$*" >&2; }
die() { say "error: $*"; exit 1; }


os=$(uname -s)
arch=$(uname -m)
case "$os" in
  Darwin)
    case "$arch" in
      arm64|aarch64) target=aarch64-apple-darwin ;;
      x86_64) target=x86_64-apple-darwin ;;
      *) die "unsupported macOS architecture: $arch" ;;
    esac
    ;;
  Linux)
    case "$arch" in
      x86_64|amd64) target=x86_64-unknown-linux-gnu ;;
      *) die "unsupported Linux architecture: $arch (only x86_64 is built)" ;;
    esac
    ;;
  *)
    die "unsupported OS: $os (on Windows download the .zip from the releases page)"
    ;;
esac

command -v curl >/dev/null 2>&1 || die "curl is required"

if [ "$VERSION" = "latest" ]; then
  VERSION=$(curl -fsSL "https://api.github.com/repos/$REPO/releases/latest" \
    | sed -n 's/.*"tag_name": *"\([^"]*\)".*/\1/p' | head -n 1)
  [ -n "$VERSION" ] || die "could not determine the latest release for $REPO"
fi

name="skillhub-$VERSION-$target"
base="https://github.com/$REPO/releases/download/$VERSION"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT INT TERM

say "downloading $name"
curl -fsSL "$base/$name.tar.gz" -o "$tmp/$name.tar.gz"
curl -fsSL "$base/$name.tar.gz.sha256" -o "$tmp/$name.tar.gz.sha256"

expected=$(cut -d' ' -f1 "$tmp/$name.tar.gz.sha256")
if command -v sha256sum >/dev/null 2>&1; then
  actual=$(sha256sum "$tmp/$name.tar.gz" | cut -d' ' -f1)
else
  actual=$(shasum -a 256 "$tmp/$name.tar.gz" | cut -d' ' -f1)
fi
[ "$expected" = "$actual" ] || die "checksum mismatch (expected $expected, got $actual)"

tar -xzf "$tmp/$name.tar.gz" -C "$tmp"
mkdir -p "$PREFIX"
install -m 755 "$tmp/skillhub" "$PREFIX/skillhub"

# Downloaded binaries carry a quarantine flag on macOS; remove it so Gatekeeper
# does not block an unsigned build on first run.
if [ "$os" = "Darwin" ] && command -v xattr >/dev/null 2>&1; then
  xattr -d com.apple.quarantine "$PREFIX/skillhub" 2>/dev/null || true
fi

say "installed $VERSION to $PREFIX/skillhub"
case ":$PATH:" in
  *":$PREFIX:"*) ;;
  *) say "note: $PREFIX is not on PATH; add it or run $PREFIX/skillhub directly" ;;
esac
say "next: skillhub serve"
