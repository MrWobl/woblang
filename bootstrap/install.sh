#!/usr/bin/env bash
# Install Woblang from GitHub Releases (no Rust required).
set -euo pipefail

REPO="MrWobl/woblang"
VERSION="${1:-latest}"
INSTALL_DIR="${WOBLANG_INSTALL_DIR:-$HOME/.local/share/woblang}"

os="$(uname -s)"
arch="$(uname -m)"
case "$os" in
  Linux)  os_name="linux";;
  Darwin) os_name="macos";;
  *) echo "Unsupported OS: $os" >&2; exit 1;;
esac
case "$arch" in
  x86_64|amd64) target="x86_64-unknown-linux-gnu";;
  arm64|aarch64)
    if [ "$os_name" = "macos" ]; then
      echo "No prebuilt macOS arm64 archive yet. Build from source: cargo build --release" >&2
      exit 1
    fi
    target="aarch64-unknown-linux-gnu";;
  *) echo "Unsupported arch: $arch" >&2; exit 1;;
esac
if [ "$os_name" = "macos" ]; then
  target="x86_64-apple-darwin"
fi

if [ "$VERSION" = "latest" ]; then
  api="https://api.github.com/repos/$REPO/releases/latest"
else
  api="https://api.github.com/repos/$REPO/releases/tags/$VERSION"
fi

tmp="$(mktemp -d)"
cleanup() { rm -rf "$tmp"; }
trap cleanup EXIT

echo "Resolving Woblang release ($VERSION)..."
json="$(curl -fsSL -H 'User-Agent: woblang-installer' "$api")"
tag="$(printf '%s' "$json" | grep -o '"tag_name"[[:space:]]*:[[:space:]]*"[^"]*"' | head -1 | sed 's/.*"tag_name"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/')"
asset_url="$(printf '%s' "$json" | grep -o '"browser_download_url"[[:space:]]*:[[:space:]]*"[^"]*'"$target"'[^"]*\.tar\.gz"' | head -1 | sed 's/.*"browser_download_url"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/')"

if [ -z "$asset_url" ]; then
  echo "No release asset found for $target ($tag). See https://github.com/$REPO/releases" >&2
  exit 1
fi

echo "Downloading $(basename "$asset_url")..."
curl -fL -H 'User-Agent: woblang-installer' "$asset_url" -o "$tmp/woblang.tar.gz"

rm -rf "$INSTALL_DIR"
mkdir -p "$INSTALL_DIR"
tar -xzf "$tmp/woblang.tar.gz" -C "$tmp"
cp -R "$tmp/woblang/." "$INSTALL_DIR/"
chmod +x "$INSTALL_DIR/bin/wo" "$INSTALL_DIR/bin/woblang" 2>/dev/null || true

bin_dir="$INSTALL_DIR/bin"
mkdir -p "$HOME/.local/bin"
ln -sf "$bin_dir/wo" "$HOME/.local/bin/wo"
ln -sf "$bin_dir/woblang" "$HOME/.local/bin/woblang"

echo ""
echo "Woblang $tag installed to $INSTALL_DIR"
echo "Binaries linked in: $HOME/.local/bin"
case ":$PATH:" in
  *":$HOME/.local/bin:"*) ;;
  *) echo "Add to PATH: export PATH=\"$HOME/.local/bin:\$PATH\"";;
esac
echo "Open a new terminal, then: wo version"
