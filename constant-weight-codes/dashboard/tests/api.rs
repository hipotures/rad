//! End-to-end HTTP integration tests through the real Laravel Rust router
//! (`app::server::router`) covering UI, embedded vendor assets, all `/api/*` endpoints,
//! baseline overlay, diff `unchanged` / `reset` semantics, and optional Bearer token auth.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use app::server;
use app::services::{AppState, db, ingest};
use app::settings::{RunSource, Settings};
use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use serde_json::Value;
use tower::ServiceExt;

static SEQ: AtomicU64 = AtomicU64::new(1);

fn temp_dir(tag: &str) -> PathBuf {
    let n = SEQ.fetch_add(1, Ordering::Relaxed);
    let p = std::env::temp_dir().join(format!("cwcdash-api-{tag}-{}-{n}", std::process::id()));
    let _ = fs::remove_dir_all(&p);
    fs::create_dir_all(&p).unwrap();
    p
}

async fn body_bytes(resp: axum::response::Response) -> Vec<u8> {
    resp.into_body().collect().await.unwrap().to_bytes().to_vec()
}

fn seed_run(dir: &PathBuf, id: &str, mode: &str, best_m: i64) {
    fs::create_dir_all(dir).unwrap();
    fs::write(
        dir.join("meta.json"),
        format!(
            r#"{{"run_id":"{id}","label":"{id}","mode":"{mode}","target":"A(32,12,13)","n":32,"d":12,"w":13,"base_record_m":441,"target_m":442,"islands":64,"budget_sec":60.0,"status":"COMPLETED","pid":1,"started_utc":"2026-12-08T00:00:00Z","updated_utc":"2026-12-08T00:00:20Z","resumed_count":0,"source_tree_sha256":"deadbeef"}}"#
        ),
    )
    .unwrap();
    fs::write(
        dir.join("timeseries.jsonl"),
        format!(
            concat!(
                r#"{{"ts":"2026-12-08T00:00:05Z","ts_epoch":1796688005,"elapsed_sec":5.0,"mode":"{mode}","target":"A(32,12,13)","moves_per_sec":22000000.0,"sweeps_per_min":1200.0,"gpu_busy_pct":99.0,"modeb_ms":4900.0,"scan_ms":500.0,"host_gap_ms":10.0,"best_m":{best_m},"coh_e_p1":10,"coh_e_p2":5,"coh_cw":6,"coh_vc":1,"valid_ooh":2,"valid_non_mod4":510,"core_drift":8,"drift":12,"unique_states":55,"ovf_pct":0.0,"too_large_pct":0.0,"timeout_pct":0.0,"bbmc_p50_ms":0.002,"bbmc_p95_ms":0.006,"cand_p50":4,"cand_p95":8,"duplicates_seen":0,"funnel_submitted":100,"funnel_completed":100,"funnel_novel_hits":15,"funnel_escape_hits":2,"funnel_injected":10,"funnel_surviving":9,"funnel_records":0,"isl_e_min":10,"isl_e_p10":50,"isl_e_p50":400,"isl_e_p90":1800,"isl_stall_p50":4000,"policies":{{"r0_p1_cool":{{"share_pct":50.0,"tries":50,"hits":10,"yield_pct":20.0}}}}}}"#,
                "\n",
            ),
            mode = mode,
            best_m = best_m,
        ),
    )
    .unwrap();
    fs::write(
        dir.join("events.jsonl"),
        format!(
            concat!(
                r#"{{"ts":"2026-12-08T00:00:00Z","ts_epoch":1796688000,"event":"STARTED","mode":"{mode}","target":"A(32,12,13)","message":"Started {id}"}}"#,
                "\n",
            ),
            mode = mode,
            id = id,
        ),
    )
    .unwrap();
    fs::write(
        dir.join("spectrum.json"),
        r#"{"n":32,"d":12,"w":13,"seed_non_mod4_pairs":702,"best_non_mod4_pairs":510,"seed_dist_hist":{"12":31422,"14":386},"best_dist_hist":{"12":31500,"14":290},"islands":[{"id":0,"regime":"r0","pow":1,"cur_e":10,"best_e":8,"cw":6,"stall":4000,"reheat":false,"injected":false}]}"#,
    )
    .unwrap();
}

#[tokio::test]
async fn routes_snapshot_diff_assets_and_auth() {
    let root = temp_dir("api");
    let runs_root = root.join("runs");
    seed_run(&runs_root.join("run_a"), "run_a", "mode-b", 441);
    seed_run(&runs_root.join("run_b"), "run_b", "dr", 441);

    let db_path = root.join("dash.db");
    let pool = db::open(&db_path).await.unwrap();
    let settings = Settings {
        bind: "127.0.0.1:0".parse().unwrap(),
        runs: vec![
            RunSource { id: "run_a".into(), path: runs_root.join("run_a") },
            RunSource { id: "run_b".into(), path: runs_root.join("run_b") },
        ],
        runs_root: Some(runs_root.clone()),
        db: db_path,
        poll_ms: 1000,
        host_poll_sec: 5.0,
        auth_token: None,
    };
    ingest::poll_once(&pool, &settings).await;
    let mut hstate = ingest::HostSamplerState::new();
    ingest::sample_host_once(&pool, &mut hstate).await;

    let router = server::router(AppState {
        pool: pool.clone(),
        settings: settings.clone(),
    })
    .await
    .unwrap();

    // 1. UI root + embedded static assets
    let res = router
        .clone()
        .oneshot(Request::builder().uri("/").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let html = String::from_utf8(body_bytes(res).await).unwrap();
    assert!(html.contains("./vendor/cwc-dash/css/mechanics.css"));

    let res = router
        .clone()
        .oneshot(
            Request::builder()
                .uri("/vendor/cwc-dash/css/mechanics.css")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    // 2. GET /api/runs
    let res = router
        .clone()
        .oneshot(Request::builder().uri("/api/runs").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let runs_json: Value = serde_json::from_slice(&body_bytes(res).await).unwrap();
    assert_eq!(runs_json["runs"].as_array().unwrap().len(), 2);

    // 3. GET /api/runs/run_a/snapshot?window=15m&baseline=run_b
    let res = router
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/runs/run_a/snapshot?window=15m&baseline=run_b")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let snap: Value = serde_json::from_slice(&body_bytes(res).await).unwrap();
    assert_eq!(snap["kpis"].as_array().unwrap().len(), 8);
    assert_eq!(snap["charts"].as_array().unwrap().len(), 8);
    assert_eq!(snap["baseline"].as_str(), Some("run_b"));
    let gen_val = snap["gen"].as_i64().unwrap();
    let rev_val = snap["data_rev"].as_i64().unwrap();
    let host_id = snap["host_id"].as_i64().unwrap();

    // 4. GET /api/runs/run_a/diff (unchanged idle ping)
    let res = router
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!(
                    "/api/runs/run_a/diff?window=15m&baseline=run_b&gen={gen_val}&since_rev={rev_val}&since_host_id={host_id}"
                ))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let idle: Value = serde_json::from_slice(&body_bytes(res).await).unwrap();
    assert_eq!(idle["unchanged"], Value::Bool(true));

    // 5. GET /api/runs/run_a/diff (gen mismatch -> reset: true)
    let res = router
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!(
                    "/api/runs/run_a/diff?window=15m&gen={}&since_rev={rev_val}&since_host_id={host_id}",
                    gen_val + 99
                ))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let reset_json: Value = serde_json::from_slice(&body_bytes(res).await).unwrap();
    assert_eq!(reset_json["reset"], Value::Bool(true));

    // 6. spectrum, events, host
    for uri in [
        "/api/runs/run_a/spectrum",
        "/api/runs/run_a/events?limit=10",
        "/api/host?window=15m",
    ] {
        let res = router
            .clone()
            .oneshot(Request::builder().uri(uri).body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK, "uri={uri}");
    }

    // 7. Optional auth_token protection
    let mut auth_settings = settings.clone();
    auth_settings.auth_token = Some("secret-token-42".into());
    let auth_router = server::router(AppState {
        pool: pool.clone(),
        settings: auth_settings,
    })
    .await
    .unwrap();

    let unauth = auth_router
        .clone()
        .oneshot(Request::builder().uri("/api/runs").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(unauth.status(), StatusCode::UNAUTHORIZED);

    let authed = auth_router
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/runs")
                .header("authorization", "Bearer secret-token-42")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(authed.status(), StatusCode::OK);

    db::checkpoint_and_close(&pool).await;
    let _ = fs::remove_dir_all(&root);
}
