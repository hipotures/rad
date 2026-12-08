//! SQLite read-model queries, KPI computation, and diagnostics builders.

use anyhow::Result;
use serde::Serialize;
use serde_json::{Value, json};
use sqlx::{FromRow, SqlitePool};

use crate::services::ingest::pid_is_alive;
use crate::time::utc_now_iso_and_epoch;

#[derive(Debug, Clone, FromRow)]
pub struct RunRow {
    pub id: String,
    pub label: String,
    pub path: String,
    pub mode: String,
    pub target: String,
    pub n: i64,
    pub d: i64,
    pub w: i64,
    pub base_record_m: i64,
    pub target_m: i64,
    pub islands: i64,
    pub budget_sec: f64,
    pub status: String,
    pub pid: Option<i64>,
    pub started_utc: Option<String>,
    pub updated_utc: Option<String>,
    pub last_seen_ts: Option<String>,
    pub resumed_count: i64,
    pub source_sha256: Option<String>,
    pub seed_path: Option<String>,
    pub seed_sha256: Option<String>,
    pub seed_hull_dim: i64,
    pub meta_json: Option<String>,
    pub spectrum_json: Option<String>,
    pub generation: i64,
    pub data_rev: i64,
}

#[derive(Debug, Clone, FromRow)]
pub struct TsRow {
    pub id: i64,
    pub ts: String,
    pub ts_epoch: i64,
    pub elapsed_sec: f64,
    pub moves_per_sec: Option<f64>,
    pub sweeps_per_min: Option<f64>,
    pub gpu_busy_pct: Option<f64>,
    pub modeb_ms: Option<f64>,
    pub scan_ms: Option<f64>,
    pub host_gap_ms: Option<f64>,
    pub best_m: Option<i64>,
    pub coh_e_p1: Option<i64>,
    pub coh_e_p2: Option<i64>,
    pub coh_cw: Option<i64>,
    pub coh_vc: Option<i64>,
    pub valid_ooh: Option<i64>,
    pub valid_non_mod4: Option<i64>,
    pub core_drift: Option<i64>,
    pub drift: Option<i64>,
    pub unique_states: Option<i64>,
    pub ovf_pct: Option<f64>,
    pub too_large_pct: Option<f64>,
    pub timeout_pct: Option<f64>,
    pub bbmc_p50_ms: Option<f64>,
    pub bbmc_p95_ms: Option<f64>,
    pub cand_p50: Option<i64>,
    pub cand_p95: Option<i64>,
    pub duplicates_seen: Option<i64>,
    pub payload_json: String,
}

impl TsRow {
    pub fn payload(&self) -> Value {
        serde_json::from_str(&self.payload_json).unwrap_or_else(|_| json!({}))
    }
}

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct HostRow {
    pub id: i64,
    pub ts: String,
    pub ts_epoch: i64,
    pub cpu_util_pct: Option<f64>,
    pub ram_used_gb: Option<f64>,
    pub ram_total_gb: Option<f64>,
    pub cwc_pid: Option<i64>,
    pub cwc_rss_mb: Option<f64>,
    pub gpu_util_pct: Option<f64>,
    pub gpu_vram_gb: Option<f64>,
    pub gpu_vram_tot: Option<f64>,
    pub gpu_power_w: Option<f64>,
    pub gpu_temp_c: Option<f64>,
    pub gpu_clock_mhz: Option<f64>,
}

#[derive(Debug, Clone, FromRow)]
pub struct EventRow {
    pub id: i64,
    pub ts: String,
    pub ts_epoch: i64,
    pub event: String,
    pub message: String,
    pub payload_json: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct KpiItem {
    pub key: String,
    pub label: String,
    pub value: String,
    pub sub: String,
    pub tone: String,
}

pub fn window_seconds(window: Option<&str>) -> Option<i64> {
    match window.unwrap_or("15m") {
        "5m" => Some(300),
        "15m" => Some(900),
        "1h" => Some(3600),
        "6h" => Some(21_600),
        "all" => None,
        _ => Some(900),
    }
}

pub fn effective_status(stored: &str, pid: Option<i64>, last_epoch: Option<i64>) -> String {
    if stored == "ACTIVE" {
        if pid_is_alive(pid) {
            return "ACTIVE".to_string();
        }
        let (_, now_epoch) = utc_now_iso_and_epoch();
        if last_epoch.is_some_and(|e| now_epoch.saturating_sub(e) <= 90) {
            return "ACTIVE".to_string();
        }
        return "STALE".to_string();
    }
    stored.to_string()
}

pub async fn get_run(pool: &SqlitePool, run_id: &str) -> Result<Option<RunRow>> {
    let row = sqlx::query_as::<_, RunRow>(
        "SELECT id, label, path, mode, target, n, d, w, base_record_m, target_m,
                islands, budget_sec, status, pid, started_utc, updated_utc, last_seen_ts,
                resumed_count, source_sha256, seed_path, seed_sha256, seed_hull_dim,
                meta_json, spectrum_json, generation, data_rev
         FROM runs WHERE id = ?1",
    )
    .bind(run_id)
    .fetch_optional(pool)
    .await?;
    Ok(row)
}

pub async fn list_runs(pool: &SqlitePool) -> Result<Vec<RunRow>> {
    let rows = sqlx::query_as::<_, RunRow>(
        "SELECT id, label, path, mode, target, n, d, w, base_record_m, target_m,
                islands, budget_sec, status, pid, started_utc, updated_utc, last_seen_ts,
                resumed_count, source_sha256, seed_path, seed_sha256, seed_hull_dim,
                meta_json, spectrum_json, generation, data_rev
         FROM runs ORDER BY COALESCE(updated_utc, last_seen_ts, '') DESC, id DESC",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

pub async fn latest_ts_epoch(pool: &SqlitePool, run_id: &str) -> Result<Option<i64>> {
    let v: Option<i64> =
        sqlx::query_scalar("SELECT MAX(ts_epoch) FROM timeseries WHERE run_id = ?1")
            .bind(run_id)
            .fetch_one(pool)
            .await?;
    Ok(v)
}

pub async fn latest_host_id(pool: &SqlitePool) -> Result<i64> {
    let v: Option<i64> = sqlx::query_scalar("SELECT MAX(id) FROM host_gpu_samples")
        .fetch_one(pool)
        .await?;
    Ok(v.unwrap_or(0))
}

fn downsample<T: Clone>(rows: Vec<T>, max_pts: usize) -> Vec<T> {
    if rows.len() <= max_pts || max_pts < 2 {
        return rows;
    }
    let last_idx = rows.len() - 1;
    let step = (rows.len() as f64) / ((max_pts - 1) as f64);
    let mut out = Vec::with_capacity(max_pts);
    let mut pos = 0.0;
    while (pos as usize) < last_idx {
        out.push(rows[pos as usize].clone());
        pos += step;
    }
    out.push(rows[last_idx].clone());
    out
}

pub async fn fetch_ts(
    pool: &SqlitePool,
    run_id: &str,
    window_sec: Option<i64>,
    max_pts: usize,
) -> Result<Vec<TsRow>> {
    let rows = if let Some(w) = window_sec {
        let Some(max_ep) = latest_ts_epoch(pool, run_id).await? else {
            return Ok(Vec::new());
        };
        let min_ep = max_ep - w;
        sqlx::query_as::<_, TsRow>(
            "SELECT id, ts, ts_epoch, elapsed_sec, moves_per_sec, sweeps_per_min, gpu_busy_pct,
                    modeb_ms, scan_ms, host_gap_ms, best_m, coh_e_p1, coh_e_p2, coh_cw, coh_vc,
                    valid_ooh, valid_non_mod4, core_drift, drift, unique_states,
                    ovf_pct, too_large_pct, timeout_pct, bbmc_p50_ms, bbmc_p95_ms,
                    cand_p50, cand_p95, duplicates_seen, payload_json
             FROM timeseries
             WHERE run_id = ?1 AND ts_epoch >= ?2
             ORDER BY ts_epoch ASC, id ASC",
        )
        .bind(run_id)
        .bind(min_ep)
        .fetch_all(pool)
        .await?
    } else {
        sqlx::query_as::<_, TsRow>(
            "SELECT id, ts, ts_epoch, elapsed_sec, moves_per_sec, sweeps_per_min, gpu_busy_pct,
                    modeb_ms, scan_ms, host_gap_ms, best_m, coh_e_p1, coh_e_p2, coh_cw, coh_vc,
                    valid_ooh, valid_non_mod4, core_drift, drift, unique_states,
                    ovf_pct, too_large_pct, timeout_pct, bbmc_p50_ms, bbmc_p95_ms,
                    cand_p50, cand_p95, duplicates_seen, payload_json
             FROM timeseries
             WHERE run_id = ?1
             ORDER BY ts_epoch ASC, id ASC",
        )
        .bind(run_id)
        .fetch_all(pool)
        .await?
    };
    Ok(downsample(rows, max_pts))
}

pub async fn fetch_host(
    pool: &SqlitePool,
    window_sec: Option<i64>,
    max_pts: usize,
) -> Result<Vec<HostRow>> {
    let rows = if let Some(w) = window_sec {
        let max_ep: Option<i64> = sqlx::query_scalar("SELECT MAX(ts_epoch) FROM host_gpu_samples")
            .fetch_one(pool)
            .await?;
        let Some(max_ep) = max_ep else {
            return Ok(Vec::new());
        };
        let min_ep = max_ep - w;
        sqlx::query_as::<_, HostRow>(
            "SELECT id, ts, ts_epoch, cpu_util_pct, ram_used_gb, ram_total_gb,
                    cwc_pid, cwc_rss_mb, gpu_util_pct, gpu_vram_gb, gpu_vram_tot,
                    gpu_power_w, gpu_temp_c, gpu_clock_mhz
             FROM host_gpu_samples
             WHERE ts_epoch >= ?1
             ORDER BY ts_epoch ASC, id ASC",
        )
        .bind(min_ep)
        .fetch_all(pool)
        .await?
    } else {
        sqlx::query_as::<_, HostRow>(
            "SELECT id, ts, ts_epoch, cpu_util_pct, ram_used_gb, ram_total_gb,
                    cwc_pid, cwc_rss_mb, gpu_util_pct, gpu_vram_gb, gpu_vram_tot,
                    gpu_power_w, gpu_temp_c, gpu_clock_mhz
             FROM host_gpu_samples
             ORDER BY ts_epoch ASC, id ASC",
        )
        .fetch_all(pool)
        .await?
    };
    Ok(downsample(rows, max_pts))
}

pub async fn fetch_events(pool: &SqlitePool, run_id: &str, limit: i64) -> Result<Vec<EventRow>> {
    let rows = sqlx::query_as::<_, EventRow>(
        "SELECT id, ts, ts_epoch, event, message, payload_json
         FROM events
         WHERE run_id = ?1
         ORDER BY ts_epoch DESC, id DESC
         LIMIT ?2",
    )
    .bind(run_id)
    .bind(limit.clamp(1, 500))
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

fn fmt_commas(n: i64) -> String {
    let neg = n < 0;
    let s = n.unsigned_abs().to_string();
    let bytes = s.as_bytes();
    let mut out = String::with_capacity(s.len() + s.len() / 3 + 1);
    if neg {
        out.push('-');
    }
    let rem = bytes.len() % 3;
    for (i, &b) in bytes.iter().enumerate() {
        if i > 0 && i % 3 == rem {
            out.push(',');
        }
        out.push(b as char);
    }
    out
}

fn fmt_rate(v: f64) -> String {
    if v >= 1e9 {
        format!("{:.2}B /s", v / 1e9)
    } else if v >= 1e6 {
        format!("{:.2}M /s", v / 1e6)
    } else if v >= 1e3 {
        format!("{:.1}k /s", v / 1e3)
    } else {
        format!("{v:.1} /s")
    }
}

pub fn build_kpis(run: &RunRow, latest: Option<&TsRow>, host: Option<&HostRow>) -> Vec<KpiItem> {
    let mut out = Vec::with_capacity(8);
    let payload = latest.map(TsRow::payload).unwrap_or_else(|| json!({}));

    // 1. Best Valid M
    let best_m = latest.and_then(|r| r.best_m).unwrap_or(run.base_record_m);
    let delta_m = best_m - run.base_record_m;
    let best_val = if delta_m > 0 {
        format!("{best_m} (+{delta_m})")
    } else {
        format!("{best_m}")
    };
    let best_tone = if delta_m > 0 { "ok" } else { "info" };
    out.push(KpiItem {
        key: "best_m".into(),
        label: "Best Valid M".into(),
        value: best_val,
        sub: format!("{} · base {} · tgt {}", run.target, run.base_record_m, run.target_m),
        tone: best_tone.into(),
    });

    // 2 & 3. Mode-specific progress & structural escape
    if run.mode == "mode-b" {
        let e1 = latest.and_then(|r| r.coh_e_p1);
        let e2 = latest.and_then(|r| r.coh_e_p2);
        let cw = latest.and_then(|r| r.coh_cw).unwrap_or(0);
        let vc = latest.and_then(|r| r.coh_vc).unwrap_or(0);
        let e_val = match (e1, e2) {
            (Some(a), Some(b)) => format!("{a} / {b}"),
            (Some(a), None) => format!("{a} / —"),
            (None, Some(b)) => format!("— / {b}"),
            (None, None) => "—".into(),
        };
        let e_tone = match e1.or(e2) {
            Some(0) => "ok",
            Some(v) if v <= 10 => "info",
            _ => "neutral",
        };
        out.push(KpiItem {
            key: "coh_e".into(),
            label: "Best Coh E (p1/p2)".into(),
            value: e_val,
            sub: format!("cw={cw} · vc={vc} · target M={}", run.target_m),
            tone: e_tone.into(),
        });

        let ooh = latest.and_then(|r| r.valid_ooh).unwrap_or(0);
        let nm4 = latest.and_then(|r| r.valid_non_mod4).unwrap_or(0);
        let cd = latest.and_then(|r| r.core_drift).unwrap_or(0);
        let uniq = latest.and_then(|r| r.unique_states).unwrap_or(0);
        out.push(KpiItem {
            key: "escape".into(),
            label: "Valid Escape (OOH)".into(),
            value: format!("{ooh}"),
            sub: format!("non-mod4={nm4} · core_drift={cd} · uniq={}", fmt_commas(uniq)),
            tone: if ooh > 0 { "ok" } else { "neutral" }.into(),
        });
    } else {
        let ooh = latest.and_then(|r| r.valid_ooh).unwrap_or(0);
        let nm4 = latest.and_then(|r| r.valid_non_mod4).unwrap_or(0);
        let cd = latest.and_then(|r| r.core_drift).unwrap_or(0);
        let dr = latest.and_then(|r| r.drift).unwrap_or(0);
        out.push(KpiItem {
            key: "escape".into(),
            label: "GF(2) Hull Escape".into(),
            value: format!("{ooh}"),
            sub: format!("non-mod4={nm4} · core_drift={cd} · drift={dr}"),
            tone: if ooh > 0 { "ok" } else { "neutral" }.into(),
        });

        let uniq = latest.and_then(|r| r.unique_states).unwrap_or(0);
        let esc_hits = payload.get("funnel_escape_hits").and_then(|v| v.as_i64()).unwrap_or(0);
        let nov_hits = payload.get("funnel_novel_hits").and_then(|v| v.as_i64()).unwrap_or(0);
        out.push(KpiItem {
            key: "unique_states".into(),
            label: "Unique States".into(),
            value: fmt_commas(uniq),
            sub: format!("novel={nov_hits} · escape_hits={esc_hits}"),
            tone: "info".into(),
        });
    }

    // 4. Throughput / Sweep rate
    if run.mode == "mode-b" {
        let mps = latest.and_then(|r| r.moves_per_sec).unwrap_or(0.0);
        let spm = latest.and_then(|r| r.sweeps_per_min).unwrap_or(0.0);
        let tot_moves = payload.get("total_moves").and_then(|v| v.as_f64()).unwrap_or(0.0);
        out.push(KpiItem {
            key: "throughput".into(),
            label: "GPU Moves / sec".into(),
            value: if mps > 0.0 { fmt_rate(mps) } else { "—".into() },
            sub: format!("{spm:.0} sweeps/min · {:.1}M total", tot_moves / 1e6),
            tone: "info".into(),
        });
    } else {
        let spm = latest.and_then(|r| r.sweeps_per_min).unwrap_or(0.0);
        let tot_sw = payload.get("total_sweeps").and_then(|v| v.as_i64()).unwrap_or(0);
        let el = latest.map(|r| r.elapsed_sec).unwrap_or(0.0);
        out.push(KpiItem {
            key: "throughput".into(),
            label: "Sweeps / min".into(),
            value: if spm > 0.0 { fmt_commas(spm.round() as i64) } else { "—".into() },
            sub: format!("{} sweeps · {el:.0}s / {:.0}s", fmt_commas(tot_sw), run.budget_sec),
            tone: "info".into(),
        });
    }

    // 5. GPU Busy & Pipeline Split
    let busy = latest.and_then(|r| r.gpu_busy_pct);
    let mb_ms = latest.and_then(|r| r.modeb_ms).unwrap_or(0.0);
    let sc_ms = latest.and_then(|r| r.scan_ms).unwrap_or(0.0);
    let gap_ms = latest.and_then(|r| r.host_gap_ms).unwrap_or(0.0);
    let busy_tone = match busy {
        Some(b) if b >= 85.0 => "ok",
        Some(b) if b >= 60.0 => "warn",
        Some(_) => "bad",
        None => "neutral",
    };
    out.push(KpiItem {
        key: "gpu_busy".into(),
        label: "GPU Busy".into(),
        value: busy.map(|b| format!("{b:.1}%")).unwrap_or_else(|| "—".into()),
        sub: format!("mb {mb_ms:.0}ms · scan {sc_ms:.0}ms · gap {gap_ms:.0}ms"),
        tone: busy_tone.into(),
    });

    // 6. Pipeline Health (Overflow / Timeout / Duplicates)
    let ovf = latest.and_then(|r| r.ovf_pct).unwrap_or(0.0);
    let tout = latest.and_then(|r| r.timeout_pct).unwrap_or(0.0);
    let dups = latest.and_then(|r| r.duplicates_seen).unwrap_or(0);
    let p50 = latest.and_then(|r| r.bbmc_p50_ms).unwrap_or(0.0);
    let p95 = latest.and_then(|r| r.bbmc_p95_ms).unwrap_or(0.0);
    let c95 = latest.and_then(|r| r.cand_p95).unwrap_or(0);
    let health_tone = if dups > 0 || ovf >= 5.0 || tout >= 20.0 {
        "bad"
    } else if ovf > 0.0 || tout >= 5.0 {
        "warn"
    } else {
        "ok"
    };
    out.push(KpiItem {
        key: "health".into(),
        label: "Ovf / Tout / Dup".into(),
        value: format!("{ovf:.1}% / {tout:.1}% / {dups}"),
        sub: format!("bbmc p50={p50:.3}ms p95={p95:.3}ms · cand p95={c95}"),
        tone: health_tone.into(),
    });

    // 7. RTX 4090 live hardware
    let (gpu_val, gpu_sub, gpu_tone) = if let Some(h) = host {
        let u = h.gpu_util_pct.map(|v| format!("{v:.0}%")).unwrap_or_else(|| "—".into());
        let t = h.gpu_temp_c.map(|v| format!("{v:.0}°C")).unwrap_or_else(|| "—".into());
        let pw = h.gpu_power_w.map(|v| format!("{v:.0}W")).unwrap_or_else(|| "—".into());
        let vu = h.gpu_vram_gb.unwrap_or(0.0);
        let vt = h.gpu_vram_tot.unwrap_or(0.0);
        let ck = h.gpu_clock_mhz.map(|v| format!("{v:.0} MHz")).unwrap_or_else(|| "—".into());
        let tone = match h.gpu_temp_c {
            Some(tc) if tc >= 84.0 => "bad",
            Some(tc) if tc >= 78.0 => "warn",
            Some(_) => "info",
            None => "neutral",
        };
        (
            format!("{u} · {t}"),
            format!("{pw} · {vu:.1}/{vt:.0} GB · {ck}"),
            tone,
        )
    } else {
        ("—".into(), "waiting for nvidia-smi sample".into(), "neutral")
    };
    out.push(KpiItem {
        key: "rtx4090".into(),
        label: "RTX 4090".into(),
        value: gpu_val,
        sub: gpu_sub,
        tone: gpu_tone.into(),
    });

    // 8. Host CPU / RAM / CWC RSS
    let (host_val, host_sub) = if let Some(h) = host {
        let cu = h.cpu_util_pct.map(|v| format!("{v:.0}%")).unwrap_or_else(|| "—".into());
        let ru = h.ram_used_gb.map(|v| format!("{v:.1} GB")).unwrap_or_else(|| "—".into());
        let rt = h.ram_total_gb.map(|v| format!("{v:.0} GB")).unwrap_or_else(|| "—".into());
        let rss = h.cwc_rss_mb.map(|v| format!("{v:.0} MB")).unwrap_or_else(|| "—".into());
        (format!("{cu} · {ru}"), format!("cwc RSS {rss} · total {rt}"))
    } else {
        ("—".into(), "waiting for /proc sample".into())
    };
    out.push(KpiItem {
        key: "host".into(),
        label: "Host CPU / RAM".into(),
        value: host_val,
        sub: host_sub,
        tone: "neutral".into(),
    });

    // 9. Phase-4 ML Meta-Controller status (when run emits `ml` telemetry)
    if let Some(ml) = payload.get("ml").and_then(|v| v.as_object()) {
        let tier = ml.get("tier").and_then(|v| v.as_i64()).unwrap_or(1);
        let refits = ml.get("refits").and_then(|v| v.as_i64()).unwrap_or(0);
        let r2 = ml.get("cost_r2").and_then(|v| v.as_f64()).unwrap_or(0.0);
        let auc = ml.get("hard_auc").and_then(|v| v.as_f64()).unwrap_or(0.5);
        let t_scale = ml.get("pt_t_scale").and_then(|v| v.as_f64()).unwrap_or(1.0);
        let climbs = ml.get("climb_injects").and_then(|v| v.as_i64()).unwrap_or(0);
        let paws = ml.get("paws_active").and_then(|v| v.as_bool()).unwrap_or(false);
        let gate_open = ml.get("gate_open").and_then(|v| v.as_bool()).unwrap_or(false);
        let ml_val = if refits > 0 {
            format!("T{tier} · R² {r2:.2}")
        } else {
            format!("T{tier} · PT×{t_scale:.2}")
        };
        let ml_tone = if gate_open {
            "ok"
        } else if refits > 0 {
            "info"
        } else {
            "neutral"
        };
        out.push(KpiItem {
            key: "ml_ctrl".into(),
            label: "ML Controller".into(),
            value: ml_val,
            sub: format!(
                "AUC {auc:.2} · PT×{t_scale:.2} · refits={refits} · climb={climbs}{}",
                if paws { " · PAWS" } else { "" }
            ),
            tone: ml_tone.into(),
        });
    }

    out
}

pub fn build_diagnostics(run: &RunRow, latest: Option<&TsRow>, events: &[EventRow]) -> Value {
    let p = latest.map(TsRow::payload).unwrap_or_else(|| json!({}));
    let gi = |k: &str| p.get(k).and_then(|v| v.as_i64()).unwrap_or(0);
    let gf = |k: &str| p.get(k).and_then(|v| v.as_f64());

    let mut funnel = vec![
        json!({ "stage": "Submitted", "count": gi("funnel_submitted") }),
        json!({ "stage": "Completed", "count": gi("funnel_completed") }),
        json!({ "stage": "Novel Hits", "count": gi("funnel_novel_hits") }),
        json!({ "stage": "Escape Hits", "count": gi("funnel_escape_hits") }),
    ];
    if run.mode == "mode-b" {
        funnel.push(json!({ "stage": "Injected", "count": gi("funnel_injected") }));
        funnel.push(json!({ "stage": "Surviving", "count": gi("funnel_surviving") }));
        if let Some(climbs) = p.get("ml").and_then(|m| m.get("climb_injects")).and_then(|v| v.as_i64()) {
            funnel.push(json!({ "stage": "Climb Injects", "count": climbs }));
        }
    }
    funnel.push(json!({ "stage": "Records", "count": gi("funnel_records") }));

    let spectrum: Value = run
        .spectrum_json
        .as_deref()
        .and_then(|s| serde_json::from_str(s).ok())
        .unwrap_or_else(|| json!({}));

    let ev_list: Vec<Value> = events
        .iter()
        .map(|e| {
            json!({
                "id": e.id,
                "ts": e.ts,
                "ts_epoch": e.ts_epoch,
                "event": e.event,
                "message": e.message,
                "payload": serde_json::from_str::<Value>(&e.payload_json).unwrap_or_else(|_| json!({})),
            })
        })
        .collect();

    json!({
        "mode": run.mode,
        "funnel": funnel,
        "spectrum": spectrum,
        "events": ev_list,
        "quantiles": {
            "e_min": gf("isl_e_min"),
            "e_p10": gf("isl_e_p10"),
            "e_p50": gf("isl_e_p50"),
            "e_p90": gf("isl_e_p90"),
            "e_max": gf("isl_e_max"),
            "stall_p50": gf("isl_stall_p50"),
            "stall_p90": gf("isl_stall_p90"),
            "reheat_pct": gf("isl_reheat_pct"),
            "injected_alive": gi("isl_injected_alive"),
        }
    })
}
