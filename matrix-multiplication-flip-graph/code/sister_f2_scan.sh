#!/usr/bin/env bash
# Sister-format F2 scan (Cycle 109/110): relabel the best record of every format as each other same-n format,
# reduce mod 2 and keep the pairs that pass `fmm verify` over F2 below the target record. Seeds for stage 2.
# usage (from the topic root): code/sister_f2_scan.sh OUTDIR
set -u
S=$1; RES=runs/20261129T1003Z-structured-formats-n6/results
export ROOT=$PWD FMM=$PWD/work/builds/cargo-v17/release/fmm DIR=$S
source code/gpu_cycle_lib.sh
# best (min rank) file per fmt, any ring
ls $RES | sed -nE 's/^([a-z]+)([0-9]+)_r([0-9]+)_([a-z]+)\.scheme\.txt$/\1 \2 \3 \1\2_r\3_\4.scheme.txt/p' | sort -k1,1 -k2,2n -k3,3n | awk '!seen[$1" "$2]++' > $S/best.txt
while read o1 n1 r1 f1; do
  while read o2 n2 r2 f2; do
    [ "$n1" = "$n2" ] && [ "$o1" != "$o2" ] && [ "$r1" -lt "$r2" ] || continue
    t=$S/${o2}${n2}_from_${o1}_r${r1}
    sed "s/^shape=.*/shape=${o2}${n2}/" $RES/$f1 > $t.txt
    q_to_f2 $t.txt $t.f2.txt ${o2}${n2} ${o2}${n2}_r${r1}_from_${o1} 2>/dev/null || { rm -f $t.txt; continue; }
    if timeout 60 $FMM verify $t.f2.txt 2>&1 | tail -1 | grep -q '^OK'; then echo "VALID ${o2}${n2} rank ${r1} (record ${r2}) from ${f1}"; else rm -f $t.txt $t.f2.txt; fi
  done < $S/best.txt
done < $S/best.txt
