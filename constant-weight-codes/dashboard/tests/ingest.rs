//! Integration tests for incremental byte-offset JSONL ingestion, partial-line buffering,
//! inode/truncation reset (`runs.generation`), and atomic `spectrum.json` updates.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use app::services::{db, ingest};
use app::settings::RunSource;

static SEQ: AtomicU64 = AtomicU64::new(1);

fn temp_dir(tag: &str) -> PathBuf {
    let n = SEQ.fetch_add(1, Ordering::Relaxed);
    let p = std::env::temp_dir().join(format!("cwcdash-it-{tag}-{}-{n}", std::process::id()));
    let _ = fs::remove_dir_all(&p);
    fs::create_dir_all(&p).unwrap();
    p
}

#[tokio::test]
async fn incremental_tail_partial_line_and_truncation_reset() {
    let root = temp_dir("ingest");
    let run_dir = root.join("run_alpha");
    fs::create_dir_all(&run_dir).unwrap();
    let db_path = root.join("cache.db");
    let pool = db::open(&db_path).await.unwrap();

    fs::write(
        run_dir.join("meta.json"),
        r#"{"run_id":"run_alpha","label":"alpha","mode":"mode-b","target":"A(32,12,13)","n":32,"d":12,"w":13,"base_record_m":441,"target_m":442,"islands":64,"budget_sec":60.0,"status":"ACTIVE","pid":999999,"started_utc":"2026-12-08T00:00:00Z","updated_utc":"2026-12-08T00:00:00Z","resumed_count":0,"source_tree_sha256":"abc123"}"#,
    )
    .unwrap();

    let ts_path = run_dir.join("timeseries.jsonl");
    // Write one complete line + one partial line (missing trailing '\n')
    fs::write(
        &ts_path,
        concat!(
            r#"{"ts":"2026-12-08T00:00:05Z","ts_epoch":1796688005,"elapsed_sec":5.0,"mode":"mode-b","target":"A(32,12,13)","best_m":441,"coh_e_p1":12,"gpu_busy_pct":98.5}"#,
            "\n",
            r#"{"ts":"2026-12-08T00:00:10Z","ts_epoch":1796688010,"elap"#,
        ),
    )
    .unwrap();

    let src = RunSource {
        id: "run_alpha".into(),
        path: run_dir.clone(),
    };
    let st1 = ingest::ingest_run(&pool, &src).await.unwrap();
    assert_eq!(st1.rows, 1);
    assert_eq!(st1.resets, 0);

    // Re-poll with no new newline: 0 rows ingested
    let st2 = ingest::ingest_run(&pool, &src).await.unwrap();
    assert_eq!(st2.rows, 0);

    // Complete the partial line + add a spectrum snapshot
    {
        let mut f = OpenOptions::new().append(true).open(&ts_path).unwrap();
        f.write_all(
            br#"sed_sec":10.0,"mode":"mode-b","target":"A(32,12,13)","best_m":442,"coh_e_p1":0,"gpu_busy_pct":99.1}"#,
        )
        .unwrap();
        f.write_all(b"\n").unwrap();
    }
    fs::write(
        run_dir.join("spectrum.json"),
        r#"{"n":32,"d":12,"w":13,"seed_non_mod4_pairs":702,"best_non_mod4_pairs":500,"seed_dist_hist":{"12":10},"best_dist_hist":{"12":12},"islands":[]}"#,
    )
    .unwrap();

    let st3 = ingest::ingest_run(&pool, &src).await.unwrap();
    assert_eq!(st3.rows, 1);
    assert_eq!(st3.resets, 0);

    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM timeseries WHERE run_id = 'run_alpha'")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, 2);

    let gen_before: i64 = sqlx::query_scalar("SELECT generation FROM runs WHERE id = 'run_alpha'")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(gen_before, 0);

    // Truncate / rewrite timeseries.jsonl with 1 fresh row -> must trigger reset + bump generation
    fs::write(
        &ts_path,
        concat!(
            r#"{"ts":"2026-12-08T00:01:00Z","ts_epoch":1796688060,"elapsed_sec":1.0,"mode":"mode-b","target":"A(32,12,13)","best_m":441,"coh_e_p1":20,"gpu_busy_pct":95.0}"#,
            "\n",
        ),
    )
    .unwrap();

    let st4 = ingest::ingest_run(&pool, &src).await.unwrap();
    assert_eq!(st4.resets, 1);
    assert_eq!(st4.rows, 1);

    let count_after: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM timeseries WHERE run_id = 'run_alpha'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(count_after, 1);

    let gen_after: i64 = sqlx::query_scalar("SELECT generation FROM runs WHERE id = 'run_alpha'")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(gen_after, 1);

    let spec: Option<String> =
        sqlx::query_scalar("SELECT spectrum_json FROM runs WHERE id = 'run_alpha'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(spec.unwrap_or_default().contains("\"best_non_mod4_pairs\":500"));

    // L-7a: blank/malformed complete lines must still advance the persisted offset.
    {
        let mut f = OpenOptions::new().append(true).open(&ts_path).unwrap();
        f.write_all(b"\n{not json}\n").unwrap();
    }
    let st5 = ingest::ingest_run(&pool, &src).await.unwrap();
    assert_eq!(st5.rows, 0);
    let off: i64 = sqlx::query_scalar(
        "SELECT byte_offset FROM ingest_offsets WHERE run_id = 'run_alpha' AND file_path = 'timeseries.jsonl'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(off, fs::metadata(&ts_path).unwrap().len() as i64);

    // L-7b: in-place rewrite (same inode, longer file, old offset not at a line end) -> reset.
    fs::write(
        &ts_path,
        concat!(
            r#"{"ts":"2026-12-08T00:02:00Z","ts_epoch":1796688120,"elapsed_sec":2.0,"mode":"mode-b","target":"A(32,12,13)","best_m":441,"coh_e_p1":18,"gpu_busy_pct":96.0,"pad":"xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx"}"#,
            "\n",
            r#"{"ts":"2026-12-08T00:03:00Z","ts_epoch":1796688180,"elapsed_sec":3.0,"mode":"mode-b","target":"A(32,12,13)","best_m":441,"coh_e_p1":17,"gpu_busy_pct":96.0}"#,
            "\n",
        ),
    )
    .unwrap();
    let st6 = ingest::ingest_run(&pool, &src).await.unwrap();
    assert_eq!(st6.resets, 1);
    assert_eq!(st6.rows, 2);
    let count6: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM timeseries WHERE run_id = 'run_alpha'")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count6, 2);

    db::checkpoint_and_close(&pool).await;
    let _ = fs::remove_dir_all(&root);
}
