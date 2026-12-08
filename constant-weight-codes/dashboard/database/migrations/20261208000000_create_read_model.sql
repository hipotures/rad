-- cwc-dash SQLite WAL read-model schema (embedded via sqlx::migrate!).
-- SQLite here is a rebuildable cache: deleting the DB file and restarting
-- re-ingests every run from its append-only JSONL files.

CREATE TABLE runs (
    id                TEXT PRIMARY KEY,
    label             TEXT NOT NULL,
    path              TEXT NOT NULL,
    mode              TEXT NOT NULL DEFAULT 'unknown',
    target            TEXT NOT NULL DEFAULT '',
    n                 INTEGER NOT NULL DEFAULT 0,
    d                 INTEGER NOT NULL DEFAULT 0,
    w                 INTEGER NOT NULL DEFAULT 0,
    base_record_m     INTEGER NOT NULL DEFAULT 0,
    target_m          INTEGER NOT NULL DEFAULT 0,
    islands           INTEGER NOT NULL DEFAULT 0,
    budget_sec        REAL NOT NULL DEFAULT 0.0,
    status            TEXT NOT NULL DEFAULT 'IDLE',
    pid               INTEGER,
    started_utc       TEXT,
    updated_utc       TEXT,
    last_seen_ts      TEXT,
    resumed_count     INTEGER NOT NULL DEFAULT 0,
    source_sha256     TEXT,
    seed_path         TEXT,
    seed_sha256       TEXT,
    seed_hull_dim     INTEGER NOT NULL DEFAULT 0,
    meta_json         TEXT,
    spectrum_json     TEXT,
    spectrum_mtime_ns INTEGER NOT NULL DEFAULT 0,
    generation        INTEGER NOT NULL DEFAULT 0,
    data_rev          INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE ingest_offsets (
    run_id       TEXT NOT NULL,
    file_path    TEXT NOT NULL,
    inode        INTEGER NOT NULL,
    byte_offset  INTEGER NOT NULL,
    generation   INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (run_id, file_path)
);

CREATE TABLE timeseries (
    id                 INTEGER PRIMARY KEY AUTOINCREMENT,
    run_id             TEXT NOT NULL,
    file_path          TEXT NOT NULL,
    ts                 TEXT NOT NULL,
    ts_epoch           INTEGER NOT NULL,
    elapsed_sec        REAL NOT NULL DEFAULT 0.0,
    mode               TEXT,
    target             TEXT,
    moves_per_sec      REAL,
    sweeps_per_min     REAL,
    gpu_busy_pct       REAL,
    modeb_ms           REAL,
    scan_ms            REAL,
    host_gap_ms        REAL,
    best_m             INTEGER,
    coh_e_p1           INTEGER,
    coh_e_p2           INTEGER,
    coh_cw             INTEGER,
    coh_vc             INTEGER,
    valid_ooh          INTEGER,
    valid_non_mod4     INTEGER,
    core_drift         INTEGER,
    drift              INTEGER,
    unique_states      INTEGER,
    ovf_pct            REAL,
    too_large_pct      REAL,
    timeout_pct        REAL,
    bbmc_p50_ms        REAL,
    bbmc_p95_ms        REAL,
    cand_p50           INTEGER,
    cand_p95           INTEGER,
    duplicates_seen    INTEGER,
    payload_json       TEXT NOT NULL
);
CREATE INDEX ix_ts_run_epoch ON timeseries (run_id, ts_epoch);
CREATE INDEX ix_ts_run_elapsed ON timeseries (run_id, elapsed_sec);
CREATE INDEX ix_ts_run_file ON timeseries (run_id, file_path);

CREATE TABLE events (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    run_id       TEXT NOT NULL,
    file_path    TEXT NOT NULL,
    ts           TEXT NOT NULL,
    ts_epoch     INTEGER NOT NULL,
    event        TEXT NOT NULL,
    message      TEXT NOT NULL,
    payload_json TEXT NOT NULL
);
CREATE INDEX ix_ev_run_epoch ON events (run_id, ts_epoch);
CREATE INDEX ix_ev_run_file ON events (run_id, file_path);

CREATE TABLE host_gpu_samples (
    id             INTEGER PRIMARY KEY AUTOINCREMENT,
    ts             TEXT NOT NULL,
    ts_epoch       INTEGER NOT NULL,
    cpu_util_pct   REAL,
    ram_used_gb    REAL,
    ram_total_gb   REAL,
    cwc_pid        INTEGER,
    cwc_rss_mb     REAL,
    gpu_util_pct   REAL,
    gpu_vram_gb    REAL,
    gpu_vram_tot   REAL,
    gpu_power_w    REAL,
    gpu_temp_c     REAL,
    gpu_clock_mhz  REAL
);
CREATE INDEX ix_host_epoch ON host_gpu_samples (ts_epoch);
