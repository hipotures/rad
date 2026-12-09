//! Clean, zero-overhead progress telemetry, discovery event banners, finite-scan exact
//! space reporting, and graceful SIGINT/SIGTERM handling (zero external crates).
//!
//! All periodic heartbeats are printed strictly from host-side monitor/outer loops on a
//! wall-clock timer controlled by `--report-sec <N>` (default 60s; 0 disables heartbeats).
//! Immediate milestone banners are emitted only on genuine discoveries (new record,
//! new best verified no-dup E, or new valid GF(2) out-of-hull escape).

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

static STOP_REQUESTED: AtomicBool = AtomicBool::new(false);

#[cfg(unix)]
unsafe extern "C" {
    fn signal(sig: i32, handler: usize) -> usize;
}

extern "C" fn handle_signal(sig: i32) {
    STOP_REQUESTED.store(true, Ordering::Relaxed);
    // Restore SIG_DFL (0) immediately so a second Ctrl+C / SIGTERM forces immediate abort.
    #[cfg(unix)]
    unsafe {
        signal(sig, 0usize);
    }
}

/// Install graceful SIGINT (2) and SIGTERM (15) handlers so the first signal requests a clean
/// shutdown (finish current batch, flush atomic checkpoint, print summary) and a second signal
/// aborts immediately via SIG_DFL.
pub fn install_signal_handlers() {
    #[cfg(unix)]
    unsafe {
        let handler_addr = handle_signal as *const () as usize;
        signal(2, handler_addr);
        signal(15, handler_addr);
    }
}

#[inline]
pub fn stop_requested() -> bool {
    STOP_REQUESTED.load(Ordering::Relaxed)
}

#[inline]
pub fn stop_flag() -> &'static AtomicBool {
    &STOP_REQUESTED
}

/// Consistent exit code: 0 on normal completion, 130 on graceful SIGINT/SIGTERM shutdown.
#[inline]
pub fn exit_code_if_interrupted() -> i32 {
    if stop_requested() { 130 } else { 0 }
}

/// Exact binomial coefficient C(n, k) for n <= 64.
pub fn comb_u64(n: u32, k: u32) -> u64 {
    if k > n {
        return 0;
    }
    let k = k.min(n - k);
    let mut num = 1u128;
    let mut den = 1u128;
    for i in 1..=(k as u128) {
        num *= (n as u128 - k as u128) + i;
        den *= i;
    }
    (num / den) as u64
}

/// Format integer with thousands commas (e.g. `1420` -> `"1,420"`).
pub fn fmt_commas(n: u64) -> String {
    let s = n.to_string();
    let bytes = s.as_bytes();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    let rem = bytes.len() % 3;
    for (i, &b) in bytes.iter().enumerate() {
        if i > 0 && (i % 3 == rem) {
            out.push(',');
        }
        out.push(b as char);
    }
    out
}

/// Format seconds as `HH:MM:SS`.
pub fn fmt_hms(sec: f64) -> String {
    let total = sec.max(0.0).round() as u64;
    let h = total / 3600;
    let m = (total % 3600) / 60;
    let s = total % 60;
    format!("{h:02}:{m:02}:{s:02}")
}

/// Fixed-width ETA formatter (e.g. `14m00s`, `07m30s`, `00m42s`, `01h12m`) so terminal columns never jump.
pub fn fmt_eta(rem_sec: f64) -> String {
    let s = rem_sec.max(0.0).round() as u64;
    if s < 3600 {
        let m = s / 60;
        let rs = s % 60;
        format!("{m:02}m{rs:02}s")
    } else {
        let h = s / 3600;
        let m = (s % 3600) / 60;
        format!("{h:02}h{m:02}m")
    }
}

/// Format open-ended search budget prefix: `[00:05:00/00:30:00  17% ETA 25m00s]`.
pub fn fmt_budget(elapsed_sec: f64, budget_sec: f64) -> String {
    let pct = if budget_sec > 0.0 {
        (100.0 * elapsed_sec / budget_sec).clamp(0.0, 100.0)
    } else {
        100.0
    };
    let rem = (budget_sec - elapsed_sec).max(0.0);
    format!(
        "[{}/{} {:3.0}% ETA {}]",
        fmt_hms(elapsed_sec),
        fmt_hms(budget_sec),
        pct,
        fmt_eta(rem)
    )
}

/// Host-side periodic wall-clock heartbeat gate (zero overhead; 0 sec disables periodic lines).
pub struct HeartbeatTimer {
    interval: Option<Duration>,
    last: Instant,
}

impl HeartbeatTimer {
    pub fn new(report_sec: u64) -> Self {
        Self {
            interval: if report_sec == 0 {
                None
            } else {
                Some(Duration::from_secs(report_sec))
            },
            last: Instant::now(),
        }
    }

    #[inline]
    pub fn due(&mut self) -> bool {
        if let Some(iv) = self.interval
            && self.last.elapsed() >= iv
        {
            self.last = Instant::now();
            return true;
        }
        false
    }
}

pub fn emit_stderr_line(line: &str) {
    let mut err = io::stderr().lock();
    let _ = writeln!(err, "{line}");
    let _ = err.flush();
}

/// Immediate milestone banner: NEW RECORD (always verified before emitting).
pub fn emit_new_record(m: usize, base_m: usize, path: &Path) {
    let delta = m as isize - base_m as isize;
    emit_stderr_line(&format!(
        ">>> [NEW RECORD] M={m} ({delta:+}, verified=PASS) saved to {}",
        path.display()
    ));
}

/// Immediate milestone banner: NEW BEST verified no-dup coherent E in Mode B.
pub fn emit_new_best_e(
    target_m: usize,
    strict_pow: u32,
    e: u32,
    cw: u32,
    vc: usize,
    hull_out: usize,
) {
    emit_stderr_line(&format!(
        ">>> [NEW BEST E] M_target={target_m} (p={strict_pow}) E={e} (cw={cw}, vc={vc}, hull_out={hull_out}) [verified no-dup]"
    ));
}

/// Immediate milestone banner: genuine GF(2) hull escape on a valid code (only when out_of_hull > 0!).
pub fn emit_hull_escape(valid_m: usize, hull_out: usize, non_mod4: u64, drift: usize) {
    if hull_out == 0 {
        return;
    }
    emit_stderr_line(&format!(
        ">>> [HULL ESCAPE] valid M={valid_m} new max out_of_hull={hull_out} (non_mod4={non_mod4}, drift={drift})"
    ));
}

/// Exact finite-space completion telemetry line for exhaustive scans (R_{<=K}, tile sweeps).
pub fn emit_finite_scan_done(
    op_name: &str,
    n: u32,
    d: u32,
    w: u32,
    tiles_done: usize,
    tiles_total: usize,
    found: u64,
    elapsed_ms: f64,
    overflowed: bool,
) {
    let space = comb_u64(n, w);
    let pct = if tiles_total > 0 {
        100.0 * tiles_done as f64 / tiles_total as f64
    } else {
        100.0
    };
    emit_stderr_line(&format!(
        "[EXACT {op_name}] A({n},{d},{w}) space={}/{} ({pct:.1}%, tiles={tiles_done}/{tiles_total}) | found={} | {:.2} ms | ovf={overflowed}",
        fmt_commas(space),
        fmt_commas(space),
        fmt_commas(found),
        elapsed_ms
    ));
}

/// Clean end-of-run summary block printed at normal exit or SIGINT.
pub struct RunEndSummary<'a> {
    pub mode: &'a str,
    pub label: &'a str,
    pub n: u32,
    pub d: u32,
    pub w: u32,
    pub elapsed_sec: f64,
    pub interrupted: bool,
    pub work_desc: String,
    pub gpu_busy_pct: f64,
    pub ovf_pct: f64,
    pub timeout_pct: f64,
    pub valid_run: bool,
    pub base_m: usize,
    pub best_m: usize,
    pub max_out_of_hull: usize,
    pub non_mod4_pairs: u64,
    pub drift: usize,
    pub saved_paths: Vec<String>,
    pub checkpoint_path: Option<String>,
}

pub fn emit_end_summary(s: &RunEndSummary<'_>) {
    // L-8: a zero baseline means "no baseline given" (e.g. orbit-search without --base-m).
    let outcome = if s.base_m == 0 {
        format!("BEST M={} (no baseline given; pass --base-m <known record> to compare)", s.best_m)
    } else if s.best_m > s.base_m {
        format!(
            "NEW RECORD M={} (+{} over baseline M={})",
            s.best_m,
            s.best_m - s.base_m,
            s.base_m
        )
    } else if s.max_out_of_hull > 0 {
        format!(
            "HULL ESCAPE at M={} (out_of_hull={}, non_mod4={}, drift={})",
            s.best_m, s.max_out_of_hull, s.non_mod4_pairs, s.drift
        )
    } else {
        format!(
            "NO IMPROVEMENT OVER BASELINE (M={}, out_of_hull=0, non_mod4={}, drift={})",
            s.best_m, s.non_mod4_pairs, s.drift
        )
    };
    let status = match (s.interrupted, &s.checkpoint_path) {
        (true, Some(cp)) => format!("INTERRUPTED (checkpoint saved to {cp}; exit 130)"),
        (true, None) => "INTERRUPTED (SIGINT; exit 130)".to_string(),
        (false, Some(cp)) => format!("COMPLETED (checkpoint saved to {cp})"),
        (false, None) => "COMPLETED".to_string(),
    };
    let mut err = io::stderr().lock();
    let _ = writeln!(err, "--- SUMMARY [STATUS: {status}] {} ({}) A({},{},{}) in {} ---", s.mode, s.label, s.n, s.d, s.w, fmt_hms(s.elapsed_sec));
    let _ = writeln!(err, "  Work:    {}", s.work_desc);
    let _ = writeln!(
        err,
        "  Health:  gpu_busy={:.1}% | ovf={:.2}% | timeout={:.2}% | valid_run={}",
        s.gpu_busy_pct, s.ovf_pct, s.timeout_pct, s.valid_run
    );
    let _ = writeln!(err, "  Outcome: {outcome}");
    if s.saved_paths.is_empty() {
        let _ = writeln!(err, "  Saved:   (none)");
    } else {
        let _ = writeln!(err, "  Saved:   {}", s.saved_paths.join(", "));
    }
    let _ = err.flush();
}

// =========================================================================
// Structured Run-Directory Telemetry Writer (cwc-dash producer contract)
// Zero external crates; strictly host-timer / milestone emission (<0.1% overhead).
// =========================================================================

/// Deterministic SHA-256 of the compiled Rust + CUDA source tree (computed in build.rs).
#[inline]
pub fn source_tree_sha256() -> &'static str {
    env!("CWC_SOURCE_SHA256")
}

/// Pure-Rust FIPS 180-4 SHA-256 returning lowercase 64-char hex string.
pub fn sha256_hex(input: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
        0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
        0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
        0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
        0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
        0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
        0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
        0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
    ];
    let mut data = Vec::with_capacity(input.len() + 72);
    data.extend_from_slice(input);
    let bit_len = (input.len() as u64) * 8;
    data.push(0x80);
    while (data.len() % 64) != 56 {
        data.push(0);
    }
    data.extend_from_slice(&bit_len.to_be_bytes());
    for block in data.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([block[4 * i], block[4 * i + 1], block[4 * i + 2], block[4 * i + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh.wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }
    let mut hex = String::with_capacity(64);
    for val in h {
        for b in val.to_be_bytes() {
            use std::fmt::Write as _;
            let _ = write!(&mut hex, "{b:02x}");
        }
    }
    hex
}

pub fn sha256_file(path: &Path) -> Option<String> {
    fs::read(path).ok().map(|b| sha256_hex(&b))
}

/// Convert unix epoch seconds to UTC `(YYYY, MM, DD, hh, mm, ss)` via Howard Hinnant's algorithm.
fn civil_from_unix(secs: i64) -> (i64, u32, u32, u32, u32, u32) {
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400) as u32;
    let hh = rem / 3600;
    let mm = (rem % 3600) / 60;
    let ss = rem % 60;
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = (if mp < 10 { mp + 3 } else { mp - 9 }) as u32;
    let year = y + i64::from(m <= 2);
    (year, m, d, hh, mm, ss)
}

/// Return `(ISO-8601 UTC string, unix epoch seconds)`.
pub fn utc_now_iso_and_epoch() -> (String, i64) {
    let dur = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let epoch = dur.as_secs() as i64;
    let (y, m, d, hh, mm, ss) = civil_from_unix(epoch);
    (format!("{y:04}-{m:02}-{d:02}T{hh:02}:{mm:02}:{ss:02}Z"), epoch)
}

/// Compact UTC timestamp for auto-named run directories (`YYYYMMDDTHHMMSSZ`).
pub fn utc_compact_stamp() -> String {
    let dur = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let (y, m, d, hh, mm, ss) = civil_from_unix(dur.as_secs() as i64);
    format!("{y:04}{m:02}{d:02}T{hh:02}{mm:02}{ss:02}Z")
}

/// Resolve `--run-dir` option: `"auto"` expands to `work/runs/<UTC>-<mode>-<label>/`.
pub fn resolve_run_dir(opt: Option<PathBuf>, mode: &str, label: &str) -> Option<PathBuf> {
    opt.map(|p| {
        if p.as_os_str() == "auto" {
            let safe_label: String = label
                .chars()
                .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
                .collect();
            PathBuf::from("work/runs").join(format!("{}-{mode}-{safe_label}", utc_compact_stamp()))
        } else {
            p
        }
    })
}

/// Escape string for JSON string literal (without outer quotes).
pub fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                use std::fmt::Write as _;
                let _ = write!(&mut out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out
}

pub fn json_str_array(items: &[String]) -> String {
    let mut out = String::from("[");
    for (i, s) in items.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push('"');
        out.push_str(&json_escape(s));
        out.push('"');
    }
    out.push(']');
    out
}

/// Atomic file write via `<path>.tmp` + `rename` (no partial JSON ever visible to readers).
pub fn write_atomic_text(path: &Path, content: &str) -> Result<(), String> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)
            .map_err(|e| format!("create_dir_all {}: {e}", parent.display()))?;
    }
    let mut tmp_os = path.as_os_str().to_os_string();
    tmp_os.push(".tmp");
    let tmp_path = Path::new(&tmp_os);
    {
        let mut f = File::create(tmp_path)
            .map_err(|e| format!("create {}: {e}", tmp_path.display()))?;
        f.write_all(content.as_bytes())
            .map_err(|e| format!("write {}: {e}", tmp_path.display()))?;
    }
    fs::rename(tmp_path, path)
        .map_err(|e| format!("rename {} -> {}: {e}", tmp_path.display(), path.display()))?;
    Ok(())
}

/// Static + lifecycle metadata stored in `<run-dir>/meta.json`.
#[derive(Clone, Debug)]
pub struct RunMeta {
    pub run_id: String,
    pub label: String,
    pub mode: String,
    pub n: u32,
    pub d: u32,
    pub w: u32,
    pub base_record_m: usize,
    pub target_m: usize,
    pub islands: usize,
    pub budget_sec: f64,
    pub seed_path: String,
    pub seed_sha256: String,
    pub seed_hash: u64,
    pub seed_hull_dim: usize,
    pub seed_linear_rank: usize,
    pub argv: Vec<String>,
    pub started_utc: String,
    pub resumed_count: u32,
}

impl RunMeta {
    fn to_json(&self, status: &str, updated_utc: &str, pid: u32) -> String {
        format!(
            concat!(
                "{{\n",
                "  \"run_id\": \"{}\",\n",
                "  \"label\": \"{}\",\n",
                "  \"mode\": \"{}\",\n",
                "  \"target\": \"A({},{},{})\",\n",
                "  \"status\": \"{}\",\n",
                "  \"pid\": {},\n",
                "  \"started_utc\": \"{}\",\n",
                "  \"updated_utc\": \"{}\",\n",
                "  \"resumed_count\": {},\n",
                "  \"source_tree_sha256\": \"{}\",\n",
                "  \"n\": {},\n",
                "  \"d\": {},\n",
                "  \"w\": {},\n",
                "  \"base_record_m\": {},\n",
                "  \"target_m\": {},\n",
                "  \"islands\": {},\n",
                "  \"budget_sec\": {:.2},\n",
                "  \"seed_path\": \"{}\",\n",
                "  \"seed_sha256\": \"{}\",\n",
                "  \"seed_hash\": \"{:#018x}\",\n",
                "  \"seed_hull_dim\": {},\n",
                "  \"seed_linear_rank\": {},\n",
                "  \"argv\": {}\n",
                "}}\n"
            ),
            json_escape(&self.run_id),
            json_escape(&self.label),
            json_escape(&self.mode),
            self.n,
            self.d,
            self.w,
            json_escape(status),
            pid,
            json_escape(&self.started_utc),
            json_escape(updated_utc),
            self.resumed_count,
            source_tree_sha256(),
            self.n,
            self.d,
            self.w,
            self.base_record_m,
            self.target_m,
            self.islands,
            self.budget_sec,
            json_escape(&self.seed_path),
            json_escape(&self.seed_sha256),
            self.seed_hash,
            self.seed_hull_dim,
            self.seed_linear_rank,
            json_str_array(&self.argv),
        )
    }
}

/// Extract an integer field `"key": 123` from a small JSON file without external crates.
fn parse_json_u32_field(text: &str, key: &str) -> Option<u32> {
    let needle = format!("\"{key}\"");
    let pos = text.find(&needle)?;
    let rest = &text[pos + needle.len()..];
    let colon = rest.find(':')?;
    let after = rest[colon + 1..].trim_start();
    let digits: String = after.chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse().ok()
}

fn parse_json_str_field(text: &str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\"");
    let pos = text.find(&needle)?;
    let rest = &text[pos + needle.len()..];
    let colon = rest.find(':')?;
    let after = rest[colon + 1..].trim_start();
    if !after.starts_with('"') {
        return None;
    }
    let inner = &after[1..];
    let end = inner.find('"')?;
    Some(inner[..end].to_string())
}

/// Lightweight, decoupled JSON/JSONL telemetry writer for `cwc-dash`.
/// Never holds database connections or locks; readers tail files read-only by byte offset.
pub struct RunTelemetryWriter {
    pub dir: PathBuf,
    meta: RunMeta,
    ts_file: File,
    ev_file: File,
    ml_file: Option<File>,
    metrics_timer: HeartbeatTimer,
    spectrum_timer: HeartbeatTimer,
    pid: u32,
}

impl RunTelemetryWriter {
    pub fn open(
        dir: &Path,
        mut meta: RunMeta,
        metrics_sec: u64,
        is_resume: bool,
    ) -> Result<Self, String> {
        fs::create_dir_all(dir).map_err(|e| format!("create run-dir {}: {e}", dir.display()))?;
        let (now_iso, _) = utc_now_iso_and_epoch();
        if meta.run_id.is_empty() {
            meta.run_id = dir
                .file_name()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| meta.label.clone());
        }

        // Preserve original started_utc and bump resumed_count when resuming into an existing run-dir.
        let meta_path = dir.join("meta.json");
        let existing_run = meta_path.is_file();
        if existing_run
            && let Ok(old_txt) = fs::read_to_string(&meta_path)
        {
            if let Some(orig_start) = parse_json_str_field(&old_txt, "started_utc") {
                meta.started_utc = orig_start;
            }
            let prev_rc = parse_json_u32_field(&old_txt, "resumed_count").unwrap_or(0);
            meta.resumed_count = prev_rc + 1;
        } else if meta.started_utc.is_empty() {
            meta.started_utc = now_iso.clone();
        }

        let pid = std::process::id();
        write_atomic_text(&meta_path, &meta.to_json("ACTIVE", &now_iso, pid))?;

        let ts_file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(dir.join("timeseries.jsonl"))
            .map_err(|e| format!("open timeseries.jsonl: {e}"))?;
        let ev_file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(dir.join("events.jsonl"))
            .map_err(|e| format!("open events.jsonl: {e}"))?;

        let spec_sec = if metrics_sec == 0 {
            30
        } else {
            (metrics_sec * 4).clamp(15, 60)
        };
        let mut w = Self {
            dir: dir.to_path_buf(),
            meta,
            ts_file,
            ev_file,
            ml_file: None,
            metrics_timer: HeartbeatTimer::new(metrics_sec),
            spectrum_timer: HeartbeatTimer::new(spec_sec),
            pid,
        };
        if is_resume || existing_run {
            let rc = w.meta.resumed_count;
            w.emit_event(
                "RESUMED",
                &format!("Resumed {} run (resume #{rc})", w.meta.mode),
                &format!("\"resumed_count\":{rc}"),
            );
        } else {
            let lbl = w.meta.label.clone();
            let md = w.meta.mode.clone();
            w.emit_event("STARTED", &format!("Started {md} run {lbl}"), "");
        }
        Ok(w)
    }

    #[inline]
    pub fn metrics_due(&mut self) -> bool {
        self.metrics_timer.due()
    }

    #[inline]
    pub fn spectrum_due(&mut self) -> bool {
        self.spectrum_timer.due()
    }

    pub fn append_timeseries(&mut self, json_line: &str) {
        let _ = writeln!(self.ts_file, "{json_line}");
        let _ = self.ts_file.flush();
    }

    pub fn append_ml_refit(&mut self, json_line: &str) {
        if self.ml_file.is_none() {
            if let Ok(f) = OpenOptions::new()
                .create(true)
                .append(true)
                .open(self.dir.join("ml_refits.jsonl"))
            {
                self.ml_file = Some(f);
            }
        }
        if let Some(ref mut f) = self.ml_file {
            let _ = writeln!(f, "{json_line}");
            let _ = f.flush();
        }
    }

    pub fn emit_event(&mut self, event: &str, message: &str, extra_fields: &str) {
        let (ts, epoch) = utc_now_iso_and_epoch();
        let target = format!("A({},{},{})", self.meta.n, self.meta.d, self.meta.w);
        let tail = if extra_fields.is_empty() {
            String::new()
        } else {
            format!(",{extra_fields}")
        };
        let line = format!(
            "{{\"ts\":\"{ts}\",\"ts_epoch\":{epoch},\"event\":\"{}\",\"mode\":\"{}\",\"target\":\"{target}\",\"message\":\"{}\"{tail}}}",
            json_escape(event),
            json_escape(&self.meta.mode),
            json_escape(message),
        );
        let _ = writeln!(self.ev_file, "{line}");
        let _ = self.ev_file.flush();
    }

    pub fn write_spectrum_atomic(&mut self, json_body: &str) {
        let _ = write_atomic_text(&self.dir.join("spectrum.json"), json_body);
    }

    pub fn update_status(&mut self, status: &str) {
        let (now_iso, _) = utc_now_iso_and_epoch();
        let _ = write_atomic_text(
            &self.dir.join("meta.json"),
            &self.meta.to_json(status, &now_iso, self.pid),
        );
    }

    pub fn finish(&mut self, interrupted: bool, summary_msg: &str) {
        let status = if interrupted { "INTERRUPTED" } else { "COMPLETED" };
        self.emit_event(status, summary_msg, "");
        self.update_status(status);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_known_vectors() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(source_tree_sha256().len(), 64);
    }

    #[test]
    fn utc_epoch_conversion() {
        assert_eq!(civil_from_unix(0), (1970, 1, 1, 0, 0, 0));
        assert_eq!(civil_from_unix(1_700_000_000), (2023, 11, 14, 22, 13, 20));
    }

    #[test]
    fn run_telemetry_writer_resume_appends() {
        let dir = std::env::temp_dir().join(format!("cwc_tel_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let meta = RunMeta {
            run_id: "test-run".into(),
            label: "test".into(),
            mode: "mode-b".into(),
            n: 32,
            d: 12,
            w: 13,
            base_record_m: 441,
            target_m: 442,
            islands: 64,
            budget_sec: 20.0,
            seed_path: "seeds/a32_12_13_441.hex".into(),
            seed_sha256: "deadbeef".into(),
            seed_hash: 42,
            seed_hull_dim: 16,
            seed_linear_rank: 15,
            argv: vec!["cwc".into(), "mode-b".into()],
            started_utc: String::new(),
            resumed_count: 0,
        };
        {
            let mut w = RunTelemetryWriter::open(&dir, meta.clone(), 5, false).unwrap();
            w.append_timeseries("{\"ts_epoch\":1,\"best_m\":441}");
            w.finish(true, "interrupted test");
        }
        {
            let mut w = RunTelemetryWriter::open(&dir, meta, 5, true).unwrap();
            w.append_timeseries("{\"ts_epoch\":2,\"best_m\":442}");
            w.finish(false, "done test");
        }
        let ts_lines: Vec<String> = fs::read_to_string(dir.join("timeseries.jsonl"))
            .unwrap()
            .lines()
            .map(String::from)
            .collect();
        assert_eq!(ts_lines.len(), 2);
        let ev_txt = fs::read_to_string(dir.join("events.jsonl")).unwrap();
        assert!(ev_txt.contains("\"STARTED\""));
        assert!(ev_txt.contains("\"RESUMED\""));
        assert!(ev_txt.contains("\"INTERRUPTED\""));
        assert!(ev_txt.contains("\"COMPLETED\""));
        let meta_txt = fs::read_to_string(dir.join("meta.json")).unwrap();
        assert!(meta_txt.contains("\"resumed_count\": 1"));
        assert!(meta_txt.contains("\"status\": \"COMPLETED\""));
        let _ = fs::remove_dir_all(&dir);
    }
}
