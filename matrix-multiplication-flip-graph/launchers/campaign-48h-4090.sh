#!/usr/bin/env bash
# 48-hour reboot-resumable RTX 4090 campaign for structured MM (n=5..10) & Octonions.
#
# Features:
#   - Safe to re-run after a reboot/crash: completed jobs are tracked in
#     $OUT/done/<job_id>.done and skipped automatically.
#   - Single-instance flock prevents accidental overlapping GPU runs.
#   - Automatically harvests partial results from interrupted jobs before re-running.
#   - Automatically verifies every new candidate via `fmm verify-struct` (mismatches=0)
#     and chains the best verified scheme per format into subsequent cycles.
#   - Automatically projects wg8 -> kg8 whenever wg8 improves.
#   - Respects 62 GiB RAM / 0 Swap server budget (--lift-threads 12).
#
# Usage (from repository topic root or anywhere):
#   bash launchers/campaign-48h-4090.sh
# Or detached in background (creates log directory first):
#   mkdir -p work/raw/campaign-48h-4090 && nohup bash launchers/campaign-48h-4090.sh </dev/null >> work/raw/campaign-48h-4090/nohup.log 2>&1 &

set -uo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
cd "$ROOT"

OUT="${CAMPAIGN_OUT:-$ROOT/work/raw/campaign-48h-4090}"
RES="$ROOT/runs/20261129T1003Z-structured-formats-n6/results"
OCT_STARTS="$ROOT/runs/20261129T0915Z-octonion-r24-attack/starts"
OCT30="$ROOT/runs/20261129T0810Z-octonion-zt-recon/results/oct_r30_77d7c0d5ab1fa2d5.scheme.txt"
FMM="${FMM_BIN:-$ROOT/work/builds/cargo-v12/release/fmm}"
LIFT_THREADS="${LIFT_THREADS:-12}"

mkdir -p "$OUT/done" "$OUT/best" "$OUT/starts" "$OUT/jobs"

# Single-instance lock (released automatically by OS on crash/reboot).
exec 9>"$OUT/campaign.lock"
if ! flock -n 9; then
  echo "[ERROR] campaign-48h-4090 is already running (lock: $OUT/campaign.lock)." >&2
  exit 1
fi

LOG="$OUT/master.log"
WINNERS="$OUT/WINNERS.tsv"
if [ ! -f "$WINNERS" ]; then
  printf "utc\tjob_id\tformat\told_rank\tnew_rank\tnnz\tdenominators\tfile\n" > "$WINNERS"
fi

log() {
  printf "[%s] %s\n" "$(date -u +%FT%TZ)" "$*" | tee -a "$LOG"
}

# Ensure fmm GPU binary with S=14 (448 slots) exists.
if [ ! -x "$FMM" ]; then
  log "Building fmm GPU binary at $FMM ..."
  # shellcheck disable=SC1091
  source "$ROOT/code/env.sh"
  export FMM_NVCC_DEFS="-DFMM_COMPACT -DFMM_ZT_FAST -DFMM_F2_EXACT -DFMM_LEAN_RNG"
  CARGO_TARGET_DIR="$ROOT/work/builds/cargo-v12" \
    cargo build --manifest-path "$ROOT/code/fmm/Cargo.toml" --release -j 4
  FMM="$ROOT/work/builds/cargo-v12/release/fmm"
fi

log "=== START / RESUME campaign-48h-4090 (FMM=$FMM, OUT=$OUT, LIFT_THREADS=$LIFT_THREADS) ==="

# Parse rank/nnz/denoms from `fmm verify-struct OP N FILE`.
# Returns 0 iff mismatches=0 and sets V_RANK, V_NNZ, V_DENS, V_MAXDEN.
verify_scheme() {
  local op="$1" n="$2" file="$3"
  [ -f "$file" ] || return 1
  local out
  if [ "$op" = "oct" ]; then
    out=$("$FMM" verify-struct oct 8 "$file" 2>/dev/null) || return 1
  else
    out=$("$FMM" verify-struct "$op" "$n" "$file" 2>/dev/null) || return 1
  fi
  echo "$out" | grep -q "mismatches=0" || return 1
  V_RANK=$(echo "$out" | sed -n 's/.*rank=\([0-9]*\).*/\1/p')
  V_NNZ=$(echo "$out" | sed -n 's/.*nnz=\([0-9]*\).*/\1/p')
  V_DENS=$(echo "$out" | sed -n 's/.*denominators=\(\[[^]]*\][^ ]*\).*/\1/p')
  [ -n "$V_RANK" ] || return 1
  return 0
}

# Project wg8 -> kg8 (drop diagonal entries of mode A) and promote if better.
project_wg8_to_kg8() {
  local src="$1" job_id="$2"
  local tmp="$OUT/starts/kg8_proj_tmp.scheme.txt"
  awk '
  BEGIN { split("1 9 16 22 27 31 34 36", d, " "); for (k in d) diag[d[k]] = 1; cnt = 0; }
  /^#/ { if ($0 !~ /^# rank=/) print; next }
  /^shape=/ { print "shape=kg8"; next }
  /^[0-9]+:/ {
    a = $2; out = ""; nz = 0;
    for (i = 1; i <= length(a); i++) {
      if (!(i in diag)) { ch = substr(a, i, 1); out = out ch; if (ch != "0") nz = 1; }
    }
    if (nz) { lines[cnt] = cnt ": " out " " $3 " " $4; cnt++; }
    next
  }
  END { for (i = 0; i < cnt; i++) print lines[i]; }
  ' "$src" > "$tmp"
  maybe_promote "kg" "8" "$tmp" "${job_id}_proj"
}

# Project ww8 -> kk8 (drop diagonal entries of modes A and B) and promote if better.
project_ww8_to_kk8() {
  local src="$1" job_id="$2"
  local tmp="$OUT/starts/kk8_proj_tmp.scheme.txt"
  awk '
  BEGIN { split("1 9 16 22 27 31 34 36", d, " "); for (k in d) diag[d[k]] = 1; cnt = 0; }
  /^#/ { if ($0 !~ /^# rank=/) print; next }
  /^shape=/ { print "shape=kk8"; next }
  /^[0-9]+:/ {
    a = $2; b = $3; oa = ""; ob = ""; nza = 0; nzb = 0;
    for (i = 1; i <= length(a); i++) {
      if (!(i in diag)) {
        ca = substr(a, i, 1); oa = oa ca; if (ca != "0") nza = 1;
        cb = substr(b, i, 1); ob = ob cb; if (cb != "0") nzb = 1;
      }
    }
    if (nza && nzb) { lines[cnt] = cnt ": " oa " " ob " " $4; cnt++; }
    next
  }
  END { for (i = 0; i < cnt; i++) print lines[i]; }
  ' "$src" > "$tmp"
  maybe_promote "kk" "8" "$tmp" "${job_id}_proj"
}

# Promote FILE into $OUT/best/${fmt}.scheme.txt if verified and strictly lower rank
# (or equal rank and strictly cleaner/smaller nnz if initial seed not yet present).
maybe_promote() {
  local op="$1" n="$2" file="$3" job_id="$4"
  local fmt="${op}${n}"
  [ "$op" = "oct" ] && fmt="oct"
  verify_scheme "$op" "$n" "$file" || return 1
  local new_r="$V_RANK" new_nnz="$V_NNZ" new_dens="$V_DENS"
  local best_file="$OUT/best/${fmt}.scheme.txt"
  local best_rank_file="$OUT/best/${fmt}.rank"
  local old_r=999999
  if [ -f "$best_rank_file" ]; then
    old_r=$(cat "$best_rank_file")
  fi
  if [ "$new_r" -lt "$old_r" ]; then
    cp "$file" "$best_file"
    echo "$new_r" > "$best_rank_file"
    if [ "$old_r" -lt 999999 ]; then
      log "NEW RECORD [$fmt] $old_r -> $new_r (nnz=$new_nnz dens=$new_dens) from $job_id"
      printf "%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\n" \
        "$(date -u +%FT%TZ)" "$job_id" "$fmt" "$old_r" "$new_r" "$new_nnz" "$new_dens" "$file" >> "$WINNERS"
    fi
    if [ "$fmt" = "wg8" ] && grep -q '^# field=ZT$' "$best_file" 2>/dev/null; then
      project_wg8_to_kg8 "$best_file" "$job_id" || true
    fi
    if [ "$fmt" = "ww8" ] && grep -q '^# field=ZT$' "$best_file" 2>/dev/null; then
      project_ww8_to_kk8 "$best_file" "$job_id" || true
    fi
    return 0
  fi
  return 1
}

# Scan a job directory for any lifted *_q.txt (F3) or *.scheme.txt (ZT) improvements.
harvest_dir() {
  local op="$1" n="$2" ring="$3" dir="$4" job_id="$5"
  [ -d "$dir" ] || return 0
  if [ "$ring" = "F3" ]; then
    [ -d "$dir/lifted" ] || return 0
    # Find minimum rank file in lifted/
    local f best_r=999999 best_f="" best_nnz=999999999
    for f in "$dir/lifted/"*_q.txt; do
      [ -f "$f" ] || continue
      local r
      r=$(basename "$f" | sed -n 's/.*_r\([0-9]*\)_.*/\1/p')
      [ -n "$r" ] || continue
      if [ "$r" -lt "$best_r" ]; then
        if verify_scheme "$op" "$n" "$f"; then
          best_r="$V_RANK"; best_nnz="$V_NNZ"; best_f="$f"
        fi
      elif [ "$r" -eq "$best_r" ] && [ -n "$best_f" ]; then
        if verify_scheme "$op" "$n" "$f"; then
          if [ "$V_NNZ" -lt "$best_nnz" ]; then
            best_nnz="$V_NNZ"; best_f="$f"
          fi
        fi
      fi
    done
    if [ -n "$best_f" ]; then
      maybe_promote "$op" "$n" "$best_f" "$job_id" || true
    fi
  else
    # ZT: check lowest-rank *.scheme.txt strictly better than current best
    local fmt="${op}${n}"
    [ "$op" = "oct" ] && fmt="oct"
    local cur_best=999999
    [ -f "$OUT/best/${fmt}.rank" ] && cur_best=$(cat "$OUT/best/${fmt}.rank")
    local f
    for f in $(ls -1 "$dir/"*.scheme.txt 2>/dev/null | sort); do
      [ -f "$f" ] || continue
      local r
      r=$(basename "$f" | sed -n 's/.*_r\([0-9]*\)_.*/\1/p')
      if [ -n "$r" ] && [ "$r" -ge "$cur_best" ]; then
        continue
      fi
      if maybe_promote "$op" "$n" "$f" "$job_id"; then
        cur_best=$(cat "$OUT/best/${fmt}.rank")
      fi
    done
  fi
}

# Seed $OUT/best/ from committed repository records (only improves or initializes).
seed_best() {
  local op="$1" n="$2" file="$3"
  [ -f "$file" ] || return 0
  maybe_promote "$op" "$n" "$file" "seed" || true
}

log "Seeding baseline best schemes into $OUT/best/ ..."
seed_best st 10 "$RES/st10_r334_q.scheme.txt"
seed_best kt 10 "$RES/kt10_r320_q.scheme.txt"
seed_best wt 10 "$RES/wt10_r352_q.scheme.txt"
seed_best st 9  "$RES/st9_r252_q.scheme.txt"
seed_best wt 9  "$RES/wt9_r265_q.scheme.txt"
seed_best kt 9  "$RES/kt9_r243_q.scheme.txt"
seed_best ut 9  "$RES/ut9_r148_zt.scheme.txt"
seed_best uu 9  "$RES/uu9_r149_q.scheme.txt"
seed_best sg 8  "$RES/sg8_r288_zt.scheme.txt"
seed_best wg 8  "$RES/wg8_r288_zt.scheme.txt"
seed_best kg 8  "$RES/kg8_r280_zt.scheme.txt"
seed_best ss 8  "$RES/ss8_r286_zt.scheme.txt"
seed_best sw 8  "$RES/sw8_r272_zt.scheme.txt"
seed_best ww 8  "$RES/ww8_r270_zt.scheme.txt"
seed_best sk 8  "$RES/sk8_r242_zt.scheme.txt"
seed_best kk 8  "$RES/kk8_r238_zt.scheme.txt"
seed_best wt 8  "$RES/wt8_r172_q.scheme.txt"
seed_best st 8  "$RES/st8_r174_q.scheme.txt"
seed_best kt 8  "$RES/kt8_r157_q.scheme.txt"
seed_best uk 8  "$RES/uk8_r193_zt.scheme.txt"
seed_best us 8  "$RES/us8_r197_zt.scheme.txt"
seed_best uw 8  "$RES/uw8_r200_zt.scheme.txt"
seed_best sw 7  "$RES/sw7_r184_zt.scheme.txt"
seed_best ww 7  "$RES/ww7_r183_zt.scheme.txt"
seed_best sk 7  "$RES/sk7_r161_zt.scheme.txt"
seed_best ss 7  "$RES/ss7_r194_zt.scheme.txt"
seed_best kk 7  "$RES/kk7_r169_zt.scheme.txt"
seed_best uw 7  "$RES/uw7_r137_q.scheme.txt"
seed_best uk 7  "$RES/uk7_r131_zt.scheme.txt"
seed_best us 7  "$RES/us7_r135_zt.scheme.txt"
seed_best ul 7  "$RES/ul7_r126_zt.scheme.txt"
seed_best st 7  "$RES/st7_r93_q.scheme.txt"
seed_best wt 7  "$RES/wt7_r105_zt.scheme.txt"
seed_best kt 7  "$RES/kt7_r96_zt.scheme.txt"
seed_best ug 7  "$RES/ug7_r174_q.scheme.txt"
seed_best uk 6  "$RES/uk6_r82_q.scheme.txt"
seed_best uw 6  "$RES/uw6_r88_q.scheme.txt"
seed_best wt 6  "$RES/wt6_r67_q.scheme.txt"
seed_best sw 6  "$RES/sw6_r117_zt.scheme.txt"
seed_best ww 6  "$RES/ww6_r114_q.scheme.txt"
seed_best ug 6  "$RES/ug6_r106_q.scheme.txt"
seed_best kk 6  "$RES/kk6_r97_zt.scheme.txt"
seed_best kk 5  "$RES/kk5_r45_zt.scheme.txt"
seed_best sw 5  "$RES/sw5_r60_q.scheme.txt"
seed_best ww 5  "$RES/ww5_r66_q.scheme.txt"
seed_best ss 5  "$RES/ss5_r58_q.scheme.txt"
seed_best uw 5  "$RES/uw5_r53_zt.scheme.txt"

# Run one F3 job from the current best scheme of (op, n), with checkpoint/resume.
run_f3_job() {
  local id="$1" op="$2" n="$3" flags="$4" walks="$5" slack="$6" plat="$7" secs="$8" seed="$9"
  local fmt="${op}${n}"
  local done_f="$OUT/done/${id}.done"
  local dir="$OUT/jobs/$id"
  if [ -f "$done_f" ]; then
    log "SKIP (done) $id"
    return 0
  fi
  # Harvest any partial results left over from a pre-reboot interruption.
  if [ -d "$dir" ]; then
    log "RECOVER partial outputs from interrupted $id ..."
    harvest_dir "$op" "$n" "F3" "$dir" "${id}_partial"
    rm -rf "$dir"
  fi
  local best_src="$OUT/best/${fmt}.scheme.txt"
  if [ ! -f "$best_src" ]; then
    log "WARN [$id] missing best start $best_src; skipping."
    return 0
  fi
  local cur_r
  cur_r=$(cat "$OUT/best/${fmt}.rank")
  local harv=$((cur_r - 1))
  local f3start="$OUT/starts/${id}.f3.txt"
  if ! "$FMM" to-f3 "$op" "$n" "$best_src" > "$f3start" 2>/dev/null; then
    log "WARN [$id] to-f3 failed on $best_src (divisible by 3?); skipping."
    echo "SKIP_TO_F3" > "$done_f"
    return 0
  fi
  mkdir -p "$dir"
  log "RUN [$id] F3 $fmt start=$cur_r harv=$harv fl=$flags w=$walks sl=$slack plat=$plat secs=$secs seed=$seed"
  "$FMM" gpu --start "$f3start" --walks "$walks" \
    --flags "$flags" --islands 4 --probes 16 --slack "$slack" --plateau "$plat" --plus-denom 4 \
    --pool-delta 2 --pool-every 5 --seconds "$secs" --seed "$seed" \
    --harvest "$harv" --hensel-rank "$harv" --lift-threads "$LIFT_THREADS" \
    --out "$dir" > "$dir/run.log" 2>&1 || log "WARN [$id] non-zero exit"
  harvest_dir "$op" "$n" "F3" "$dir" "$id"
  local summary
  summary=$(tail -n 1 "$dir/run.log" 2>/dev/null || echo "{}")
  log "DONE [$id] best_now=$(cat "$OUT/best/${fmt}.rank") $summary"
  echo "$summary" > "$done_f"
}

# Run one S64 Z_T job from the current best Z_T scheme of (op, n), with checkpoint/resume.
run_zt_job() {
  local id="$1" op="$2" n="$3" walks="$4" slack="$5" plat="$6" secs="$7" seed="$8"
  local fmt="${op}${n}"
  local done_f="$OUT/done/${id}.done"
  local dir="$OUT/jobs/$id"
  if [ -f "$done_f" ]; then
    log "SKIP (done) $id"
    return 0
  fi
  if [ -d "$dir" ]; then
    log "RECOVER partial outputs from interrupted $id ..."
    harvest_dir "$op" "$n" "ZT" "$dir" "${id}_partial"
    rm -rf "$dir"
  fi
  local best_src="$OUT/best/${fmt}.scheme.txt"
  if [ ! -f "$best_src" ] || ! grep -q '^# field=ZT$' "$best_src" 2>/dev/null; then
    log "WARN [$id] best scheme for $fmt is not ZT; skipping ZT job."
    echo "SKIP_NOT_ZT" > "$done_f"
    return 0
  fi
  local cur_r
  cur_r=$(cat "$OUT/best/${fmt}.rank")
  mkdir -p "$dir"
  log "RUN [$id] ZT $fmt start=$cur_r w=$walks sl=$slack plat=$plat secs=$secs seed=$seed"
  "$FMM" gpu --start "$best_src" --walks "$walks" \
    --flags 29 --islands 4 --probes 16 --slack "$slack" --plateau "$plat" --plus-denom 4 \
    --pool-delta 2 --pool-every 5 --seconds "$secs" --seed "$seed" \
    --out "$dir" > "$dir/run.log" 2>&1 || log "WARN [$id] non-zero exit"
  harvest_dir "$op" "$n" "ZT" "$dir" "$id"
  local summary
  summary=$(tail -n 1 "$dir/run.log" 2>/dev/null || echo "{}")
  log "DONE [$id] best_now=$(cat "$OUT/best/${fmt}.rank") $summary"
  echo "$summary" > "$done_f"
}

# Run one Octonion job (F3 25->24 Q or ZT 30-><30).
run_oct_job() {
  local id="$1" mode="$2" start_file="$3" flags="$4" slack="$5" plat="$6" secs="$7" seed="$8"
  local done_f="$OUT/done/${id}.done"
  local dir="$OUT/jobs/$id"
  if [ -f "$done_f" ]; then
    log "SKIP (done) $id"
    return 0
  fi
  [ -f "$start_file" ] || { log "WARN [$id] missing $start_file"; return 0; }
  rm -rf "$dir"
  mkdir -p "$dir"
  if [ "$mode" = "F3" ]; then
    log "RUN [$id] OCT F3 start=$(basename "$start_file") fl=$flags sl=$slack plat=$plat secs=$secs seed=$seed"
    "$FMM" gpu --start "$start_file" --walks 4096 \
      --flags "$flags" --islands 4 --probes 16 --slack "$slack" --plateau "$plat" --plus-denom 4 \
      --pool-delta 2 --pool-every 20 --seconds "$secs" --seed "$seed" \
      --harvest 24 --hensel-rank 24 --lift-threads "$LIFT_THREADS" \
      --out "$dir" > "$dir/run.log" 2>&1 || log "WARN [$id] non-zero exit"
    local nl
    nl=$(find "$dir/lifted" -name '*_q.txt' 2>/dev/null | wc -l || true)
    log "DONE [$id] oct_r24_lifts=$nl $(tail -n 1 "$dir/run.log")"
    if [ "$nl" -gt 0 ]; then
      log "!!! BREAKTHROUGH: OCTONION <= 24 Q LIFT FOUND IN $dir/lifted !!!"
      for f in "$dir/lifted/"*_q.txt; do
        [ -f "$f" ] || continue
        if verify_scheme oct 8 "$f" && [ "$V_RANK" -le 24 ]; then
          cp "$f" "$OUT/best/oct.scheme.txt"
          echo "$V_RANK" > "$OUT/best/oct.rank"
          printf "%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\n" \
            "$(date -u +%FT%TZ)" "$id" "oct" "25" "$V_RANK" "$V_NNZ" "$V_DENS" "$f" >> "$WINNERS"
        fi
      done
    fi
  else
    log "RUN [$id] OCT ZT start=$(basename "$start_file") fl=$flags sl=$slack plat=$plat secs=$secs seed=$seed"
    "$FMM" gpu --start "$start_file" --walks 4096 \
      --flags "$flags" --islands 4 --probes 16 --slack "$slack" --plateau "$plat" --plus-denom 4 \
      --pool-delta 2 --pool-every 10 --seconds "$secs" --seed "$seed" \
      --out "$dir" > "$dir/run.log" 2>&1 || log "WARN [$id] non-zero exit"
    for f in "$dir/"*.scheme.txt; do
      [ -f "$f" ] || continue
      if verify_scheme oct 8 "$f" && [ "$V_RANK" -lt 30 ]; then
        cp "$f" "$OUT/best/oct_zt.scheme.txt"
        echo "$V_RANK" > "$OUT/best/oct_zt.rank"
        log "!!! BREAKTHROUGH: OCTONION Z_T < 30 FOUND: rank=$V_RANK ($f) !!!"
        printf "%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\n" \
          "$(date -u +%FT%TZ)" "$id" "oct_zt" "30" "$V_RANK" "$V_NNZ" "$V_DENS" "$f" >> "$WINNERS"
      fi
    done
    log "DONE [$id] $(tail -n 1 "$dir/run.log")"
  fi
  tail -n 1 "$dir/run.log" > "$done_f" 2>/dev/null || echo "DONE" > "$done_f"
}

# ==============================================================================
# 6 CYCLES x ~8 HOURS = ~48 HOURS TOTAL ON RTX 4090
# Each cycle uses distinct seeds and automatically chains from $OUT/best/!
# ==============================================================================

OCT_LIST=("$OCT_STARTS"/*.scheme.txt)
NUM_OCT=${#OCT_LIST[@]}

for cyc in 1 2 3 4 5 6; do
  BASE_SEED=$((48000 + cyc * 1000))
  # Alternate flags 233 and 1257 across cycles on high-rank formats for basin diversity!
  if (( cyc % 2 == 1 )); then
    HI_FL=233
    ST9_FL=1257
  else
    HI_FL=1257
    ST9_FL=233
  fi

  log "================ CYCLE $cyc / 6 (BASE_SEED=$BASE_SEED, HI_FL=$HI_FL) ================"

  # --- Track 1: High-rank n=9 & n=10 (~1h 40m per cycle) ---
  run_f3_job "c${cyc}_01_st10" st 10 "$HI_FL"  2048 8 2000 1200 $((BASE_SEED + 1))
  run_f3_job "c${cyc}_02_st9"  st 9  "$ST9_FL" 2048 8 2000 1200 $((BASE_SEED + 2))
  run_f3_job "c${cyc}_03_wt9"  wt 9  "$HI_FL"  2048 8 2000 1200 $((BASE_SEED + 3))
  run_f3_job "c${cyc}_04_kt9"  kt 9  "$HI_FL"  2048 8 2000  900 $((BASE_SEED + 4))
  run_zt_job "c${cyc}_05_ut9"  ut 9            3072 8 2000  600 $((BASE_SEED + 5))
  run_f3_job "c${cyc}_06_uu9"  uu 9  233       3072 8 1000  600 $((BASE_SEED + 6))

  # --- Track 2: n=8 wide Z_T + F3 polish (~2h 40m per cycle) ---
  run_zt_job "c${cyc}_07_sg8"  sg 8            2048 8 2000  900 $((BASE_SEED + 7))
  run_zt_job "c${cyc}_08_wg8"  wg 8            2048 8 2000  900 $((BASE_SEED + 8))
  run_zt_job "c${cyc}_09_ss8"  ss 8            2048 8 2000  900 $((BASE_SEED + 9))
  run_zt_job "c${cyc}_10_sw8"  sw 8            2048 8 2000  900 $((BASE_SEED + 10))
  run_zt_job "c${cyc}_11_ww8"  ww 8            2048 8 2000  900 $((BASE_SEED + 11))
  run_zt_job "c${cyc}_12_sk8"  sk 8            3072 8 2000  900 $((BASE_SEED + 12))
  run_f3_job "c${cyc}_13_kk8"  kk 8  "$HI_FL"  2048 6 2000  900 $((BASE_SEED + 13))
  run_f3_job "c${cyc}_14_wt8"  wt 8  233       3072 8 1500  600 $((BASE_SEED + 14))
  run_f3_job "c${cyc}_15_st8"  st 8  233       3072 8 1500  600 $((BASE_SEED + 15))
  run_f3_job "c${cyc}_16_kt8"  kt 8  233       3072 8 1500  600 $((BASE_SEED + 16))
  run_zt_job "c${cyc}_17_uk8"  uk 8            3072 8 2000  600 $((BASE_SEED + 17))
  run_zt_job "c${cyc}_18_us8"  us 8            3072 8 2000  600 $((BASE_SEED + 18))
  run_zt_job "c${cyc}_19_uw8"  uw 8            3072 8 2000  600 $((BASE_SEED + 19))

  # --- Track 3: n=7 fine F3 & Z_T polish (~1h 30m per cycle) ---
  run_f3_job "c${cyc}_20_st7"  st 7  233       3072 8 1000  600 $((BASE_SEED + 20))
  run_f3_job "c${cyc}_21_wt7"  wt 7  233       3072 8 1000  600 $((BASE_SEED + 21))
  run_f3_job "c${cyc}_22_uw7"  uw 7  233       3072 8 1000  600 $((BASE_SEED + 22))
  run_f3_job "c${cyc}_23_uk7"  uk 7  233       3072 8 1000  600 $((BASE_SEED + 23))
  run_f3_job "c${cyc}_24_sk7"  sk 7  233       3072 8 1000  600 $((BASE_SEED + 24))
  run_f3_job "c${cyc}_25_sw7"  sw 7  233       3072 8 1000  600 $((BASE_SEED + 25))
  run_f3_job "c${cyc}_26_ww7"  ww 7  233       3072 8 1000  600 $((BASE_SEED + 26))
  run_f3_job "c${cyc}_27_kk7"  kk 7  233       3072 8 1000  600 $((BASE_SEED + 27))
  run_f3_job "c${cyc}_28_ug7"  ug 7  233       2048 8 1000  600 $((BASE_SEED + 28))

  # --- Track 4: n=5 & n=6 published/uncharted record hunt (~1h 15m per cycle) ---
  run_f3_job "c${cyc}_29_kk5"  kk 5  233       4096 8 1000  450 $((BASE_SEED + 29))
  run_f3_job "c${cyc}_30_sw5"  sw 5  233       4096 8 1000  450 $((BASE_SEED + 30))
  run_f3_job "c${cyc}_31_ww5"  ww 5  233       4096 8 1000  450 $((BASE_SEED + 31))
  run_f3_job "c${cyc}_32_ss5"  ss 5  233       4096 8 1000  450 $((BASE_SEED + 32))
  run_f3_job "c${cyc}_33_uw5"  uw 5  233       4096 8 1000  450 $((BASE_SEED + 33))
  run_f3_job "c${cyc}_34_uk6"  uk 6  233       3072 8 1000  450 $((BASE_SEED + 34))
  run_f3_job "c${cyc}_35_uw6"  uw 6  233       3072 8 1000  450 $((BASE_SEED + 35))
  run_f3_job "c${cyc}_36_wt6"  wt 6  233       3072 8 1000  450 $((BASE_SEED + 36))
  run_f3_job "c${cyc}_37_sw6"  sw 6  233       3072 8 1000  450 $((BASE_SEED + 37))
  run_f3_job "c${cyc}_38_ww6"  ww 6  233       3072 8 1000  450 $((BASE_SEED + 38))

  # --- Track 5: Octonions deep hunt (~45m/cycle) ---
  # Note: The 8-variable octonion norm form is isotropic over Q_p for every prime p
  # (so O tensor Q_p is always split octonions). Therefore we allocate 2/3 of Track 5
  # to direct Z_T (< 30, pure integers, no p-adic split branch) and 1/3 to local F3
  # perturbations starting from liftable rank-25 division-octonion schemes.
  if [ "$NUM_OCT" -gt 0 ]; then
    O1="${OCT_LIST[$(( (cyc - 1) % NUM_OCT ))]}"
    run_oct_job "c${cyc}_39_oct_f3" F3 "$O1" 233 14 1000 900 $((BASE_SEED + 39))
  fi
  run_oct_job "c${cyc}_40_oct_zta" ZT "$OCT30"  29 16 1000 900 $((BASE_SEED + 40))
  run_oct_job "c${cyc}_41_oct_ztb" ZT "$OCT30" 541 12  500 900 $((BASE_SEED + 41))
done

log "=== ALL 6 CYCLES (~48h) COMPLETE! Run launchers/harvest-48h.sh to inspect all winners. ==="
