-- Phase-4 ML Meta-Controller online refit snapshots (ingested from ml_refits.jsonl).

CREATE TABLE ml_refits (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    run_id       TEXT NOT NULL,
    file_path    TEXT NOT NULL,
    ts           TEXT NOT NULL,
    ts_epoch     INTEGER NOT NULL,
    elapsed_sec  REAL NOT NULL DEFAULT 0.0,
    refit_idx    INTEGER NOT NULL DEFAULT 0,
    cost_r2      REAL,
    cost_mae     REAL,
    hard_auc     REAL,
    gate_open    INTEGER NOT NULL DEFAULT 0,
    pt_t_scale   REAL,
    payload_json TEXT NOT NULL
);
CREATE INDEX ix_mlr_run_epoch ON ml_refits (run_id, ts_epoch);
CREATE INDEX ix_mlr_run_file ON ml_refits (run_id, file_path);
