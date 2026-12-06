#!/usr/bin/env bash
# Shared helpers for Agent 4090 30-minute GPU screening cycles (structured MM flip-graph).
# Extracted from the Cycle 54 (v55) run.sh template; source it from a cycle script after
# setting ROOT, FMM and DIR. It creates DIR/{starts,jobs}, SUMMARY.tsv and WINNERS.tsv.
#
# Job helpers (all positional):
#   run_seeded_f2 jid op n fmt start_file start_rank harvest hmin hrank flags walks slack secs seed thr win_thresh [extra]
#   run_seeded_f3 jid op n fmt start_file start_rank harvest hmin flags walks slack secs seed thr win_thresh
#   run_zt_relay  jid op n fmt start_file start_rank flags walks slack plateau secs seed win_thresh
# After run_seeded_f2: LAST_WIN_FILE/LAST_WIN_RANK (best exact lift), LAST_MOD4_FILE/LAST_MOD4_RANK (lowest gen4).
# After run_zt_relay:  LAST_RELAY_FILE/LAST_RELAY_RANK.
# Converters: q_to_f2 src dst fmt name ; q_to_f5 src dst fmt name ; zt_to_f3 src dst fmt name ; verify_starts ; scheme_rank file

: "${ROOT:?ROOT must be set}" "${FMM:?FMM must be set}" "${DIR:?DIR must be set}"
mkdir -p "$DIR/starts" "$DIR/jobs"
SUMMARY="$DIR/SUMMARY.tsv"
WINNERS="$DIR/WINNERS.tsv"
printf "job_id\tmode\tfmt\tstart_rank\tbest_search_rank\thops_or_tested\tmod4\ttern4\tlifted\tflips_per_s\tflags\tslack\tpd\tsecs\tseed\twinners\n" > "$SUMMARY"
printf "job_id\tfmt\trank\tring\tmaxden\tnnz\tfile\n" > "$WINNERS"

ts() { date -u +"%Y-%m-%dT%H:%M:%SZ"; }


q_to_f2() {
  local src="$1" dst="$2" fmt="$3" name="$4"
  python3 - "$src" "$dst" "$fmt" "$name" <<'PY'
import sys, re
from fractions import Fraction

src, dst, fmt, name = sys.argv[1:5]
lines = open(src, encoding="utf-8").read().splitlines()
terms = [l.strip() for l in lines if re.match(r"^\d+:\s+", l.strip())]

out = [f"# name={name}", f"# rank={len(terms)}", "# field=F2", f"shape={fmt}"]
for idx, tl in enumerate(terms):
    body = tl.split(":", 1)[1].strip()
    masks = []
    if "|" in body:
        for part in body.split("|"):
            m = 0
            for j, tok in enumerate(part.strip().split(",")):
                tok = tok.strip()
                if not tok:
                    continue
                fr = Fraction(tok)
                if fr.denominator % 2 == 0:
                    raise SystemExit(f"Even denominator {fr} in {src} term {idx}")
                if fr.numerator % 2 != 0:
                    m |= (1 << j)
            masks.append(f"{m:x}")
    else:
        for part in body.split():
            m = 0
            for j, ch in enumerate(part):
                if ch in ("+", "-"):
                    m |= (1 << j)
            masks.append(f"{m:x}")
    out.append(f"{idx}: " + " ".join(masks))
open(dst, "w", encoding="utf-8").write("\n".join(out) + "\n")
PY
}

q_to_f5() {
  # D003: reduce a Z_T or rational scheme mod 5 (balanced {-2..2}; text + - P M 0). Fails on 5 | den.
  local src="$1" dst="$2" fmt="$3" name="$4"
  python3 - "$src" "$dst" "$fmt" "$name" <<'PY'
import sys, re
from fractions import Fraction
src, dst, fmt, name = sys.argv[1:5]
terms = [l.strip() for l in open(src, encoding="utf-8").read().splitlines() if re.match(r"^\d+:\s+", l.strip())]
CH = {0: "0", 1: "+", 4: "-", 2: "P", 3: "M"}
out = [f"# name={name}", f"# rank={len(terms)}", "# field=F5", f"shape={fmt}"]
for idx, tl in enumerate(terms):
    body = tl.split(":", 1)[1].strip()
    if "|" in body:
        facs = []
        for part in body.split("|"):
            s = ""
            for tok in part.strip().split(","):
                fr = Fraction(tok.strip())
                if fr.denominator % 5 == 0:
                    raise SystemExit(f"Denominator divisible by 5 in {src} term {idx}")
                s += CH[fr.numerator * pow(fr.denominator, -1, 5) % 5]
            facs.append(s)
    else:
        facs = body.split()
    out.append(f"{idx}: " + " ".join(facs))
open(dst, "w", encoding="utf-8").write("\n".join(out) + "\n")
PY
}

zt_to_f3() {
  local src="$1" dst="$2" fmt="$3" name="$4"
  python3 - "$src" "$dst" "$fmt" "$name" <<'PY'
import sys, re
src, dst, fmt, name = sys.argv[1:5]
lines = open(src, encoding="utf-8").read().splitlines()
terms = [l.strip() for l in lines if re.match(r"^\d+:\s+", l.strip())]
out = [f"# name={name}", f"# rank={len(terms)}", "# field=F3", f"shape={fmt}"]
for idx, tl in enumerate(terms):
    body = tl.split(":", 1)[1].strip()
    out.append(f"{idx}: {body}")
open(dst, "w", encoding="utf-8").write("\n".join(out) + "\n")
PY
}

scheme_rank() { grep -cE '^[0-9]+:' "$1"; }

# vstruct op n file: verify-struct output ("rank= nnz= maxden= mismatches=0"). Rectangular formats (op contains x, e.g.
# ug4x8, D003 Track 2 panels) are not in verify-struct; they use fmm verify (exact over Z) and report maxden=1. Their
# rational (_q) lifts are skipped.
vstruct() {
  local op="$1" n="$2" f="$3" o r nnz
  if [[ "$op" != *x* ]]; then "$FMM" verify-struct "$op" "$n" "$f"; return; fi
  o=$("$FMM" verify "$f" 2>/dev/null) || return 1
  [[ "$o" == OK* && "$o" == *" over Z"* ]] || return 1
  r=$(sed -nE 's/.*: rank ([0-9]+) .*/\1/p' <<< "$o")
  nnz=$(grep -E '^[0-9]+:' "$f" | cut -d: -f2- | tr -cd '+-' | wc -c)
  echo "rank=$r nnz=$nnz maxden=1 mismatches=0"
}

verify_starts() {
  local sf
  shopt -s nullglob
  for sf in "$DIR"/starts/*.f2.txt "$DIR"/starts/*.zt.txt "$DIR"/starts/*.f3.txt; do
    "$FMM" verify "$sf"
  done
  shopt -u nullglob
}

ring_prio() {
  case "$1" in
    "Z_T") echo 0 ;;
    "Z") echo 1 ;;
    "Z[1/2]") echo 2 ;;
    "Z[1/3]") echo 3 ;;
    *) echo 4 ;;
  esac
}

find_best_zt_in_dir() {
  local jdir="$1" op="$2" n="$3" fmt="$4"
  local best_r=999999 best_nnz=999999 best_f="" f out r nnz md
  shopt -s nullglob
  for f in "$jdir"/${fmt}_r*.scheme.txt; do
    grep -Eq '^(# field=ZT|ring=ZT)' "$f" || continue
    out=$(vstruct "$op" "$n" "$f" 2>/dev/null || true)
    [[ "$out" == *"mismatches=0"* ]] || continue
    r=$(awk '{for(i=1;i<=NF;i++) if($i~/^rank=/){sub(/^rank=/,"",$i); print $i; exit}}' <<< "$out")
    nnz=$(awk '{for(i=1;i<=NF;i++) if($i~/^nnz=/){sub(/^nnz=/,"",$i); print $i; exit}}' <<< "$out")
    md=$(awk '{for(i=1;i<=NF;i++) if($i~/^maxden=/){sub(/^maxden=/,"",$i); print $i; exit}}' <<< "$out")
    [[ -n "$r" && "$md" == "1" ]] || continue
    if [[ "$r" -lt "$best_r" ]] || [[ "$r" -eq "$best_r" && "$nnz" -lt "$best_nnz" ]]; then
      best_r="$r"; best_nnz="$nnz"; best_f="$f"
    fi
  done
  shopt -u nullglob
  if [[ -n "$best_f" ]]; then
    printf "%s\t%s\t%s\n" "$best_r" "$best_nnz" "$best_f"
  fi
}

find_lowest_mod4() {
  # ls + sort instead of a per-file bash loop: an "at R" run on a small format can leave >100k mod4 files
  # (kt6 54 in v94: 118k files, the bash loop ran for minutes with the GPU idle).
  local jdir="$1" fmt="$2" line
  [[ -d "$jdir/mod4" ]] || return 0
  line=$(ls -f "$jdir/mod4" | sed -nE "s/^(${fmt}_r([0-9]+)_.*\.scheme\.txt)$/\2\t\1/p" | sort -n -k1,1 | head -n 1)
  if [[ -n "$line" ]]; then
    printf "%s\t%s\n" "$(cut -f1 <<< "$line")" "$jdir/mod4/$(cut -f2 <<< "$line")"
  fi
}

scan_winners() {
  local jid="$1" jdir="$2" op="$3" n="$4" fmt="$5" thresh="$6"
  local win_str=""
  local best_r=999999 best_p=99 best_f="" best_ring="" best_den=999999 best_nnz=999999 best_cnt=0
  local best_zt_r=999999 best_zt_f="" best_zt_nnz=999999
  local f out r nnz md ring_tag rp
  shopt -s nullglob
  # Each file costs one or two fmm calls; an "at R" run on a small format can lift >300k schemes, which would make an
  # exhaustive scan take hours (kt6 54 in v91: 750k files, 7 h). Scan at most SCAN_MAX files (glob order is by
  # fingerprint hash, i.e. an effectively random sample) and note the truncation in the run log. 400 files take ~40 s
  # (6000 took ~10 min per job in v92 and pushed the cycle past its 45-min timeout); rescan big jobs offline if needed.
  local -a files=("$jdir"/lifted/${fmt}_r*.txt "$jdir"/${fmt}_r*.scheme.txt)
  local scan_max="${SCAN_MAX:-400}"
  if (( ${#files[@]} > scan_max )); then
    echo "[$(ts)] NOTE $jid: ${#files[@]} lifted files, scanning a sample of $scan_max (SCAN_MAX)" >&2
    files=("${files[@]:0:scan_max}")
  fi
  for f in "${files[@]}"; do
    if [[ "$f" != */lifted/* ]]; then
      grep -Eq '^(# field=ZT|ring=ZT)' "$f" || continue
    fi
    out=$(vstruct "$op" "$n" "$f" 2>/dev/null || true)
    [[ "$out" == *"mismatches=0"* ]] || continue
    r=$(awk '{for(i=1;i<=NF;i++) if($i~/^rank=/){sub(/^rank=/,"",$i); print $i; exit}}' <<< "$out")
    nnz=$(awk '{for(i=1;i<=NF;i++) if($i~/^nnz=/){sub(/^nnz=/,"",$i); print $i; exit}}' <<< "$out")
    md=$(awk '{for(i=1;i<=NF;i++) if($i~/^maxden=/){sub(/^maxden=/,"",$i); print $i; exit}}' <<< "$out")
    [[ -n "$r" && "$r" -le "$thresh" ]] || continue
    ring_tag="Q"
    if [[ "$md" == "1" ]]; then
      if "$FMM" verify "$f" 2>/dev/null | grep -q "(ternary)"; then ring_tag="Z_T"; else ring_tag="Z"; fi
    elif [[ "$md" == "2" ]]; then ring_tag="Z[1/2]"
    elif [[ "$md" == "3" ]]; then ring_tag="Z[1/3]"
    fi
    rp=$(ring_prio "$ring_tag")
    if [[ "$r" -lt "$best_r" ]]; then
      best_r="$r"; best_p="$rp"; best_f="$f"; best_ring="$ring_tag"; best_den="$md"; best_nnz="$nnz"; best_cnt=1
    elif [[ "$r" -eq "$best_r" ]]; then
      best_cnt=$((best_cnt + 1))
      if [[ "$rp" -lt "$best_p" ]] || \
         [[ "$rp" -eq "$best_p" && "$md" -lt "$best_den" ]] || \
         [[ "$rp" -eq "$best_p" && "$md" -eq "$best_den" && "$nnz" -lt "$best_nnz" ]]; then
        best_p="$rp"; best_f="$f"; best_ring="$ring_tag"; best_den="$md"; best_nnz="$nnz"
      fi
    fi
    if [[ "$ring_tag" == "Z_T" ]]; then
      if [[ "$r" -lt "$best_zt_r" ]] || [[ "$r" -eq "$best_zt_r" && "$nnz" -lt "$best_zt_nnz" ]]; then
        best_zt_r="$r"; best_zt_f="$f"; best_zt_nnz="$nnz"
      fi
    fi
  done
  shopt -u nullglob
  if [[ -n "$best_f" ]]; then
    printf "%s\t%s\t%s\t%s\t%s\t%s\t%s\n" "$jid" "$fmt" "$best_r" "$best_ring" "$best_den" "$best_nnz" "$best_f" >> "$WINNERS"
    win_str="${fmt}=${best_r}(${best_ring},d<=${best_den},nnz=${best_nnz},n=${best_cnt});"
  fi
  if [[ -n "$best_zt_f" && "$best_zt_f" != "$best_f" ]]; then
    printf "%s\t%s\t%s\t%s\t%s\t%s\t%s\n" "$jid" "$fmt" "$best_zt_r" "Z_T" "1" "$best_zt_nnz" "$best_zt_f" >> "$WINNERS"
    win_str="${win_str}${fmt}_ZT=${best_zt_r}(Z_T,nnz=${best_zt_nnz});"
  fi
  echo "${win_str:--}"
}

parse_json_field() {
  local line="$1" key="$2" def="${3:-0}"
  awk -v k="\"${key}\":" '
    {
      idx = index($0, k);
      if (idx == 0) { print "'"$def"'"; exit; }
      s = substr($0, idx + length(k));
      sub(/[^0-9.eE+-].*/, "", s);
      if (s == "") print "'"$def"'"; else print s;
    }
  ' <<< "$line"
}

LAST_WIN_FILE=""
LAST_WIN_RANK=999999
LAST_MOD4_FILE=""
LAST_MOD4_RANK=999999

run_seeded_f2() {
  local jid="$1" op="$2" n="$3" fmt="$4" start_file="$5" start_rank="$6"
  local harvest="$7" hmin="$8" hrank="$9" flags="${10}" walks="${11}" slack="${12}"
  local secs="${13}" seed="${14}" thr="${15}" win_thresh="${16}" extra="${17:-}"
  local jdir="$DIR/jobs/$jid"
  mkdir -p "$jdir"
  echo "[$(ts)] START $jid (seeded-f2 fmt=$fmt start=$start_rank harvest=$harvest hmin=$hmin hrank=$hrank flags=$flags walks=$walks slack=$slack secs=$secs seed=$seed thr=$thr extra=$extra)"
  local jline
  # v18: cap the ternary lift budget for n >= 7 (one large-dim tern4 hit froze lift workers for +60-121 s
  # after the GPU stopped in v108-v110); override with LIFT_BUDGET. PLUS_DENOM overrides --plus-denom 0.
  local -a lb_args=()
  if (( n >= 7 )); then lb_args=(--lift-budget "${LIFT_BUDGET:-65536}"); fi
  jline=$("$FMM" gpu \
    --ring f2 --start "$start_file" \
    --harvest "$harvest" --harvest-min "$hmin" --hensel-rank "$hrank" $extra "${lb_args[@]}" \
    --lift-threads "$thr" --pool-delta 0 --plateau 100000 --plus-denom "${PLUS_DENOM:-0}" \
    --flags "$flags" --walks "$walks" --slack "$slack" \
    --seconds "$secs" --seed "$seed" --out "$jdir" \
    2> "$jdir/stderr.log" | tail -n 1 || true)
  echo "$jline" > "$jdir/summary.json"
  local best_r tested gen4 tern4 lifted fps wins m4info
  best_r=$(parse_json_field "$jline" best_rank "$start_rank")
  tested=$(parse_json_field "$jline" lift_tested 0)
  gen4=$(parse_json_field "$jline" general_mod4_pass 0)
  tern4=$(parse_json_field "$jline" ternary_mod4_pass 0)
  lifted=$(parse_json_field "$jline" lifted 0)
  fps=$(parse_json_field "$jline" flips_per_s 0)
  wins=$(scan_winners "$jid" "$jdir" "$op" "$n" "$fmt" "$win_thresh")
  printf "%s\tseeded-f2\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t0\t%s\t%s\t%s\n" \
    "$jid" "$fmt" "$start_rank" "$best_r" "$tested" "$gen4" "$tern4" "$lifted" "$fps" \
    "$flags" "$slack" "$secs" "$seed" "$wins" >> "$SUMMARY"
  echo "[$(ts)] DONE  $jid best=$best_r tested=$tested gen4=$gen4 tern4=$tern4 lifted=$lifted fps=$fps winners=$wins"
  LAST_WIN_FILE=""
  LAST_WIN_RANK=999999
  if [[ "$wins" != "-" ]]; then
    local last_row
    last_row=$(awk -F'\t' -v j="$jid" '$1==j {print $3"\t"$7}' "$WINNERS" | sort -n | head -n 1)
    if [[ -n "$last_row" ]]; then
      LAST_WIN_RANK=$(cut -f1 <<< "$last_row")
      LAST_WIN_FILE=$(cut -f2 <<< "$last_row")
    fi
  fi
  LAST_MOD4_FILE=""
  LAST_MOD4_RANK=999999
  m4info=$(find_lowest_mod4 "$jdir" "$fmt" || true)
  if [[ -n "$m4info" ]]; then
    LAST_MOD4_RANK=$(cut -f1 <<< "$m4info")
    LAST_MOD4_FILE=$(cut -f2 <<< "$m4info")
  fi
}

run_seeded_f3() {
  local jid="$1" op="$2" n="$3" fmt="$4" start_file="$5" start_rank="$6"
  local harvest="$7" hmin="$8" flags="$9" walks="${10}" slack="${11}"
  local secs="${12}" seed="${13}" thr="${14}" win_thresh="${15}" extra="${16:-}"
  local jdir="$DIR/jobs/$jid"
  mkdir -p "$jdir"
  local rg="${SEEDED_RING:-f3}"
  echo "[$(ts)] START $jid (seeded-$rg fmt=$fmt start=$start_rank harvest=$harvest hmin=$hmin flags=$flags walks=$walks slack=$slack secs=$secs seed=$seed thr=$thr extra=$extra)"
  local jline
  jline=$("$FMM" gpu \
    --ring "$rg" --format "$fmt" --start "$start_file" \
    --harvest "$harvest" --harvest-min "$hmin" $extra \
    --lift-threads "$thr" --pool-delta "${POOL_DELTA:-2}" --pool-every "${POOL_EVERY:-5}" --plateau "${PLATEAU:-20000}" --plus-denom "${PLUS_DENOM:-0}" \
    --max-mod4-files "${MAX_MOD4_FILES:-200}" --max-lifted-files "${MAX_LIFTED_FILES:-1000}" \
    --flags "$flags" --walks "$walks" --slack "$slack" \
    --seconds "$secs" --seed "$seed" --out "$jdir" \
    2> "$jdir/stderr.log" | tail -n 1 || true)
  echo "$jline" > "$jdir/summary.json"
  local best_r tested gen4 tern4 lifted fps wins
  best_r=$(parse_json_field "$jline" best_rank "$start_rank")
  tested=$(parse_json_field "$jline" lift_tested 0)
  gen4=$(parse_json_field "$jline" general_mod4_pass 0)
  tern4=$(parse_json_field "$jline" ternary_mod4_pass 0)
  lifted=$(parse_json_field "$jline" lifted 0)
  fps=$(parse_json_field "$jline" flips_per_s 0)
  wins=$(scan_winners "$jid" "$jdir" "$op" "$n" "$fmt" "$win_thresh")
  printf "%s\tseeded-$rg\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\n" \
    "$jid" "$fmt" "$start_rank" "$best_r" "$tested" "$gen4" "$tern4" "$lifted" "$fps" \
    "$flags" "$slack" "${PLUS_DENOM:-0}" "$secs" "$seed" "$wins" >> "$SUMMARY"
  echo "[$(ts)] DONE  $jid best=$best_r tested=$tested mod9=$gen4 lifted=$lifted fps=$fps winners=$wins"
}

# D003: F5 search (cargo-v19+); same harvest/lift flow as F3 (5-adic Hensel in f3lift.rs).
run_seeded_f5() { SEEDED_RING=f5 run_seeded_f3 "$@"; }

# D007: Khoruzhii-style naive-start F3 descent (pd=0, plateau=20000, pool-delta=2, pool-every=5).
run_naive_f3() { POOL_DELTA=2 POOL_EVERY=5 PLATEAU=20000 PLUS_DENOM=0 SEEDED_RING=f3 run_seeded_f3 "$@"; }

LAST_RELAY_FILE=""
LAST_RELAY_RANK=999999

run_zt_relay() {
  local jid="$1" op="$2" n="$3" fmt="$4" start_file="$5" start_rank="$6"
  local flags="$7" walks="$8" slack="$9" plateau="${10}" secs="${11}" seed="${12}" win_thresh="${13}"
  local jdir="$DIR/jobs/$jid"
  mkdir -p "$jdir"
  echo "[$(ts)] START $jid (relay-zt fmt=$fmt start=$start_rank flags=$flags walks=$walks slack=$slack plateau=$plateau secs=$secs seed=$seed thresh=$win_thresh)"
  local deadline=$(($(date +%s) + secs))
  local cur_file="$start_file" cur_rank="$start_rank" hops=0 cur_seed="$seed" last_fps=0
  while true; do
    local now rem target step_dir sline fps best_info new_r new_f
    now=$(date +%s)
    rem=$((deadline - now))
    if [[ "$rem" -lt 3 ]]; then break; fi
    target=$((cur_rank - 1))
    step_dir="$jdir/hop_${hops}_r${cur_rank}"
    mkdir -p "$step_dir"
    "$FMM" gpu \
      --ring zt --format "$fmt" --start "$cur_file" \
      --walks "$walks" --slack "$slack" --flags "$flags" \
      --plateau "$plateau" --pool-delta 2 --pool-every 5 \
      --target "$target" --seconds "$rem" --seed "$cur_seed" \
      --out "$step_dir" \
      > "$step_dir/summary.json" 2> "$step_dir/stderr.log" || true
    sline=$(tail -n 1 "$step_dir/summary.json" 2>/dev/null || echo "{}")
    fps=$(parse_json_field "$sline" flips_per_s 0)
    if [[ "$fps" != "0" ]]; then last_fps="$fps"; fi
    best_info=$(find_best_zt_in_dir "$step_dir" "$op" "$n" "$fmt" || true)
    if [[ -n "$best_info" ]]; then
      new_r=$(cut -f1 <<< "$best_info")
      new_f=$(cut -f3 <<< "$best_info")
      if [[ "$new_r" -lt "$cur_rank" ]]; then
        cp "$new_f" "$jdir/$(basename "$new_f")"
        cur_rank="$new_r"
        cur_file="$jdir/$(basename "$new_f")"
        hops=$((hops + 1))
        cur_seed=$((cur_seed + 1000))
        echo "[$(ts)]   HOP $jid #$hops -> rank $cur_rank (fps=$last_fps rem=${rem}s)"
        continue
      fi
    fi
    break
  done
  local wins
  wins=$(scan_winners "$jid" "$jdir" "$op" "$n" "$fmt" "$win_thresh")
  printf "%s\trelay-zt\t%s\t%s\t%s\t%s\t0\t0\t%s\t%s\t%s\t%s\t2\t%s\t%s\t%s\n" \
    "$jid" "$fmt" "$start_rank" "$cur_rank" "$hops" "$hops" "$last_fps" \
    "$flags" "$slack" "$secs" "$seed" "$wins" >> "$SUMMARY"
  echo "[$(ts)] DONE  $jid best=$cur_rank hops=$hops fps=$last_fps winners=$wins"
  LAST_RELAY_FILE="$cur_file"
  LAST_RELAY_RANK="$cur_rank"
}

# q_to_f3 src dst fmt name: reduce a Q ('|'-separated, denominators coprime to 3) or Z_T scheme mod 3
# into the fmm F3 text format (one +/-/0 string per factor).
q_to_f3() {
  local src="$1" dst="$2" fmt="$3" name="$4"
  python3 - "$src" "$dst" "$fmt" "$name" <<'PY'
import sys, re
from fractions import Fraction
src, dst, fmt, name = sys.argv[1:5]
terms = [l.strip() for l in open(src, encoding="utf-8").read().splitlines() if re.match(r"^\d+:\s+", l.strip())]
ch = {0: "0", 1: "+", 2: "-"}
out = [f"# name={name}", f"# rank={len(terms)}", "# field=F3", f"shape={fmt}"]
for idx, tl in enumerate(terms):
    body = tl.split(":", 1)[1].strip()
    if "|" not in body:
        out.append(f"{idx}: {body}")
        continue
    parts = []
    for part in body.split("|"):
        s = ""
        for tok in part.strip().split(","):
            tok = tok.strip()
            if not tok:
                continue
            fr = Fraction(tok)
            if fr.denominator % 3 == 0:
                raise SystemExit(f"denominator divisible by 3 in {src} term {idx}")
            s += ch[(fr.numerator * pow(fr.denominator, -1, 3)) % 3]
        parts.append(s)
    out.append(f"{idx}: " + " ".join(parts))
open(dst, "w", encoding="utf-8").write("\n".join(out) + "\n")
PY
}
