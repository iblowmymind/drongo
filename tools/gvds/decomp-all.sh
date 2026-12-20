#!/bin/bash
# Decompile every carved GVDS object of a CD (tools/gvds-carve.py output) with Ghidra:
# OUT/<Service>/elfN.c (+ .c.ptrs). Then `resolve.py OUT` names interface calls (*.r.c).
# GHIDRA = Ghidra install folder (default /opt/gh/ghidra_11.4.2_PUBLIC).
set -e
IN=$1; OUT=$2; HERE=$(cd "$(dirname "$0")" && pwd)
GHIDRA=${GHIDRA:-/opt/gh/ghidra_11.4.2_PUBLIC}; mkdir -p "$OUT"
for o in "$IN"/*/*.o; do
  s=$(basename "$(dirname "$o")"); b=$(basename "$o" .o); mkdir -p "$OUT/$s"
  [ -s "$OUT/$s/$b.c" ] && continue
  python3 -I "$HERE/gfname.py" "$o" "$OUT/$s/$b.o"
  pd=$(mktemp -d)
  "$GHIDRA/support/analyzeHeadless" "$pd" p -import "$OUT/$s/$b.o" -scriptPath "$HERE" \
    -postScript DecompAll.java "$OUT/$s/$b.c" -deleteProject > "$OUT/$s/$b.log" 2>&1 || echo "FAIL $o"
  rm -rf "$pd"; echo "done $s/$b"
done
