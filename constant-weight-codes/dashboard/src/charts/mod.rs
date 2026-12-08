//! Canonical `frontier-dash` `ChartDelta` builder for all 8 CWC panels across 4 groups.
//!
//! Every chart is rendered generically by `assets/js/app.js` using this schema:
//!   - `search`: `progress_energy`, `structural_escape`
//!   - `pipeline`: `pipeline_gpu`, `pipeline_bbmc`
//!   - `policy_population`: `policy_yield`, `island_quantiles`
//!   - `host_gpu`: `rtx4090_telemetry`, `host_memory`

use serde::Serialize;
use serde_json::{Value, json};

use crate::services::read_model::{HostRow, RunRow, TsRow};

#[derive(Debug, Clone, Serialize)]
pub struct XAxisSpec {
    #[serde(rename = "type")]
    pub kind: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct YAxisSpec {
    pub name: String,
    pub position: String,
    #[serde(skip_serializing_if = "is_zero")]
    pub offset: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
}

fn is_zero(v: &i32) -> bool {
    *v == 0
}

#[derive(Debug, Clone, Serialize)]
pub struct SeriesSpec {
    pub name: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub y_axis: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub style: Option<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub area: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stack: Option<String>,
    pub data: Vec<[Value; 2]>,
}

#[derive(Debug, Clone, Serialize)]
pub struct MarkLine {
    pub axis: String,
    pub y_axis: usize,
    pub value: f64,
    pub label: String,
    pub tone: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ChartDelta {
    pub id: String,
    pub group: String,
    pub title: String,
    pub notes: Vec<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub horizontal: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub percent: bool,
    pub x_axis: XAxisSpec,
    pub y_axes: Vec<YAxisSpec>,
    pub series: Vec<SeriesSpec>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub mark_lines: Vec<MarkLine>,
}

fn time_series<F>(rows: &[TsRow], name: &str, y_axis: usize, style: Option<&str>, area: bool, f: F) -> SeriesSpec
where
    F: Fn(&TsRow) -> Option<f64>,
{
    let data = rows
        .iter()
        .filter_map(|r| f(r).map(|val| [json!(r.ts_epoch * 1000), json!(val)]))
        .collect();
    SeriesSpec {
        name: name.into(),
        kind: "line".into(),
        y_axis,
        style: style.map(str::to_string),
        area,
        stack: None,
        data,
    }
}

/// Align a baseline run's series by `elapsed_sec` onto the primary run's start timestamp.
fn aligned_baseline_series<F>(
    primary_start_ms: i64,
    base_rows: &[TsRow],
    name: &str,
    y_axis: usize,
    f: F,
) -> SeriesSpec
where
    F: Fn(&TsRow) -> Option<f64>,
{
    let data = base_rows
        .iter()
        .filter_map(|r| {
            let val = f(r)?;
            let ts_ms = primary_start_ms + (r.elapsed_sec * 1000.0).round() as i64;
            Some([json!(ts_ms), json!(val)])
        })
        .collect();
    SeriesSpec {
        name: name.into(),
        kind: "line".into(),
        y_axis,
        style: Some("dashed".into()),
        area: false,
        stack: None,
        data,
    }
}

fn host_series<F>(rows: &[HostRow], name: &str, y_axis: usize, style: Option<&str>, area: bool, f: F) -> SeriesSpec
where
    F: Fn(&HostRow) -> Option<f64>,
{
    let data = rows
        .iter()
        .filter_map(|r| f(r).map(|val| [json!(r.ts_epoch * 1000), json!(val)]))
        .collect();
    SeriesSpec {
        name: name.into(),
        kind: "line".into(),
        y_axis,
        style: style.map(str::to_string),
        area,
        stack: None,
        data,
    }
}

fn y_axis(name: &str, position: &str, min: Option<f64>, max: Option<f64>) -> YAxisSpec {
    YAxisSpec {
        name: name.into(),
        position: position.into(),
        offset: 0,
        min,
        max,
    }
}

pub fn build_all(
    run: &RunRow,
    ts: &[TsRow],
    base_run: Option<&RunRow>,
    base_ts: Option<&[TsRow]>,
    host: &[HostRow],
) -> Vec<ChartDelta> {
    let mut charts = Vec::with_capacity(8);
    let primary_t0_ms = ts
        .first()
        .map(|r| (r.ts_epoch * 1000) - (r.elapsed_sec * 1000.0).round() as i64)
        .unwrap_or(0);
    let base_lbl = base_run.map(|b| b.label.as_str()).unwrap_or("baseline");

    // ---------------------------------------------------------------------
    // Group 1: Search Progress & Structural Escape
    // ---------------------------------------------------------------------
    {
        let mut series = vec![
            time_series(ts, "Best Valid M", 0, None, false, |r| r.best_m.map(|v| v as f64)),
        ];
        if run.mode == "mode-b" {
            series.push(time_series(ts, "Coh E (p=1)", 1, None, false, |r| {
                r.coh_e_p1.map(|v| v as f64)
            }));
            series.push(time_series(ts, "Coh E (p=2)", 1, Some("dotted"), false, |r| {
                r.coh_e_p2.map(|v| v as f64)
            }));
        } else {
            series.push(time_series(ts, "Unique States", 1, None, false, |r| {
                r.unique_states.map(|v| v as f64)
            }));
        }
        if let Some(bts) = base_ts {
            series.push(aligned_baseline_series(
                primary_t0_ms,
                bts,
                &format!("Best M ({base_lbl})"),
                0,
                |r| r.best_m.map(|v| v as f64),
            ));
            if run.mode == "mode-b" {
                series.push(aligned_baseline_series(
                    primary_t0_ms,
                    bts,
                    &format!("Coh E p1 ({base_lbl})"),
                    1,
                    |r| r.coh_e_p1.map(|v| v as f64),
                ));
            }
        }
        let mut mark_lines = Vec::new();
        if run.base_record_m > 0 {
            mark_lines.push(MarkLine {
                axis: "y".into(),
                y_axis: 0,
                value: run.base_record_m as f64,
                label: format!("base M={}", run.base_record_m),
                tone: "info".into(),
            });
        }
        let mut notes = vec![format!("{} · {} pts", run.target, ts.len())];
        if let Some(b) = base_run {
            notes.push(format!("baseline: {} (aligned by elapsed_sec)", b.label));
        }
        charts.push(ChartDelta {
            id: "progress_energy".into(),
            group: "search".into(),
            title: if run.mode == "mode-b" {
                "Best Valid M & Coherent Energy".into()
            } else {
                "Best Valid M & Unique States".into()
            },
            notes,
            horizontal: false,
            percent: false,
            x_axis: XAxisSpec { kind: "time".into(), name: "Time".into() },
            y_axes: vec![
                y_axis("Valid M", "left", None, None),
                y_axis(
                    if run.mode == "mode-b" { "Coh E" } else { "Unique" },
                    "right",
                    Some(0.0),
                    None,
                ),
            ],
            series,
            mark_lines,
        });
    }

    {
        let mut series = vec![
            time_series(ts, "Valid OOH", 0, None, true, |r| r.valid_ooh.map(|v| v as f64)),
            time_series(ts, "Core Drift", 0, None, false, |r| r.core_drift.map(|v| v as f64)),
            time_series(ts, "Total Drift", 0, Some("dotted"), false, |r| r.drift.map(|v| v as f64)),
            time_series(ts, "Non-mod-4 Pairs", 1, None, false, |r| r.valid_non_mod4.map(|v| v as f64)),
        ];
        if let Some(bts) = base_ts {
            series.push(aligned_baseline_series(
                primary_t0_ms,
                bts,
                &format!("OOH ({base_lbl})"),
                0,
                |r| r.valid_ooh.map(|v| v as f64),
            ));
            series.push(aligned_baseline_series(
                primary_t0_ms,
                bts,
                &format!("Non-mod-4 ({base_lbl})"),
                1,
                |r| r.valid_non_mod4.map(|v| v as f64),
            ));
        }
        charts.push(ChartDelta {
            id: "structural_escape".into(),
            group: "search".into(),
            title: "GF(2) Hull Escape & Drift".into(),
            notes: vec![format!("seed hull_dim={}", run.seed_hull_dim)],
            horizontal: false,
            percent: false,
            x_axis: XAxisSpec { kind: "time".into(), name: "Time".into() },
            y_axes: vec![
                y_axis("Words", "left", Some(0.0), None),
                y_axis("Pairs", "right", Some(0.0), None),
            ],
            series,
            mark_lines: Vec::new(),
        });
    }

    // ---------------------------------------------------------------------
    // Group 2: GPU<->CPU Pipeline Health
    // ---------------------------------------------------------------------
    {
        let mut series = vec![
            time_series(ts, "GPU Busy %", 0, None, true, |r| r.gpu_busy_pct),
            time_series(ts, "Mode-B ms", 1, None, false, |r| r.modeb_ms),
            time_series(ts, "Scan ms", 1, None, false, |r| r.scan_ms),
            time_series(ts, "Host Gap ms", 1, Some("dotted"), false, |r| r.host_gap_ms),
        ];
        if let Some(bts) = base_ts {
            series.push(aligned_baseline_series(
                primary_t0_ms,
                bts,
                &format!("GPU Busy ({base_lbl})"),
                0,
                |r| r.gpu_busy_pct,
            ));
        }
        charts.push(ChartDelta {
            id: "pipeline_gpu".into(),
            group: "pipeline".into(),
            title: "GPU Busy & Kernel Timing Split".into(),
            notes: vec!["target >= 90% GPU busy".into()],
            horizontal: false,
            percent: true,
            x_axis: XAxisSpec { kind: "time".into(), name: "Time".into() },
            y_axes: vec![
                y_axis("Busy %", "left", Some(0.0), Some(100.0)),
                y_axis("ms / interval", "right", Some(0.0), None),
            ],
            series,
            mark_lines: vec![MarkLine {
                axis: "y".into(),
                y_axis: 0,
                value: 90.0,
                label: "90% target".into(),
                tone: "ok".into(),
            }],
        });
    }

    {
        let series = vec![
            time_series(ts, "Overflow %", 0, None, false, |r| r.ovf_pct),
            time_series(ts, "Timeout %", 0, None, false, |r| r.timeout_pct),
            time_series(ts, "Too-Large %", 0, Some("dotted"), false, |r| r.too_large_pct),
            time_series(ts, "BBMC p50 ms", 1, None, false, |r| r.bbmc_p50_ms),
            time_series(ts, "BBMC p95 ms", 1, None, false, |r| r.bbmc_p95_ms),
        ];
        charts.push(ChartDelta {
            id: "pipeline_bbmc".into(),
            group: "pipeline".into(),
            title: "BBMC Latency & Safety Thresholds".into(),
            notes: vec!["ovf < 5% · timeout < 20% · dup == 0".into()],
            horizontal: false,
            percent: false,
            x_axis: XAxisSpec { kind: "time".into(), name: "Time".into() },
            y_axes: vec![
                y_axis("Rate %", "left", Some(0.0), None),
                y_axis("BBMC ms", "right", Some(0.0), None),
            ],
            series,
            mark_lines: vec![
                MarkLine {
                    axis: "y".into(),
                    y_axis: 0,
                    value: 5.0,
                    label: "5% ovf".into(),
                    tone: "warn".into(),
                },
                MarkLine {
                    axis: "y".into(),
                    y_axis: 0,
                    value: 20.0,
                    label: "20% timeout".into(),
                    tone: "bad".into(),
                },
            ],
        });
    }

    // ---------------------------------------------------------------------
    // Group 3: Regime / Hole-Policy Yield & Island Population Quantiles
    // ---------------------------------------------------------------------
    {
        let mut yield_data = Vec::new();
        let mut share_data = Vec::new();
        let mut policy_notes = Vec::new();
        if let Some(last) = ts.last() {
            let p = last.payload();
            if let Some(pt_acc) = p.get("pt_accept_pct").and_then(|v| v.as_f64()) {
                yield_data.push([json!("PT Exchange"), json!(pt_acc)]);
                share_data.push([json!("PT Exchange"), json!(0.0)]);
                let mut rung_s = String::new();
                if let Some(arr) = p.get("pt_rung_acc").and_then(|v| v.as_array()) {
                    let vals: Vec<String> = arr
                        .iter()
                        .filter_map(|v| v.as_f64().map(|x| format!("{x:.0}%")))
                        .collect();
                    if !vals.is_empty() {
                        rung_s = format!(" [{}]", vals.join("/"));
                    }
                }
                let bar = p.get("barrier_sweeps").and_then(|v| v.as_i64()).unwrap_or(0);
                policy_notes.push(format!("PT acc={pt_acc:.1}%{rung_s} · barrier={bar}"));
            }
            if let Some(obj) = p.get("policies").and_then(|v| v.as_object()) {
                let mut keys: Vec<&String> = obj.keys().collect();
                keys.sort();
                for k in keys {
                    if let Some(entry) = obj.get(k) {
                        let yld = entry.get("yield_pct").and_then(|v| v.as_f64()).unwrap_or(0.0);
                        let sh = entry.get("share_pct").and_then(|v| v.as_f64()).unwrap_or(0.0);
                        let tries = entry.get("tries").and_then(|v| v.as_i64()).unwrap_or(0);
                        let hits = entry.get("hits").and_then(|v| v.as_i64()).unwrap_or(0);
                        yield_data.push([json!(k), json!(yld)]);
                        share_data.push([json!(k), json!(sh)]);
                        policy_notes.push(format!("{k}:{hits}/{tries}"));
                    }
                }
            }
        }
        charts.push(ChartDelta {
            id: "policy_yield".into(),
            group: "policy_population".into(),
            title: if run.mode == "mode-b" {
                "Regime / Cohort Yield & PT Acceptance".into()
            } else {
                "Adaptive Hole-Policy Yield & Share".into()
            },
            notes: policy_notes,
            horizontal: true,
            percent: false,
            x_axis: XAxisSpec { kind: "category".into(), name: "Policy".into() },
            y_axes: vec![y_axis("Percent %", "left", Some(0.0), None)],
            series: vec![
                SeriesSpec {
                    name: "Yield %".into(),
                    kind: "bar".into(),
                    y_axis: 0,
                    style: None,
                    area: false,
                    stack: None,
                    data: yield_data,
                },
                SeriesSpec {
                    name: "Share %".into(),
                    kind: "bar".into(),
                    y_axis: 0,
                    style: None,
                    area: false,
                    stack: None,
                    data: share_data,
                },
            ],
            mark_lines: Vec::new(),
        });
    }

    {
        let extract = |r: &TsRow, key: &str| -> Option<f64> {
            let p = r.payload();
            p.get(key).and_then(|v| v.as_f64())
        };
        let series = vec![
            time_series(ts, "E/Drift min", 0, None, false, |r| extract(r, "isl_e_min")),
            time_series(ts, "E/Drift p10", 0, None, false, |r| extract(r, "isl_e_p10")),
            time_series(ts, "E/Drift p50", 0, None, true, |r| extract(r, "isl_e_p50")),
            time_series(ts, "E/Drift p90", 0, Some("dotted"), false, |r| extract(r, "isl_e_p90")),
            time_series(ts, "Stall p50", 1, None, false, |r| extract(r, "isl_stall_p50")),
        ];
        charts.push(ChartDelta {
            id: "island_quantiles".into(),
            group: "policy_population".into(),
            title: "Island Population Quantiles".into(),
            notes: vec![format!("{} islands", run.islands)],
            horizontal: false,
            percent: false,
            x_axis: XAxisSpec { kind: "time".into(), name: "Time".into() },
            y_axes: vec![
                y_axis(
                    if run.mode == "mode-b" { "Energy" } else { "Drift" },
                    "left",
                    Some(0.0),
                    None,
                ),
                y_axis("Stall", "right", Some(0.0), None),
            ],
            series,
            mark_lines: Vec::new(),
        });
    }

    // ---------------------------------------------------------------------
    // Group 4 & 5: Phase-4 ML Meta-Controller Calibration, Features, Routing & Shadow Audit
    // ---------------------------------------------------------------------
    let has_ml = ts.iter().any(|r| r.payload().get("ml").is_some());
    if has_ml {
        let ml_f = |r: &TsRow, k: &str| -> Option<f64> {
            r.payload().get("ml").and_then(|m| m.get(k)).and_then(|v| v.as_f64())
        };
        let ml_i = |r: &TsRow, k: &str| -> Option<f64> {
            r.payload()
                .get("ml")
                .and_then(|m| m.get(k))
                .and_then(|v| v.as_i64())
                .map(|x| x as f64)
        };

        // Chart ML-1: Tier-2 ML Calibration [REFIT] (R2, Hard AUC, Shadow Prec/AUC, MAE)
        {
            let latest_ml = ts.last().and_then(|r| r.payload().get("ml").cloned());
            let mut notes = Vec::new();
            if let Some(m) = latest_ml {
                let tier = m.get("tier").and_then(|v| v.as_i64()).unwrap_or(1);
                let refits = m.get("refits").and_then(|v| v.as_i64()).unwrap_or(0);
                let samples = m.get("samples").and_then(|v| v.as_i64()).unwrap_or(0);
                let gate = m.get("gate_open").and_then(|v| v.as_bool()).unwrap_or(false);
                notes.push(format!("Tier-{tier} · gate={} · refits={refits} · samples={samples}", if gate { "OPEN" } else { "CLOSED" }));
            }
            let series = vec![
                time_series(ts, "Cost R²", 0, None, true, |r| ml_f(r, "cost_r2")),
                time_series(ts, "Hard/TO AUC", 0, None, false, |r| ml_f(r, "hard_auc")),
                time_series(ts, "Shadow Prec", 0, Some("dashed"), false, |r| ml_f(r, "shadow_prec")),
                time_series(ts, "Shadow AUC", 0, Some("dotted"), false, |r| ml_f(r, "shadow_auc")),
                time_series(ts, "Cost MAE", 1, Some("dotted"), false, |r| ml_f(r, "cost_mae")),
            ];
            charts.push(ChartDelta {
                id: "ml_calibration".into(),
                group: "ml_cal".into(),
                title: "Tier-2 ML Calibration [REFIT]".into(),
                notes,
                horizontal: false,
                percent: false,
                x_axis: XAxisSpec { kind: "time".into(), name: "Time".into() },
                y_axes: vec![
                    y_axis("Score (R² / AUC)", "left", Some(-0.2), Some(1.05)),
                    y_axis("Cost MAE", "right", Some(0.0), None),
                ],
                series,
                mark_lines: vec![
                    MarkLine {
                        axis: "y".into(),
                        y_axis: 0,
                        value: 0.05,
                        label: "R² gate (0.05)".into(),
                        tone: "info".into(),
                    },
                    MarkLine {
                        axis: "y".into(),
                        y_axis: 0,
                        value: 0.65,
                        label: "AUC gate (0.65)".into(),
                        tone: "warn".into(),
                    },
                    MarkLine {
                        axis: "y".into(),
                        y_axis: 0,
                        value: 0.85,
                        label: "Shadow go-live (0.85)".into(),
                        tone: "ok".into(),
                    },
                ],
            });
        }

        // Chart ML-2: Latest GBDT Top Features (horizontal bar chart of split-gain importances)
        {
            let mut feat_data: Vec<[Value; 2]> = Vec::new();
            let mut feat_notes = Vec::new();
            if let Some(last_row) = ts.last() {
                let p = last_row.payload();
                if let Some(ml) = p.get("ml") {
                    let refits = ml.get("refits").and_then(|v| v.as_i64()).unwrap_or(0);
                    feat_notes.push(format!("normalized split-gain % · refit #{refits}"));
                    if let Some(arr) = ml.get("top_features").and_then(|v| v.as_array()) {
                        for item in arr {
                            if let Some(pair) = item.as_array()
                                && pair.len() >= 2
                                && let (Some(nm), Some(imp)) = (pair[0].as_str(), pair[1].as_f64())
                            {
                                feat_data.push([json!(nm), json!((imp * 10000.0).round() / 100.0)]);
                            }
                        }
                    }
                }
            }
            if feat_data.is_empty() {
                feat_data.push([json!("waiting for refit #1 (48 holes)"), json!(0.0)]);
            }
            charts.push(ChartDelta {
                id: "ml_features".into(),
                group: "ml_cal".into(),
                title: "Latest GBDT Top Features".into(),
                notes: feat_notes,
                horizontal: true,
                percent: false,
                x_axis: XAxisSpec { kind: "category".into(), name: "Feature".into() },
                y_axes: vec![y_axis("Split Gain %", "left", Some(0.0), None)],
                series: vec![SeriesSpec {
                    name: "Importance %".into(),
                    kind: "bar".into(),
                    y_axis: 0,
                    style: None,
                    area: false,
                    stack: None,
                    data: feat_data,
                }],
                mark_lines: Vec::new(),
            });
        }

        // Chart ML-3: ML Cohort Routing & Adaptive PT Temperature Control
        {
            let mut arm_keys: Vec<String> = Vec::new();
            if let Some(last_row) = ts.last()
                && let Some(obj) = last_row
                    .payload()
                    .get("ml")
                    .and_then(|m| m.get("arm_shares"))
                    .and_then(|v| v.as_object())
            {
                let mut pairs: Vec<(String, f64)> = obj
                    .iter()
                    .map(|(k, v)| (k.clone(), v.as_f64().unwrap_or(0.0)))
                    .collect();
                pairs.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
                arm_keys = pairs.into_iter().take(5).map(|(k, _)| k).collect();
            }
            let mut series = Vec::new();
            for ak in &arm_keys {
                let key_c = ak.clone();
                let short_lbl = if ak.len() > 20 {
                    format!("{}…", &ak[..19])
                } else {
                    ak.clone()
                };
                series.push(time_series(ts, &short_lbl, 0, None, false, move |r| {
                    r.payload()
                        .get("ml")
                        .and_then(|m| m.get("arm_shares"))
                        .and_then(|v| v.get(&key_c))
                        .and_then(|x| x.as_f64())
                }));
            }
            series.push(time_series(ts, "PT Acc %", 0, Some("dashed"), true, |r| {
                r.payload().get("pt_accept_pct").and_then(|v| v.as_f64())
            }));
            series.push(time_series(ts, "PT T-Scale", 1, None, false, |r| ml_f(r, "pt_t_scale")));

            let t_scale = ts.last().and_then(|r| ml_f(r, "pt_t_scale")).unwrap_or(1.0);
            let pt_upd = ts.last().and_then(|r| ml_i(r, "pt_updates")).unwrap_or(0.0) as i64;
            charts.push(ChartDelta {
                id: "ml_routing".into(),
                group: "ml_routing".into(),
                title: "ML Cohort Routing & PT Temperature Auto-Tuner".into(),
                notes: vec![format!("PT T-scale={t_scale:.3} ({pt_upd} adjustments) · target PT acc 22–32%")],
                horizontal: false,
                percent: false,
                x_axis: XAxisSpec { kind: "time".into(), name: "Time".into() },
                y_axes: vec![
                    y_axis("Share % / PT Acc %", "left", Some(0.0), None),
                    y_axis("PT T-Scale", "right", Some(0.3), Some(2.6)),
                ],
                series,
                mark_lines: vec![
                    MarkLine {
                        axis: "y".into(),
                        y_axis: 0,
                        value: 27.0,
                        label: "PT target 27%".into(),
                        tone: "ok".into(),
                    },
                    MarkLine {
                        axis: "y".into(),
                        y_axis: 1,
                        value: 1.0,
                        label: "T-scale 1.0".into(),
                        tone: "info".into(),
                    },
                ],
            });
        }

        // Chart ML-4: Shadow Gate, 10% Audit Bucket & Cohort Climbing
        {
            let latest_ready = ts
                .last()
                .and_then(|r| r.payload().get("ml").and_then(|m| m.get("shadow_ready")).and_then(|v| v.as_bool()))
                .unwrap_or(false);
            let series = vec![
                time_series(ts, "Shadow Flagged", 0, None, true, |r| ml_i(r, "shadow_flagged")),
                time_series(ts, "Shadow TP", 0, None, false, |r| ml_i(r, "shadow_tp")),
                time_series(ts, "Audit Bucket (10%)", 0, Some("dashed"), false, |r| ml_i(r, "audit_n")),
                time_series(ts, "Climb Injects", 0, None, false, |r| ml_i(r, "climb_injects")),
                time_series(ts, "ML Refits", 1, Some("dotted"), false, |r| ml_i(r, "refits")),
            ];
            charts.push(ChartDelta {
                id: "ml_shadow".into(),
                group: "ml_routing".into(),
                title: "Shadow Gate, Audit Bucket & Cohort Climbing".into(),
                notes: vec![format!("shadow go-live ready={} · deterministic 10% audit bucket", if latest_ready { "YES" } else { "no" })],
                horizontal: false,
                percent: false,
                x_axis: XAxisSpec { kind: "time".into(), name: "Time".into() },
                y_axes: vec![
                    y_axis("Count", "left", Some(0.0), None),
                    y_axis("Refits", "right", Some(0.0), None),
                ],
                series,
                mark_lines: Vec::new(),
            });
        }
    }

    // ---------------------------------------------------------------------
    // Group 6: Host & RTX 4090 Resources
    // ---------------------------------------------------------------------
    {
        let series = vec![
            host_series(host, "GPU Util %", 0, None, true, |h| h.gpu_util_pct),
            host_series(host, "Temp °C", 0, None, false, |h| h.gpu_temp_c),
            host_series(host, "Power W", 1, None, false, |h| h.gpu_power_w),
            host_series(host, "VRAM GB", 0, Some("dotted"), false, |h| h.gpu_vram_gb),
        ];
        charts.push(ChartDelta {
            id: "rtx4090_telemetry".into(),
            group: "host_gpu".into(),
            title: "RTX 4090 Util, VRAM, Temp & Power".into(),
            notes: vec![format!("{} host samples · 84°C thermal limit", host.len())],
            horizontal: false,
            percent: false,
            x_axis: XAxisSpec { kind: "time".into(), name: "Time".into() },
            y_axes: vec![
                y_axis("Util % / °C / GB", "left", Some(0.0), Some(105.0)),
                y_axis("Power W", "right", Some(0.0), None),
            ],
            series,
            mark_lines: vec![MarkLine {
                axis: "y".into(),
                y_axis: 0,
                value: 84.0,
                label: "84°C thermal".into(),
                tone: "bad".into(),
            }],
        });
    }

    {
        let series = vec![
            host_series(host, "Host CPU %", 0, None, true, |h| h.cpu_util_pct),
            host_series(host, "RAM Used GB", 0, None, false, |h| h.ram_used_gb),
            host_series(host, "CWC RSS MB", 1, None, false, |h| h.cwc_rss_mb),
        ];
        charts.push(ChartDelta {
            id: "host_memory".into(),
            group: "host_gpu".into(),
            title: "Host CPU, RAM & CWC RSS (MB)".into(),
            notes: vec!["sampled independently of cwc hot loop".into()],
            horizontal: false,
            percent: false,
            x_axis: XAxisSpec { kind: "time".into(), name: "Time".into() },
            y_axes: vec![
                y_axis("CPU % / RAM GB", "left", Some(0.0), None),
                y_axis("CWC RSS MB", "right", Some(0.0), None),
            ],
            series,
            mark_lines: Vec::new(),
        });
    }

    charts
}
