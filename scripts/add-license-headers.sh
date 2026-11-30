#!/usr/bin/env bash
# Adds SPDX AGPL-3.0 license headers to every tracked source file the
# license gate checks. Mirrors scripts/check-license-headers.mjs filters:
#   SOURCE_FILE = \.(ts|tsx|js|mjs|cjs|go|rs|py)$
#   EXCLUDE     = node_modules|/dist/|target/|vendor/|\.generated\.|\.gen\.|components\.d\.ts$
# Idempotent: files with an SPDX identifier in the first 600 bytes are skipped.
# Never touches generated artifacts or third-party directories.
set -euo pipefail

cd "$(dirname "$0")/.."

YEAR=2026
HOLDER=annsshadow
LINE1="Copyright (C) $YEAR $HOLDER"
LINE2="SPDX-License-Identifier: AGPL-3.0-or-later"

added=0
skipped=0

has_header() {
  local head
  head="$(head -c 600 "$1")"
  case "$head" in
    *SPDX-License-Identifier*) return 0 ;;
    *) return 1 ;;
  esac
}

is_generated() {
  local lead
  lead="$(head -n 20 "$1")"
  [[ "$lead" =~ @generated|AUTO-?GENERATED|This\ file\ was\ generated|DO\ NOT\ EDIT ]]
}

# Prepend header block, keeping a leading shebang as the first line.
prepend() {
  local file="$1" block="$2"
  local tmp first
  tmp="$(mktemp)"
  first="$(head -n 1 "$file")"
  case "$first" in
    '#!'*)
      printf '%s\n' "$first" > "$tmp"
      printf '%s' "$block" >> "$tmp"
      tail -n +2 "$file" >> "$tmp"
      ;;
    *)
      printf '%s' "$block" > "$tmp"
      cat "$file" >> "$tmp"
      ;;
  esac
  chmod --reference="$file" "$tmp" 2>/dev/null || true
  mv "$tmp" "$file"
}

process() {
  local file="$1" block
  if has_header "$file"; then skipped=$((skipped+1)); return; fi
  if is_generated "$file"; then skipped=$((skipped+1)); return; fi

  case "$file" in
    *.py) block="# $LINE1"$'\n'"# $LINE2"$'\n\n' ;;
    *)    block="// $LINE1"$'\n'"// $LINE2"$'\n\n' ;;
  esac
  prepend "$file" "$block"
  added=$((added+1))
}

while IFS= read -r -d '' f; do
  case "$f" in
    *.ts|*.tsx|*.js|*.mjs|*.cjs|*.go|*.rs|*.py) ;;
    *) continue ;;
  esac
  if [[ "$f" =~ node_modules|/dist/|target/|vendor/|\.generated\.|\.gen\.|components\.d\.ts$ ]]; then
    continue
  fi
  process "$f"
done < <(git ls-files -z)

echo "added=$added skipped=$skipped"
