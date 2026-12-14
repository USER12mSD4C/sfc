#!/usr/bin/env bash
set -euo pipefail

WAND2C=${WAND2C:-/home/user12ms/Projects/wand2c/target/release/wand2c}
SRC_DIR="$(cd "$(dirname "$0")" && pwd)"
OUT_DIR="${1:-$SRC_DIR/build}"
mkdir -p "$OUT_DIR"

UTILS=(true false echo cat basename dirname pwd whoami yes sleep uname head tail tee wc mkdir rmdir rm touch ln readlink realpath env printenv id chmod stat cp mv ls)

for u in "${UTILS[@]}"; do
  echo "  CC $u"
  (cd "$SRC_DIR" && "$WAND2C" "$u.w" -o "$OUT_DIR/$u" -fp)
done

echo "built ${#UTILS[@]} utils -> $OUT_DIR"
