//! Incremental byte-offset JSONL ingestor + independent Host & RTX 4090 sampler.
//!
//! Reads `<run-dir>/{meta.json, timeseries.jsonl, events.jsonl, spectrum.json}` strictly
//! read-only up to the last complete `\n`. Detects inode change or file truncation and
//! atomically resets the stale rows while bumping `runs.generation`.

use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use std::time::Duration;

use anyhow::Result;
use serde_json::Value;
use sqlx::SqlitePool;
use tokio::sync::watch;

use crate::settings::{RunSource, Settings};
use crate::time::utc_now_iso_and_epoch;

#[derive(Debug, Default, Clone, Copy)]
pub struct IngestStats {
    pub rows: usize,
    pub resets: usize,
}

/// Returns `true` if a live Linux process exists for `pid`.
pub fn pid_is_alive(pid: Option<i64>) -> bool {
    let Some(p) = pid.filter(|&v| v > 0) else {
        return false;
    };
    Path::new(&format!("/proc/{p}")).exists()
}

fn file_inode(meta: &fs::Metadata) -> i64 {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        meta.ino() as i64
    }
    #[cfg(not(unix))]
    {
        let _ = meta;
        0
    }
}

fn file_mtime_ns(meta: &fs::Metadata) -> i64 {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        meta.mtime().saturating_mul(1_000_000_000).saturating_add(meta.mtime_nsec())
    }
    #[cfg(not(unix))]
    {
        let _ = meta;
        0
    }
}

fn v_str<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v.get(k).and_then(|x| x.as_str())
}

fn v_i64(v: &Value, k: &str) -> Option<i64> {
    v.get(k).and_then(|x| x.as_i64().or_else(|| x.as_u64().map(|u| u as i64)))
}

fn v_f64(v: &Value, k: &str) -> Option<f64> {
    v.get(k).and_then(|x| x.as_f64())
}

/// Ingest or catch up a single run directory into SQLite.
pub async fn ingest_run(pool: &SqlitePool, src: &RunSource) -> Result<IngestStats> {
    let mut stats = IngestStats::default();
    let path_str = src.path.to_string_lossy().to_string();

    sqlx::query(
        "INSERT OR IGNORE INTO runs (id, label, path) VALUES (?1, ?2, ?3)",
    )
    .bind(&src.id)
    .bind(&src.id)
    .bind(&path_str)
    .execute(pool)
    .await?;

    // 1. meta.json (atomic snapshot written by cwc on start / resume / finish)
    let meta_path = src.path.join("meta.json");
    if let Ok(raw_meta) = fs::read_to_string(&meta_path)
        && let Ok(v) = serde_json::from_str::<Value>(&raw_meta)
    {
        let prev_meta: Option<(Option<String>,)> =
            sqlx::query_as("SELECT meta_json FROM runs WHERE id = ?1")
                .bind(&src.id)
                .fetch_optional(pool)
                .await?;
        let changed = prev_meta.and_then(|r| r.0).as_deref() != Some(raw_meta.as_str());
        if changed {
            let label = v_str(&v, "label").unwrap_or(&src.id);
            let mode = v_str(&v, "mode").unwrap_or("unknown");
            let target = v_str(&v, "target").unwrap_or("");
            let n = v_i64(&v, "n").unwrap_or(0);
            let d = v_i64(&v, "d").unwrap_or(0);
            let w = v_i64(&v, "w").unwrap_or(0);
            let base_m = v_i64(&v, "base_record_m").unwrap_or(0);
            let target_m = v_i64(&v, "target_m").unwrap_or(0);
            let islands = v_i64(&v, "islands").unwrap_or(0);
            let budget_sec = v_f64(&v, "budget_sec").unwrap_or(0.0);
            let status = v_str(&v, "status").unwrap_or("IDLE");
            let pid = v_i64(&v, "pid");
            let started_utc = v_str(&v, "started_utc");
            let updated_utc = v_str(&v, "updated_utc");
            let resumed_count = v_i64(&v, "resumed_count").unwrap_or(0);
            let source_sha256 = v_str(&v, "source_tree_sha256");
            let seed_path = v_str(&v, "seed_path");
            let seed_sha256 = v_str(&v, "seed_sha256");
            let seed_hull_dim = v_i64(&v, "seed_hull_dim").unwrap_or(0);

            sqlx::query(
                "UPDATE runs SET
                    label = ?2, path = ?3, mode = ?4, target = ?5,
                    n = ?6, d = ?7, w = ?8, base_record_m = ?9, target_m = ?10,
                    islands = ?11, budget_sec = ?12, status = ?13, pid = ?14,
                    started_utc = ?15, updated_utc = ?16, resumed_count = ?17,
                    source_sha256 = ?18, seed_path = ?19, seed_sha256 = ?20,
                    seed_hull_dim = ?21, meta_json = ?22, data_rev = data_rev + 1
                 WHERE id = ?1",
            )
            .bind(&src.id)
            .bind(label)
            .bind(&path_str)
            .bind(mode)
            .bind(target)
            .bind(n)
            .bind(d)
            .bind(w)
            .bind(base_m)
            .bind(target_m)
            .bind(islands)
            .bind(budget_sec)
            .bind(status)
            .bind(pid)
            .bind(started_utc)
            .bind(updated_utc)
            .bind(resumed_count)
            .bind(source_sha256)
            .bind(seed_path)
            .bind(seed_sha256)
            .bind(seed_hull_dim)
            .bind(&raw_meta)
            .execute(pool)
            .await?;
        }
    }

    // 2. spectrum.json (atomic snapshot updated periodically / on breakthroughs)
    let spec_path = src.path.join("spectrum.json");
    if let Ok(md) = fs::metadata(&spec_path) {
        let mtime_ns = file_mtime_ns(&md);
        let prev_mtime: i64 = sqlx::query_scalar("SELECT spectrum_mtime_ns FROM runs WHERE id = ?1")
            .bind(&src.id)
            .fetch_one(pool)
            .await
            .unwrap_or(0);
        if mtime_ns != prev_mtime
            && let Ok(raw_spec) = fs::read_to_string(&spec_path)
            && serde_json::from_str::<Value>(&raw_spec).is_ok()
        {
            sqlx::query(
                "UPDATE runs SET spectrum_json = ?2, spectrum_mtime_ns = ?3, data_rev = data_rev + 1 WHERE id = ?1",
            )
            .bind(&src.id)
            .bind(&raw_spec)
            .bind(mtime_ns)
            .execute(pool)
            .await?;
        }
    }

    // 3. timeseries.jsonl (incremental byte-offset tailer)
    let ts_st = ingest_jsonl(pool, &src.id, &src.path.join("timeseries.jsonl"), JsonlKind::Timeseries).await?;
    stats.rows += ts_st.rows;
    stats.resets += ts_st.resets;

    // 4. events.jsonl (incremental byte-offset tailer)
    let ev_st = ingest_jsonl(pool, &src.id, &src.path.join("events.jsonl"), JsonlKind::Events).await?;
    stats.rows += ev_st.rows;
    stats.resets += ev_st.resets;

    // 5. ml_refits.jsonl (Phase-4 online ML refit snapshots)
    let ml_st = ingest_jsonl(pool, &src.id, &src.path.join("ml_refits.jsonl"), JsonlKind::MlRefits).await?;
    stats.rows += ml_st.rows;
    stats.resets += ml_st.resets;

    Ok(stats)
}

#[derive(Clone, Copy)]
enum JsonlKind {
    Timeseries,
    Events,
    MlRefits,
}

async fn ingest_jsonl(
    pool: &SqlitePool,
    run_id: &str,
    path: &Path,
    kind: JsonlKind,
) -> Result<IngestStats> {
    let mut stats = IngestStats::default();
    let Ok(md) = fs::metadata(path) else {
        return Ok(stats);
    };
    let inode = file_inode(&md);
    let file_len = md.len() as i64;
    let file_key = path.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();

    let prev: Option<(i64, i64, i64)> = sqlx::query_as(
        "SELECT inode, byte_offset, generation FROM ingest_offsets WHERE run_id = ?1 AND file_path = ?2",
    )
    .bind(run_id)
    .bind(&file_key)
    .fetch_optional(pool)
    .await?;

    let (mut offset, file_gen, needs_reset) = match prev {
        Some((p_ino, p_off, p_gen))
            if p_ino != inode || file_len < p_off || !ends_line_at(path, p_off) =>
        {
            (0i64, p_gen + 1, true)
        }
        Some((_, p_off, p_gen)) => (p_off, p_gen, false),
        None => (0i64, 0i64, false),
    };

    if !needs_reset && file_len <= offset {
        return Ok(stats);
    }

    // Read only complete newline-terminated lines beyond `offset`.
    let mut complete_buf = Vec::new();
    let mut new_offset = offset;
    if file_len > offset {
        let mut f = File::open(path)?;
        f.seek(SeekFrom::Start(offset as u64))?;
        let mut raw = Vec::with_capacity((file_len - offset) as usize);
        f.read_to_end(&mut raw)?;
        if let Some(last_nl) = raw.iter().rposition(|&b| b == b'\n') {
            complete_buf.extend_from_slice(&raw[..=last_nl]);
            new_offset = offset + (last_nl + 1) as i64;
        }
    }

    if !needs_reset && complete_buf.is_empty() {
        return Ok(stats);
    }

    let mut tx = pool.begin().await?;
    if needs_reset {
        match kind {
            JsonlKind::Timeseries => {
                sqlx::query("DELETE FROM timeseries WHERE run_id = ?1 AND file_path = ?2")
                    .bind(run_id)
                    .bind(&file_key)
                    .execute(&mut *tx)
                    .await?;
            }
            JsonlKind::Events => {
                sqlx::query("DELETE FROM events WHERE run_id = ?1 AND file_path = ?2")
                    .bind(run_id)
                    .bind(&file_key)
                    .execute(&mut *tx)
                    .await?;
            }
            JsonlKind::MlRefits => {
                sqlx::query("DELETE FROM ml_refits WHERE run_id = ?1 AND file_path = ?2")
                    .bind(run_id)
                    .bind(&file_key)
                    .execute(&mut *tx)
                    .await?;
            }
        }
        sqlx::query("UPDATE runs SET generation = generation + 1, data_rev = data_rev + 1 WHERE id = ?1")
            .bind(run_id)
            .execute(&mut *tx)
            .await?;
        stats.resets += 1;
        offset = 0;
        let _ = offset;
    }

    let text = String::from_utf8_lossy(&complete_buf);
    let mut last_ts: Option<String> = None;
    let mut first_mode: Option<String> = None;
    let mut first_target: Option<String> = None;

    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        let Ok(v) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        let (now_iso, now_epoch) = utc_now_iso_and_epoch();
        let ts = v_str(&v, "ts").unwrap_or(&now_iso).to_string();
        let ts_epoch = v_i64(&v, "ts_epoch").unwrap_or(now_epoch);

        match kind {
            JsonlKind::Timeseries => {
                let mode = v_str(&v, "mode").map(str::to_string);
                let target = v_str(&v, "target").map(str::to_string);
                if first_mode.is_none() {
                    first_mode = mode.clone();
                }
                if first_target.is_none() {
                    first_target = target.clone();
                }
                sqlx::query(
                    "INSERT INTO timeseries (
                        run_id, file_path, ts, ts_epoch, elapsed_sec, mode, target,
                        moves_per_sec, sweeps_per_min, gpu_busy_pct,
                        modeb_ms, scan_ms, host_gap_ms,
                        best_m, coh_e_p1, coh_e_p2, coh_cw, coh_vc,
                        valid_ooh, valid_non_mod4, core_drift, drift, unique_states,
                        ovf_pct, too_large_pct, timeout_pct,
                        bbmc_p50_ms, bbmc_p95_ms, cand_p50, cand_p95, duplicates_seen,
                        payload_json
                    ) VALUES (
                        ?1, ?2, ?3, ?4, ?5, ?6, ?7,
                        ?8, ?9, ?10,
                        ?11, ?12, ?13,
                        ?14, ?15, ?16, ?17, ?18,
                        ?19, ?20, ?21, ?22, ?23,
                        ?24, ?25, ?26,
                        ?27, ?28, ?29, ?30, ?31,
                        ?32
                    )",
                )
                .bind(run_id)
                .bind(&file_key)
                .bind(&ts)
                .bind(ts_epoch)
                .bind(v_f64(&v, "elapsed_sec").unwrap_or(0.0))
                .bind(mode)
                .bind(target)
                .bind(v_f64(&v, "moves_per_sec"))
                .bind(v_f64(&v, "sweeps_per_min"))
                .bind(v_f64(&v, "gpu_busy_pct"))
                .bind(v_f64(&v, "modeb_ms"))
                .bind(v_f64(&v, "scan_ms"))
                .bind(v_f64(&v, "host_gap_ms"))
                .bind(v_i64(&v, "best_m"))
                .bind(v_i64(&v, "coh_e_p1"))
                .bind(v_i64(&v, "coh_e_p2"))
                .bind(v_i64(&v, "coh_cw"))
                .bind(v_i64(&v, "coh_vc"))
                .bind(v_i64(&v, "valid_ooh"))
                .bind(v_i64(&v, "valid_non_mod4"))
                .bind(v_i64(&v, "core_drift"))
                .bind(v_i64(&v, "drift"))
                .bind(v_i64(&v, "unique_states"))
                .bind(v_f64(&v, "ovf_pct"))
                .bind(v_f64(&v, "too_large_pct"))
                .bind(v_f64(&v, "timeout_pct"))
                .bind(v_f64(&v, "bbmc_p50_ms"))
                .bind(v_f64(&v, "bbmc_p95_ms"))
                .bind(v_i64(&v, "cand_p50"))
                .bind(v_i64(&v, "cand_p95"))
                .bind(v_i64(&v, "duplicates_seen"))
                .bind(line)
                .execute(&mut *tx)
                .await?;
            }
            JsonlKind::Events => {
                let event = v_str(&v, "event").unwrap_or("INFO");
                let message = v_str(&v, "message").unwrap_or("");
                sqlx::query(
                    "INSERT INTO events (run_id, file_path, ts, ts_epoch, event, message, payload_json)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                )
                .bind(run_id)
                .bind(&file_key)
                .bind(&ts)
                .bind(ts_epoch)
                .bind(event)
                .bind(message)
                .bind(line)
                .execute(&mut *tx)
                .await?;
            }
            JsonlKind::MlRefits => {
                let gate_open = v.get("gate_open").and_then(|x| x.as_bool()).unwrap_or(false) as i64;
                sqlx::query(
                    "INSERT INTO ml_refits (
                        run_id, file_path, ts, ts_epoch, elapsed_sec, refit_idx,
                        cost_r2, cost_mae, hard_auc, gate_open, pt_t_scale, payload_json
                    ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                )
                .bind(run_id)
                .bind(&file_key)
                .bind(&ts)
                .bind(ts_epoch)
                .bind(v_f64(&v, "elapsed_sec").unwrap_or(0.0))
                .bind(v_i64(&v, "refit_idx").unwrap_or(0))
                .bind(v_f64(&v, "cost_r2"))
                .bind(v_f64(&v, "cost_mae"))
                .bind(v_f64(&v, "hard_auc"))
                .bind(gate_open)
                .bind(v_f64(&v, "pt_t_scale"))
                .bind(line)
                .execute(&mut *tx)
                .await?;
            }
        }
        last_ts = Some(ts);
        stats.rows += 1;
    }

    // L-7: persist the offset whenever complete lines were consumed, even if none of them
    // parsed into rows (blank or malformed lines would otherwise be re-read on every poll).
    if needs_reset || stats.rows > 0 || new_offset != offset {
        sqlx::query(
            "INSERT INTO ingest_offsets (run_id, file_path, inode, byte_offset, generation)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT (run_id, file_path) DO UPDATE SET
                inode = excluded.inode,
                byte_offset = excluded.byte_offset,
                generation = excluded.generation",
        )
        .bind(run_id)
        .bind(&file_key)
        .bind(inode)
        .bind(new_offset)
        .bind(file_gen)
        .execute(&mut *tx)
        .await?;

        if let Some(ref ts) = last_ts {
            sqlx::query(
                "UPDATE runs SET
                    last_seen_ts = CASE WHEN last_seen_ts IS NULL OR last_seen_ts < ?2 THEN ?2 ELSE last_seen_ts END,
                    mode = CASE WHEN mode = 'unknown' AND ?3 IS NOT NULL THEN ?3 ELSE mode END,
                    target = CASE WHEN target = '' AND ?4 IS NOT NULL THEN ?4 ELSE target END,
                    data_rev = data_rev + 1
                 WHERE id = ?1",
            )
            .bind(run_id)
            .bind(ts)
            .bind(&first_mode)
            .bind(&first_target)
            .execute(&mut *tx)
            .await?;
        }
    }

    tx.commit().await?;
    Ok(stats)
}

/// Poll every configured/discovered run directory once.
pub async fn poll_once(pool: &SqlitePool, settings: &Settings) -> IngestStats {
    let mut total = IngestStats::default();
    for src in settings.discover_runs() {
        match ingest_run(pool, &src).await {
            Ok(st) => {
                total.rows += st.rows;
                total.resets += st.resets;
            }
            Err(e) => {
                tracing::warn!(run = %src.id, error = %e, "ingest failed");
            }
        }
    }
    total
}

/// Background JSONL polling loop; exits cleanly when `stop` becomes `true`.
pub async fn run_poller(pool: SqlitePool, settings: Settings, mut stop: watch::Receiver<bool>) {
    let interval = Duration::from_millis(settings.poll_ms);
    loop {
        tokio::select! {
            _ = stop.changed() => {
                if *stop.borrow() {
                    break;
                }
            }
            _ = tokio::time::sleep(interval) => {
                let _ = poll_once(&pool, &settings).await;
            }
        }
    }
}

// =========================================================================
// Independent Host CPU/RAM/RSS & RTX 4090 Telemetry Sampler (Pure Rust)
// =========================================================================

pub struct HostSamplerState {
    prev_total: u64,
    prev_idle: u64,
}

impl HostSamplerState {
    pub fn new() -> Self {
        let (t, i) = read_proc_cpu().unwrap_or((0, 0));
        Self {
            prev_total: t,
            prev_idle: i,
        }
    }
}

impl Default for HostSamplerState {
    fn default() -> Self {
        Self::new()
    }
}

fn read_proc_cpu() -> Option<(u64, u64)> {
    let txt = fs::read_to_string("/proc/stat").ok()?;
    let line = txt.lines().next()?;
    let nums: Vec<u64> = line
        .split_whitespace()
        .skip(1)
        .filter_map(|s| s.parse::<u64>().ok())
        .collect();
    if nums.len() < 4 {
        return None;
    }
    let idle = nums[3].saturating_add(*nums.get(4).unwrap_or(&0));
    let total: u64 = nums.iter().copied().sum();
    Some((total, idle))
}

fn read_proc_mem_gb() -> Option<(f64, f64)> {
    let txt = fs::read_to_string("/proc/meminfo").ok()?;
    let mut total_kb = None;
    let mut avail_kb = None;
    for line in txt.lines() {
        if let Some(rest) = line.strip_prefix("MemTotal:") {
            total_kb = rest.split_whitespace().next().and_then(|s| s.parse::<f64>().ok());
        } else if let Some(rest) = line.strip_prefix("MemAvailable:") {
            avail_kb = rest.split_whitespace().next().and_then(|s| s.parse::<f64>().ok());
        }
    }
    let tot = total_kb? / (1024.0 * 1024.0);
    let av = avail_kb? / (1024.0 * 1024.0);
    Some(((tot - av).max(0.0), tot))
}

fn read_proc_rss_mb(pid: i64) -> Option<f64> {
    let txt = fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
    for line in txt.lines() {
        if let Some(rest) = line.strip_prefix("VmRSS:") {
            let kb = rest.split_whitespace().next()?.parse::<f64>().ok()?;
            return Some(kb / 1024.0);
        }
    }
    None
}

/// L-7 rewrite fingerprint: a consumed prefix always ends with `\n`. If the byte before the
/// stored offset is not a newline, the file was rewritten in place (same inode, not shorter).
fn ends_line_at(path: &Path, offset: i64) -> bool {
    if offset <= 0 {
        return true;
    }
    let Ok(mut f) = File::open(path) else {
        return true;
    };
    let mut b = [0u8; 1];
    if f.seek(SeekFrom::Start((offset - 1) as u64)).is_err() || f.read_exact(&mut b).is_err() {
        return true;
    }
    b[0] == b'\n'
}

async fn query_nvidia_smi() -> Option<(f64, f64, f64, f64, f64, f64)> {
    let fut = tokio::process::Command::new("nvidia-smi")
        .kill_on_drop(true)
        .args([
            "--query-gpu=utilization.gpu,memory.used,memory.total,power.draw,temperature.gpu,clocks.current.graphics",
            "--format=csv,noheader,nounits",
        ])
        .output();
    let out = tokio::time::timeout(Duration::from_secs(2), fut).await.ok()?.ok()?;
    if !out.status.success() {
        return None;
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    let line = stdout.lines().next()?.trim();
    let parts: Vec<f64> = line
        .split(',')
        .filter_map(|p| p.trim().parse::<f64>().ok())
        .collect();
    if parts.len() < 6 {
        return None;
    }
    Some((
        parts[0],
        parts[1] / 1024.0,
        parts[2] / 1024.0,
        parts[3],
        parts[4],
        parts[5],
    ))
}

/// Capture one host + GPU telemetry sample and persist it to `host_gpu_samples`.
pub async fn sample_host_once(pool: &SqlitePool, state: &mut HostSamplerState) {
    let (ts, ts_epoch) = utc_now_iso_and_epoch();

    let cpu_util = read_proc_cpu().and_then(|(tot, idle)| {
        let dt = tot.saturating_sub(state.prev_total);
        let di = idle.saturating_sub(state.prev_idle);
        state.prev_total = tot;
        state.prev_idle = idle;
        if dt > 0 {
            Some(100.0 * (dt.saturating_sub(di) as f64) / (dt as f64))
        } else {
            None
        }
    });

    let (ram_used, ram_total) = match read_proc_mem_gb() {
        Some((u, t)) => (Some(u), Some(t)),
        None => (None, None),
    };

    let active_pid: Option<i64> = sqlx::query_scalar(
        "SELECT pid FROM runs WHERE status = 'ACTIVE' AND pid IS NOT NULL ORDER BY updated_utc DESC LIMIT 1",
    )
    .fetch_optional(pool)
    .await
    .ok()
    .flatten()
    .filter(|&p| pid_is_alive(Some(p)));

    let cwc_rss_mb = active_pid.and_then(read_proc_rss_mb);

    let (gpu_util, gpu_vram, gpu_vram_tot, gpu_power, gpu_temp, gpu_clock) =
        match query_nvidia_smi().await {
            Some((u, vu, vt, pw, tc, ck)) => (Some(u), Some(vu), Some(vt), Some(pw), Some(tc), Some(ck)),
            None => (None, None, None, None, None, None),
        };

    let _ = sqlx::query(
        "INSERT INTO host_gpu_samples (
            ts, ts_epoch, cpu_util_pct, ram_used_gb, ram_total_gb,
            cwc_pid, cwc_rss_mb, gpu_util_pct, gpu_vram_gb, gpu_vram_tot,
            gpu_power_w, gpu_temp_c, gpu_clock_mhz
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
    )
    .bind(&ts)
    .bind(ts_epoch)
    .bind(cpu_util)
    .bind(ram_used)
    .bind(ram_total)
    .bind(active_pid)
    .bind(cwc_rss_mb)
    .bind(gpu_util)
    .bind(gpu_vram)
    .bind(gpu_vram_tot)
    .bind(gpu_power)
    .bind(gpu_temp)
    .bind(gpu_clock)
    .execute(pool)
    .await;

    // Retain up to 7 days of host/GPU samples.
    let cutoff = ts_epoch - 7 * 86_400;
    let _ = sqlx::query("DELETE FROM host_gpu_samples WHERE ts_epoch < ?1")
        .bind(cutoff)
        .execute(pool)
        .await;
}

/// Background host/GPU polling loop; exits cleanly when `stop` becomes `true`.
pub async fn run_host_sampler(
    pool: SqlitePool,
    poll_sec: f64,
    mut stop: watch::Receiver<bool>,
) {
    let mut state = HostSamplerState::new();
    let interval = Duration::from_secs_f64(poll_sec.max(1.0));
    loop {
        tokio::select! {
            _ = stop.changed() => {
                if *stop.borrow() {
                    break;
                }
            }
            _ = tokio::time::sleep(interval) => {
                sample_host_once(&pool, &mut state).await;
            }
        }
    }
}
