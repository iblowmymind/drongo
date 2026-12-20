#!/bin/bash
# fn.sh FILE NAME...: print the named functions of a decompile
f=$1; shift
for n in "$@"; do awk -v n="$n" '$0 ~ "^// ==== "n" " {p=1; print; next} p && /^\/\/ ==== / {p=0} p' $f | grep -v "^$"; done
