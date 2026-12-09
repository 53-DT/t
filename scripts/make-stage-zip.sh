#!/usr/bin/env bash
# Creates the stage snapshot ZIP: the repository contents at the ZIP root (no enclosing
# directory), hidden files included, build output excluded.
# Usage: scripts/make-stage-zip.sh <NN> <output-dir>
set -euo pipefail
n="${1:?usage: make-stage-zip.sh <NN> <output-dir>}"
dest="${2:?usage: make-stage-zip.sh <NN> <output-dir>}"
here="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
mkdir -p "$dest"
zip_path="$(cd "$dest" && pwd)/NetFiles_Native_Stage_${n}.zip"
rm -f "$zip_path"
cd "$here"
zip -r -X -q "$zip_path" . -x 'target/*' 'dist/*' '*.ipk' 'node_modules/*' '.git/*' '*.log'
echo "created $zip_path"
