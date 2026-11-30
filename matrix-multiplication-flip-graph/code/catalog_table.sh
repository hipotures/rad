#!/usr/bin/env bash
# Re-verify every structured scheme file and print the catalog of best ranks as TSV.
#
# usage: code/catalog_table.sh FMM_BINARY [RESULTS_DIR...] > catalog.tsv
#
# For each `<fmt><n>_r<rank>_<ring>.scheme.txt` it runs `fmm verify-struct` (exact rational check
# against the tensor built from the matrix definition) and keeps only files with mismatches=0.
# Output columns: fmt n naive best_rank best_ring best_maxden best_file best_int_rank best_int_file
# (best_ring = Z or Z[1/m], m the product of the primes in the denominators; best_int = best scheme
# whose entries are all integers, i.e. maxden=1; "-" if none).
set -euo pipefail
fmm="$1"; shift
dirs=("$@")
[ ${#dirs[@]} -gt 0 ] || dirs=(runs/20261129T1003Z-structured-formats-n6/results)

tmp=$(mktemp)
trap 'rm -f "$tmp"' EXIT
for d in "${dirs[@]}"; do
  for f in "$d"/*.scheme.txt; do
    b=$(basename "$f")
    [[ "$b" =~ ^([a-z]{2})([0-9]+)_r([0-9]+)_[a-z0-9]+\.scheme\.txt$ ]] || continue
    op=${BASH_REMATCH[1]}; n=${BASH_REMATCH[2]}
    out=$("$fmm" verify-struct "$op" "$n" "$f" 2>/dev/null) || continue
    [[ "$out" == *" mismatches=0 "* ]] || continue
    rank=$(sed -n 's/.* rank=\([0-9]*\) .*/\1/p' <<<"$out")
    naive=$(sed -n 's/.* naive=\([0-9]*\) .*/\1/p' <<<"$out")
    maxden=$(sed -n 's/.* maxden=\([0-9]*\) .*/\1/p' <<<"$out")
    lcmden=$(sed -n 's/.* lcmden=\([0-9]*\)$/\1/p' <<<"$out")
    # ring: Z if all entries are integers, else Z[1/p1*p2*...] over the primes dividing lcmden
    if [ "$lcmden" = 1 ]; then ring=Z; else
      ring="Z[1/$(factor "$lcmden" | cut -d: -f2 | tr ' ' '\n' | sed '/^$/d' | sort -nu | paste -sd'*')]"
    fi
    printf '%s\t%s\t%s\t%s\t%s\t%s\t%s\n' "$op" "$n" "$naive" "$rank" "$maxden" "$f" "$ring" >>"$tmp"
  done
done

printf 'fmt\tn\tnaive\tbest_rank\tbest_ring\tbest_maxden\tbest_file\tbest_int_rank\tbest_int_file\n'
sort -t$'\t' -k2,2n -k1,1 -k4,4n -k5,5n "$tmp" | awk -F'\t' '
  { key = $1 "\t" $2
    if (!(key in best)) { best[key] = $0; order[++m] = key }
    if ($5 == 1 && !(key in bint)) bint[key] = $4 "\t" $6 }
  END { for (i = 1; i <= m; i++) { k = order[i]; split(best[k], a, "\t")
          bi = (k in bint) ? bint[k] : "-\t-"
          printf "%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\n", a[1], a[2], a[3], a[4], a[7], a[5], a[6], bi } }'
