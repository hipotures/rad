//! Read-only JSON API handlers (1:1 `frontier-dash` Laravel Rust pattern).

use std::collections::BTreeSet;

use axum::extract::Query;
use laravel::prelude::*;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::charts;
use crate::services::AppState;
use crate::services::read_model::{self, RunRow};

/// Query parameters shared by `snapshot` and `diff`.
///
/// Uses plain `serde` + `axum::extract::Query` because `gen` is a reserved keyword in Rust 2024.
#[derive(Debug, Default, Deserialize)]
pub struct ViewParams {
    pub window: Option<String>,
    pub baseline: Option<String>,
    #[serde(rename = "gen")]
    pub generation: Option<i64>,
    pub since_rev: Option<i64>,
    pub since_host_id: Option<i64>,
}

#[derive(Debug, Default, Deserialize)]
pub struct EventsParams {
    pub limit: Option<i64>,
}

#[derive(Debug, Default, Deserialize)]
pub struct HostParams {
    pub window: Option<String>,
}

fn err(status: StatusCode, msg: &str) -> Response {
    Json(json!({ "error": msg })).with_status(status)
}

fn internal(e: anyhow::Error) -> Response {
    tracing::warn!(error = %e, "api error");
    err(StatusCode::INTERNAL_SERVER_ERROR, "internal error")
}

/// GET /api/runs
pub async fn runs(state: Inject<AppState>) -> Response {
    match runs_inner(&state).await {
        Ok(v) => Json(v).into_response(),
        Err(e) => internal(e),
    }
}

async fn runs_inner(state: &AppState) -> anyhow::Result<Value> {
    let watched: Vec<String> = state
        .settings
        .discover_runs()
        .into_iter()
        .map(|r| r.id)
        .collect();
    let all_rows = read_model::list_runs(&state.pool).await?;

    let mut out = Vec::new();
    let mut modes = BTreeSet::new();
    let mut targets = BTreeSet::new();

    for r in all_rows.into_iter().filter(|r| watched.contains(&r.id)) {
        let last_ep = read_model::latest_ts_epoch(&state.pool, &r.id).await?;
        let eff_status = read_model::effective_status(&r.status, r.pid, last_ep);
        if !r.mode.is_empty() && r.mode != "unknown" {
            modes.insert(r.mode.clone());
        }
        if !r.target.is_empty() {
            targets.insert(r.target.clone());
        }
        out.push(json!({
            "id": r.id,
            "label": r.label,
            "mode": r.mode,
            "target": r.target,
            "status": eff_status,
            "pid": r.pid,
            "base_record_m": r.base_record_m,
            "target_m": r.target_m,
            "islands": r.islands,
            "budget_sec": r.budget_sec,
            "started_utc": r.started_utc,
            "updated_utc": r.updated_utc,
            "last_seen_ts": r.last_seen_ts,
            "resumed_count": r.resumed_count,
            "gen": r.generation,
            "data_rev": r.data_rev,
        }));
    }

    let (runs_root, runs_root_exists) = match state.settings.runs_root_status() {
        Some((p, ok)) => (Some(p.display().to_string()), ok),
        None => (None, false),
    };

    Ok(json!({
        "runs": out,
        "modes": modes.into_iter().collect::<Vec<_>>(),
        "targets": targets.into_iter().collect::<Vec<_>>(),
        "watch": {
            "runs_root": runs_root,
            "runs_root_exists": runs_root_exists,
            "explicit_runs": state.settings.runs.len(),
        }
    }))
}

struct CombinedRev {
    run: RunRow,
    baseline: Option<RunRow>,
    generation: i64,
    data_rev: i64,
    host_id: i64,
}

async fn resolve_run(
    state: &AppState,
    run_id: &str,
    baseline_id: Option<&str>,
) -> anyhow::Result<Option<CombinedRev>> {
    let Some(run) = read_model::get_run(&state.pool, run_id).await? else {
        return Ok(None);
    };
    let mut generation = run.generation;
    let mut data_rev = run.data_rev;
    let mut baseline = None;

    if let Some(bid) = baseline_id.filter(|b| !b.is_empty() && *b != run_id)
        && let Some(brun) = read_model::get_run(&state.pool, bid).await?
    {
        generation += brun.generation;
        data_rev += brun.data_rev;
        baseline = Some(brun);
    }

    let host_id = read_model::latest_host_id(&state.pool).await?;
    Ok(Some(CombinedRev {
        run,
        baseline,
        generation,
        data_rev,
        host_id,
    }))
}

async fn build_view_payload(
    state: &AppState,
    resolved: &CombinedRev,
    window: &str,
) -> anyhow::Result<Value> {
    let w_sec = read_model::window_seconds(Some(window));
    let ts = read_model::fetch_ts(&state.pool, &resolved.run.id, w_sec, 360).await?;
    let base_ts = match &resolved.baseline {
        Some(b) => Some(read_model::fetch_ts(&state.pool, &b.id, w_sec, 360).await?),
        None => None,
    };
    let host = read_model::fetch_host(&state.pool, w_sec, 360).await?;
    let events = read_model::fetch_events(&state.pool, &resolved.run.id, 60).await?;

    let latest_ts = ts.last();
    let latest_host = host.last();
    let last_ep = latest_ts.map(|r| r.ts_epoch);
    let eff_status = read_model::effective_status(&resolved.run.status, resolved.run.pid, last_ep);

    let kpis = read_model::build_kpis(&resolved.run, latest_ts, latest_host);
    let chart_list = charts::build_all(
        &resolved.run,
        &ts,
        resolved.baseline.as_ref(),
        base_ts.as_deref(),
        &host,
    );
    let diagnostics = read_model::build_diagnostics(&resolved.run, latest_ts, &events);

    let meta: Value = resolved
        .run
        .meta_json
        .as_deref()
        .and_then(|s| serde_json::from_str(s).ok())
        .unwrap_or_else(|| {
            json!({
                "run_id": resolved.run.id,
                "label": resolved.run.label,
                "mode": resolved.run.mode,
                "target": resolved.run.target,
                "pid": resolved.run.pid,
                "resumed_count": resolved.run.resumed_count,
                "source_tree_sha256": resolved.run.source_sha256,
                "seed_path": resolved.run.seed_path,
            })
        });

    Ok(json!({
        "run_id": resolved.run.id,
        "status": eff_status,
        "window": window,
        "baseline": resolved.baseline.as_ref().map(|b| &b.id),
        "gen": resolved.generation,
        "data_rev": resolved.data_rev,
        "host_id": resolved.host_id,
        "meta": meta,
        "kpis": kpis,
        "charts": chart_list,
        "diagnostics": diagnostics,
    }))
}

/// GET /api/runs/{run_id}/snapshot
pub async fn snapshot(
    state: Inject<AppState>,
    Params(run_id): Params<String>,
    Query(p): Query<ViewParams>,
) -> Response {
    let window = p.window.as_deref().unwrap_or("15m");
    match resolve_run(&state, &run_id, p.baseline.as_deref()).await {
        Ok(Some(resolved)) => match build_view_payload(&state, &resolved, window).await {
            Ok(v) => Json(v).into_response(),
            Err(e) => internal(e),
        },
        Ok(None) => err(StatusCode::NOT_FOUND, "unknown run"),
        Err(e) => internal(e),
    }
}

/// GET /api/runs/{run_id}/diff
pub async fn diff(
    state: Inject<AppState>,
    Params(run_id): Params<String>,
    Query(p): Query<ViewParams>,
) -> Response {
    let window = p.window.as_deref().unwrap_or("15m");
    match resolve_run(&state, &run_id, p.baseline.as_deref()).await {
        Ok(Some(resolved)) => {
            if p.generation != Some(resolved.generation) {
                return Json(json!({
                    "reset": true,
                    "gen": resolved.generation,
                }))
                .into_response();
            }
            if p.since_rev == Some(resolved.data_rev)
                && p.since_host_id == Some(resolved.host_id)
            {
                return Json(json!({
                    "gen": resolved.generation,
                    "data_rev": resolved.data_rev,
                    "host_id": resolved.host_id,
                    "unchanged": true,
                }))
                .into_response();
            }
            match build_view_payload(&state, &resolved, window).await {
                Ok(v) => Json(v).into_response(),
                Err(e) => internal(e),
            }
        }
        Ok(None) => err(StatusCode::NOT_FOUND, "unknown run"),
        Err(e) => internal(e),
    }
}

/// GET /api/runs/{run_id}/spectrum
pub async fn spectrum(state: Inject<AppState>, Params(run_id): Params<String>) -> Response {
    match read_model::get_run(&state.pool, &run_id).await {
        Ok(Some(run)) => {
            let spec: Value = run
                .spectrum_json
                .as_deref()
                .and_then(|s| serde_json::from_str(s).ok())
                .unwrap_or_else(|| json!({}));
            Json(json!({
                "run_id": run.id,
                "spectrum": spec,
            }))
            .into_response()
        }
        Ok(None) => err(StatusCode::NOT_FOUND, "unknown run"),
        Err(e) => internal(e),
    }
}

/// GET /api/runs/{run_id}/events
pub async fn events(
    state: Inject<AppState>,
    Params(run_id): Params<String>,
    Query(p): Query<EventsParams>,
) -> Response {
    match read_model::get_run(&state.pool, &run_id).await {
        Ok(Some(run)) => {
            let limit = p.limit.unwrap_or(100);
            match read_model::fetch_events(&state.pool, &run.id, limit).await {
                Ok(rows) => {
                    let list: Vec<Value> = rows
                        .into_iter()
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
                    Json(json!({
                        "run_id": run.id,
                        "events": list,
                    }))
                    .into_response()
                }
                Err(e) => internal(e),
            }
        }
        Ok(None) => err(StatusCode::NOT_FOUND, "unknown run"),
        Err(e) => internal(e),
    }
}

/// GET /api/host
pub async fn host(state: Inject<AppState>, Query(p): Query<HostParams>) -> Response {
    let window = p.window.as_deref().unwrap_or("15m");
    let w_sec = read_model::window_seconds(Some(window));
    match read_model::fetch_host(&state.pool, w_sec, 360).await {
        Ok(samples) => {
            let latest = samples.last().cloned();
            Json(json!({
                "window": window,
                "latest": latest,
                "samples": samples,
            }))
            .into_response()
        }
        Err(e) => internal(e),
    }
}
