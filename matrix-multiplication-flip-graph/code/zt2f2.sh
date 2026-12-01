#!/usr/bin/env bash
# Write the F2 image (reduction mod 2) of an fmm ZT scheme, optionally relabelled as another format.
#
# usage: code/zt2f2.sh ZT_SCHEME [NEW_SHAPE] > OUT.f2.txt
#
# Over F2 all signs vanish, so the structured formats ss/sw/ww, st/wt, us/uw and sg/wg are the same
# tensor. Relabelling the F2 image (NEW_SHAPE, e.g. ss7 for a sw7 scheme) and running
#   fmm lift --ternary-only --out DIR OUT.f2.txt
# tests whether the support admits a ternary lift with the signs of the sibling format (cross-sign
# lift). Input: fmm ZT text (factors as +,-,0 strings, character i = coordinate i). Output: fmm F2
# text (factors as hexadecimal bit masks, bit i = coordinate i). Integer (_z) or rational (_q) files
# are not accepted.
set -euo pipefail
[ $# -ge 1 ] && [ $# -le 2 ] || { echo "usage: $0 ZT_SCHEME [NEW_SHAPE]" >&2; exit 2; }
grep -q '^# field=ZT' "$1" || { echo "$0: $1 is not an fmm ZT scheme" >&2; exit 2; }
awk -v newshape="${2:-}" '
function hex(s,   L, k, nib, b, out) {
  L = length(s); out = ""
  for (k = 0; 4 * k < L; k++) {
    nib = 0
    for (b = 0; b < 4; b++) if (4 * k + b < L && substr(s, 4 * k + b + 1, 1) != "0") nib += 2 ^ b
    out = substr("0123456789abcdef", nib + 1, 1) out
  }
  sub(/^0+/, "", out)
  return out == "" ? "0" : out
}
/^# field=/ { print "# field=F2"; next }
/^shape=/   { if (newshape != "") print "shape=" newshape; else print; next }
/^[0-9]+: / { print $1, hex($2), hex($3), hex($4); next }
{ print }
' "$1"
