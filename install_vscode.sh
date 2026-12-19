#!/usr/bin/env bash
# Install the Woblang syntax-highlighting extension into VS Code locally.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
manifest="$root/package.json"

if [[ ! -f "$manifest" ]]; then
  echo "Missing extension manifest: $manifest" >&2
  exit 1
fi

if ! command -v python3 >/dev/null 2>&1; then
  echo "python3 is required to read package.json" >&2
  exit 1
fi

read_field() {
  python3 - "$manifest" "$1" <<'PY'
import json, sys
with open(sys.argv[1], encoding='utf-8') as f:
    print(json.load(f)[sys.argv[2]])
PY
}

name="$(read_field name)"
version="$(read_field version)"
publisher="$(read_field publisher)"
vsix="$root/$name-$version.vsix"

code_bin="$(command -v code || true)"
if [[ -z "$code_bin" && -x "/usr/share/code/bin/code" ]]; then
  code_bin="/usr/share/code/bin/code"
fi

# Prefer a real VSIX install so VS Code registers the extension in its cache.
if [[ ! -f "$vsix" ]] && command -v npx >/dev/null 2>&1; then
  echo "Packaging VSIX with @vscode/vsce ..."
  (cd "$root" && npx --yes @vscode/vsce package --out "$vsix")
fi

if [[ -f "$vsix" ]] && [[ -n "$code_bin" ]]; then
  "$code_bin" --install-extension "$vsix" --force
  echo "Installed VS Code extension from: $vsix"
  echo "Reload VS Code (Ctrl+Shift+P -> Developer: Reload Window) to enable .wbl highlighting."
  "$code_bin" --list-extensions --show-versions | grep -i woblang || true
  exit 0
fi

# Fallback: copy an unpacked extension into the VS Code extensions folder.
ext_dir="$HOME/.vscode/extensions/$publisher.$name-$version"
mkdir -p "$ext_dir/syntaxes"
cp "$manifest" "$ext_dir/package.json"
cp "$root/language-configuration.json" "$ext_dir/language-configuration.json"
cp "$root/syntaxes/woblang.tmLanguage.json" "$ext_dir/syntaxes/woblang.tmLanguage.json"
echo "Copied unpacked extension to: $ext_dir"
echo "Reload VS Code (Ctrl+Shift+P -> Developer: Reload Window) to enable .wbl highlighting."
