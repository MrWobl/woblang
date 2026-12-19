#!/usr/bin/env bash
# Install the release binaries into ~/.local/bin on Linux/macOS.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
bin="$root/target/release/woblang"
wo="$root/target/release/wo"

if [[ ! -x "$bin" ]]; then
  echo "Build first: cargo build --release" >&2
  exit 1
fi

dest="${HOME}/.local/bin"
mkdir -p "$dest"
cp "$bin" "$dest/woblang"
chmod +x "$dest/woblang"
echo "Installed: $dest/woblang"

if [[ -x "$wo" ]]; then
  cp "$wo" "$dest/wo"
  chmod +x "$dest/wo"
  echo "Installed: $dest/wo (short alias: 'wo run script.wbl')"
fi

case ":$PATH:" in
  *":$dest:"*) echo "Already on PATH: $dest" ;;
  *) echo "Add this to your shell profile: export PATH=\"$dest:\$PATH\"" ;;
esac
