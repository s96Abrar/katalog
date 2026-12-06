#!/bin/sh
# Install the katalog CLI from GitHub Releases.
# Usage: install.sh [VERSION]   e.g. install.sh v0.1.0 (default: latest release)
# Env:   KATALOG_INSTALL_DIR    install directory (default: $HOME/.local/bin)
set -eu

main() {
  repo="https://github.com/s96Abrar/katalog"
  version="${1:-}"

  fail() {
    echo "error: $*" >&2
    exit 1
  }

  os="$(uname -s)"
  arch="$(uname -m)"
  case "$os" in
    Darwin)
      case "$arch" in
        arm64|aarch64) target="aarch64-apple-darwin" ;;
        x86_64|amd64)
          # Intel build under Rosetta on Apple Silicon: use the native build.
          rosetta_arm="$(sysctl -n hw.optional.arm64 2>/dev/null || true)"
          if [ "$rosetta_arm" = "1" ]; then
            target="aarch64-apple-darwin"
          else
            target="x86_64-apple-darwin"
          fi
          ;;
        *) fail "unsupported macOS architecture: $arch" ;;
      esac
      ;;
    Linux)
      case "$arch" in
        x86_64|amd64) target="x86_64-unknown-linux-musl" ;;
        aarch64|arm64) target="aarch64-unknown-linux-musl" ;;
        *) fail "unsupported Linux architecture: $arch" ;;
      esac
      ;;
    *) fail "unsupported OS: $os" ;;
  esac

  if [ -n "$version" ]; then
    base="$repo/releases/download/$version"
  else
    base="$repo/releases/latest/download"
  fi
  asset="katalog-$target.tar.gz"

  tmp="$(mktemp -d)"
  trap 'rm -rf "$tmp"' EXIT

  echo "Downloading $asset"
  curl -fsSL -o "$tmp/$asset" "$base/$asset"
  curl -fsSL -o "$tmp/$asset.sha256" "$base/$asset.sha256"

  expected="$(awk '{print $1; exit}' "$tmp/$asset.sha256")"
  [ -n "$expected" ] || fail "empty checksum file for $asset"
  if command -v sha256sum >/dev/null 2>&1; then
    actual="$(sha256sum "$tmp/$asset" | awk '{print $1}')"
  elif command -v shasum >/dev/null 2>&1; then
    actual="$(shasum -a 256 "$tmp/$asset" | awk '{print $1}')"
  else
    fail "neither sha256sum nor shasum found"
  fi
  if [ "$actual" != "$expected" ]; then
    fail "checksum mismatch for $asset (expected $expected, got $actual)"
  fi

  mkdir "$tmp/extract"
  tar -xzf "$tmp/$asset" -C "$tmp/extract"

  dir="${KATALOG_INSTALL_DIR:-$HOME/.local/bin}"
  mkdir -p "$dir"
  install -m 755 "$tmp/extract/katalog" "$dir/katalog"
  echo "Installed katalog to $dir/katalog"

  case ":$PATH:" in
    *":$dir:"*) ;;
    *) echo "note: $dir is not in your PATH. Add it to your shell profile, e.g.: export PATH=\"$dir:\$PATH\"" ;;
  esac
}

main "$@"
