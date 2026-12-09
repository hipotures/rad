//! Atomic, self-verifying binary checkpointing for Mode B and Destroy & Repair (D&R).
//! Zero external Cargo crates.
//!
//! Layout:
//!   Fixed 64-byte header (little-endian):
//!     [0..8]   magic          = b"CWCCHK01"
//!     [8..12]  version        = 1u32
//!     [12..16] mode_tag       = 1u32 (mode-b) | 2u32 (dr)
//!     [16..20] n              = u32
//!     [20..24] d              = u32
//!     [24..28] w              = u32
//!     [28..32] target_m       = u32
//!     [32..40] seed_hash      = u64 (canonical_code_hash of original reference seed)
//!     [40..48] body_len       = u64
//!     [48..56] body_crc64     = u64 (ECMA-182 CRC-64 over body bytes)
//!     [56..64] reserved       = 0u64
//!   Body:
//!     Exact little-endian serialization of the full Mode B or D&R state.
//!
//! Atomicity:
//!   Writes to `<path>.tmp`, calls `File::sync_all()`, and atomically renames over `<path>`.

use crate::code::CwcParams;
use crate::mode_b::{CoherentSnapshot, ModeBIslandMeta};
use std::collections::HashSet;
use std::fs::{self, File};
use std::io::Write;
use std::path::Path;

pub const CKPT_MAGIC: &[u8; 8] = b"CWCCHK01";
/// v3 (2026-12-09): Mode B body gains a trailing section with PAWS word weights, the PT ladder
/// permutation, per-regime PT temperature scales and the PT phase (M-3). v2 files still load.
pub const CKPT_VERSION: u32 = 3;
/// Oldest checkpoint version accepted by the loaders.
pub const CKPT_MIN_VERSION: u32 = 2;
pub const MODE_TAG_MODE_B: u32 = 1;
pub const MODE_TAG_DR: u32 = 2;
const HEADER_LEN: usize = 64;

/// Standard CRC-64-ECMA (polynomial 0x42F0E1EBA9EA3693) over arbitrary byte slice.
pub fn crc64_ecma(data: &[u8]) -> u64 {
    const POLY: u64 = 0x42F0_E1EB_A9EA_3693;
    let mut crc = 0xFFFF_FFFF_FFFF_FFFFu64;
    for &b in data {
        crc ^= (b as u64) << 56;
        for _ in 0..8 {
            if (crc & 0x8000_0000_0000_0000) != 0 {
                crc = (crc << 1) ^ POLY;
            } else {
                crc <<= 1;
            }
        }
    }
    !crc
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckpointHeader {
    pub version: u32,
    pub mode_tag: u32,
    pub n: u32,
    pub d: u32,
    pub w: u32,
    pub target_m: u32,
    pub seed_hash: u64,
    pub body_len: u64,
    pub body_crc64: u64,
}

struct BinWriter {
    buf: Vec<u8>,
}

impl BinWriter {
    fn with_capacity(cap: usize) -> Self {
        Self {
            buf: Vec::with_capacity(cap),
        }
    }
    fn u8(&mut self, v: u8) {
        self.buf.push(v);
    }
    fn u32(&mut self, v: u32) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }
    fn u64(&mut self, v: u64) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }
    fn f32(&mut self, v: f32) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }
    fn f64(&mut self, v: f64) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }
    fn vec_u32(&mut self, v: &[u32]) {
        self.u64(v.len() as u64);
        self.buf.reserve(v.len() * 4);
        for &x in v {
            self.u32(x);
        }
    }
    fn vec_u8(&mut self, v: &[u8]) {
        self.u64(v.len() as u64);
        self.buf.extend_from_slice(v);
    }
    fn vec_f64(&mut self, v: &[f64]) {
        self.u64(v.len() as u64);
        for &x in v {
            self.f64(x);
        }
    }
    fn vec_u64(&mut self, v: &[u64]) {
        self.u64(v.len() as u64);
        self.buf.reserve(v.len() * 8);
        for &x in v {
            self.u64(x);
        }
    }
    fn snapshot(&mut self, s: &CoherentSnapshot) {
        self.u8(u8::from(s.present));
        self.u32(s.strict_pow);
        self.u32(s.strict_e);
        self.u32(s.conf_words);
        self.u64(s.vc_size as u64);
        self.u64(s.drift_vs_seed as u64);
        self.u64(s.out_of_hull as u64);
        self.u64(s.non_mod4_pairs);
        self.u64(s.duplicates as u64);
    }
    fn island_meta(&mut self, m: &ModeBIslandMeta) {
        self.u64(m.rng_state);
        self.u32(m.step);
        self.u32(m.cur_strict_e);
        self.u32(m.cur_conf_words);
        self.u32(m.best_strict_e);
        self.u32(m.best_conf_words);
        self.u32(m.stall);
        self.u32(m.reheat_left);
        self.u32(m.ring_pos);
        self.f32(m.temp_base);
        self.f32(m.temp_reheat);
        self.u32(m.tabu_len);
        self.u32(m.word_tenure);
        self.u32(m.stall_limit);
        self.u32(m.reheat_steps);
        self.u32(m.core_pct);
        self.u32(m.strict_pow);
        self.u32(m.margin_w);
        self.u32(m.initialized);
    }
}

struct BinReader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> BinReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }
    fn ensure_eof(&self) -> Result<(), String> {
        if self.pos != self.data.len() {
            return Err(format!(
                "checkpoint has {} trailing unparsed bytes (pos={}, len={})",
                self.data.len() - self.pos,
                self.pos,
                self.data.len()
            ));
        }
        Ok(())
    }
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        if self.pos.checked_add(n).is_none_or(|end| end > self.data.len()) {
            return Err(format!(
                "checkpoint truncated at offset {} (need {n} bytes, len={})",
                self.pos,
                self.data.len()
            ));
        }
        let s = &self.data[self.pos..self.pos + n];
        self.pos += n;
        Ok(s)
    }
    fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }
    fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn u64(&mut self) -> Result<u64, String> {
        Ok(u64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }
    fn f32(&mut self) -> Result<f32, String> {
        Ok(f32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn f64(&mut self) -> Result<f64, String> {
        Ok(f64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }
    fn vec_u32(&mut self) -> Result<Vec<u32>, String> {
        let len = self.u64()? as usize;
        if len > 200_000_000 {
            return Err(format!("checkpoint vec_u32 length {len} exceeds sanity limit"));
        }
        let mut out = Vec::with_capacity(len);
        for _ in 0..len {
            out.push(self.u32()?);
        }
        Ok(out)
    }
    fn vec_u8(&mut self) -> Result<Vec<u8>, String> {
        let len = self.u64()? as usize;
        if len > 800_000_000 {
            return Err(format!("checkpoint vec_u8 length {len} exceeds sanity limit"));
        }
        Ok(self.take(len)?.to_vec())
    }
    fn vec_f64(&mut self) -> Result<Vec<f64>, String> {
        let len = self.u64()? as usize;
        if len > 1_000_000 {
            return Err(format!("checkpoint vec_f64 length {len} exceeds sanity limit"));
        }
        let mut out = Vec::with_capacity(len);
        for _ in 0..len {
            out.push(self.f64()?);
        }
        Ok(out)
    }
    fn vec_u64(&mut self) -> Result<Vec<u64>, String> {
        let len = self.u64()? as usize;
        if len > 100_000_000 {
            return Err(format!("checkpoint vec_u64 length {len} exceeds sanity limit"));
        }
        let mut out = Vec::with_capacity(len);
        for _ in 0..len {
            out.push(self.u64()?);
        }
        Ok(out)
    }
    fn snapshot(&mut self) -> Result<CoherentSnapshot, String> {
        Ok(CoherentSnapshot {
            present: self.u8()? != 0,
            strict_pow: self.u32()?,
            strict_e: self.u32()?,
            conf_words: self.u32()?,
            vc_size: self.u64()? as usize,
            drift_vs_seed: self.u64()? as usize,
            out_of_hull: self.u64()? as usize,
            non_mod4_pairs: self.u64()?,
            duplicates: self.u64()? as usize,
        })
    }
    fn island_meta(&mut self) -> Result<ModeBIslandMeta, String> {
        Ok(ModeBIslandMeta {
            rng_state: self.u64()?,
            step: self.u32()?,
            cur_strict_e: self.u32()?,
            cur_conf_words: self.u32()?,
            best_strict_e: self.u32()?,
            best_conf_words: self.u32()?,
            stall: self.u32()?,
            reheat_left: self.u32()?,
            ring_pos: self.u32()?,
            temp_base: self.f32()?,
            temp_reheat: self.f32()?,
            tabu_len: self.u32()?,
            word_tenure: self.u32()?,
            stall_limit: self.u32()?,
            reheat_steps: self.u32()?,
            core_pct: self.u32()?,
            strict_pow: self.u32()?,
            margin_w: self.u32()?,
            initialized: self.u32()?,
            cur_soft_e: 0,
            pad0: 0,
        })
    }
}

fn write_atomic_framed(
    path: &Path,
    mode_tag: u32,
    params: CwcParams,
    target_m: usize,
    seed_hash: u64,
    body: &[u8],
) -> Result<(), String> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent).map_err(|e| format!("create_dir_all {}: {e}", parent.display()))?;
    }
    let crc = crc64_ecma(body);
    let mut header = Vec::with_capacity(HEADER_LEN);
    header.extend_from_slice(CKPT_MAGIC);
    header.extend_from_slice(&CKPT_VERSION.to_le_bytes());
    header.extend_from_slice(&mode_tag.to_le_bytes());
    header.extend_from_slice(&params.n.to_le_bytes());
    header.extend_from_slice(&params.d.to_le_bytes());
    header.extend_from_slice(&params.w.to_le_bytes());
    header.extend_from_slice(&(target_m as u32).to_le_bytes());
    header.extend_from_slice(&seed_hash.to_le_bytes());
    header.extend_from_slice(&(body.len() as u64).to_le_bytes());
    header.extend_from_slice(&crc.to_le_bytes());
    header.extend_from_slice(&0u64.to_le_bytes());
    debug_assert_eq!(header.len(), HEADER_LEN);

    let mut tmp_os = path.as_os_str().to_os_string();
    tmp_os.push(".tmp");
    let tmp_path = Path::new(&tmp_os);

    {
        let mut f = File::create(tmp_path)
            .map_err(|e| format!("create tmp checkpoint {}: {e}", tmp_path.display()))?;
        f.write_all(&header)
            .and_then(|_| f.write_all(body))
            .and_then(|_| f.sync_all())
            .map_err(|e| format!("write/sync checkpoint {}: {e}", tmp_path.display()))?;
    }
    fs::rename(tmp_path, path)
        .map_err(|e| format!("atomic rename {} -> {}: {e}", tmp_path.display(), path.display()))?;
    // L2: Best-effort fsync of parent directory so the rename is durable across power loss.
    let parent_dir = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    if let Ok(dir) = File::open(parent_dir) {
        let _ = dir.sync_all();
    }
    Ok(())
}

fn read_verified_framed(
    path: &Path,
    expected_mode_tag: u32,
    expected_params: CwcParams,
    expected_target_m: usize,
    expected_seed_hash: u64,
) -> Result<(CheckpointHeader, Vec<u8>), String> {
    let raw = fs::read(path).map_err(|e| format!("read checkpoint {}: {e}", path.display()))?;
    if raw.len() < HEADER_LEN {
        return Err(format!(
            "checkpoint {} too short ({} bytes < {HEADER_LEN})",
            path.display(),
            raw.len()
        ));
    }
    // I-1: reserved header bytes 56..64 are written as zero and not covered by the CRC.
    if raw[56..HEADER_LEN].iter().any(|&b| b != 0) {
        return Err(format!(
            "checkpoint {} has non-zero reserved header bytes 56..64",
            path.display()
        ));
    }
    if &raw[0..8] != CKPT_MAGIC {
        return Err(format!(
            "checkpoint {} invalid magic (expected CWCCHK01)",
            path.display()
        ));
    }
    let mut hr = BinReader::new(&raw[8..HEADER_LEN]);
    let hdr = CheckpointHeader {
        version: hr.u32()?,
        mode_tag: hr.u32()?,
        n: hr.u32()?,
        d: hr.u32()?,
        w: hr.u32()?,
        target_m: hr.u32()?,
        seed_hash: hr.u64()?,
        body_len: hr.u64()?,
        body_crc64: hr.u64()?,
    };
    if hdr.version < CKPT_MIN_VERSION || hdr.version > CKPT_VERSION {
        return Err(format!(
            "checkpoint {} unsupported version {} (expected {CKPT_MIN_VERSION}..={CKPT_VERSION})",
            path.display(),
            hdr.version
        ));
    }
    if hdr.mode_tag != expected_mode_tag {
        return Err(format!(
            "checkpoint {} mode_tag mismatch: file has {}, expected {expected_mode_tag}",
            path.display(),
            hdr.mode_tag
        ));
    }
    if hdr.n != expected_params.n
        || hdr.d != expected_params.d
        || hdr.w != expected_params.w
        || hdr.target_m as usize != expected_target_m
    {
        return Err(format!(
            "checkpoint {} parameter mismatch: file has A({},{},{}) M={}, expected A({},{},{}) M={expected_target_m}",
            path.display(),
            hdr.n,
            hdr.d,
            hdr.w,
            hdr.target_m,
            expected_params.n,
            expected_params.d,
            expected_params.w
        ));
    }
    if hdr.seed_hash != expected_seed_hash {
        return Err(format!(
            "checkpoint {} seed_hash mismatch: file has {:#018x}, expected {expected_seed_hash:#018x}",
            path.display(),
            hdr.seed_hash
        ));
    }
    let body = &raw[HEADER_LEN..];
    if body.len() as u64 != hdr.body_len {
        return Err(format!(
            "checkpoint {} body length mismatch: actual {} vs header {}",
            path.display(),
            body.len(),
            hdr.body_len
        ));
    }
    let actual_crc = crc64_ecma(body);
    if actual_crc != hdr.body_crc64 {
        return Err(format!(
            "checkpoint {} CRC-64 checksum mismatch (corrupted): actual {actual_crc:#018x} vs header {:#018x}",
            path.display(),
            hdr.body_crc64
        ));
    }
    Ok((hdr, body.to_vec()))
}

// =========================================================================
// Mode B Checkpoint
// =========================================================================

pub struct ModeBCheckpoint {
    pub n_islands: usize,
    pub target_m: usize,
    pub codes: Vec<u32>,
    pub best_codes: Vec<u32>,
    pub tabu_rings: Vec<u32>,
    pub word_tabus: Vec<u32>,
    pub meta: Vec<ModeBIslandMeta>,
    pub host_rng_state: u64,
    pub completed_snapped: Vec<u64>,
    pub seen_valid_hashes: Vec<u64>,
    pub saved_record_hashes: Vec<u64>,
    pub best_valid_code: Vec<u32>,
    pub best_valid_ooh: usize,
    pub best_valid_size: usize,
    pub best_snap_p1: CoherentSnapshot,
    pub best_snap_p2: CoherentSnapshot,
    pub elapsed_sec: f64,
    pub total_moves: u64,
    pub gpu_modeb_ms: f64,
    pub gpu_scan_ms: f64,
    pub snap_submitted: u64,
    pub snap_completed: u64,
    pub snap_overflows: u64,
    pub snap_too_large: u64,
    pub snap_regrows: u64,
    pub snap_timeouts: u64,
    pub snap_novel_hits: u64,
    pub snap_escape_hits: u64,
    pub snap_record_hits: u64,
    pub feedback_injections: u64,
    pub zero_e_record_hits: u64,
    pub total_duplicates_seen: u64,
    pub max_valid_drift: usize,
    pub max_valid_out_of_hull: usize,
    pub max_melted_base_drift: usize,
    /// v3: PAWS per-word weights (`n_islands * target_m`); empty when loaded from v2.
    pub word_wt: Vec<u8>,
    /// v3: PT ladder permutation, `n_ladders * pt_rungs` island ids (rung order); empty from v2.
    pub pt_ladders: Vec<u32>,
    /// v3: per-regime PT temperature scale factors; empty from v2.
    pub pt_scale: Vec<f64>,
    /// v3: even/odd PT exchange phase counter.
    pub pt_phase: u64,
}

impl ModeBCheckpoint {
    pub fn save_atomic(
        &self,
        path: &Path,
        params: CwcParams,
        seed_hash: u64,
    ) -> Result<(), String> {
        let mut w = BinWriter::with_capacity(
            (self.codes.len() + self.best_codes.len() + self.tabu_rings.len() + self.word_tabus.len())
                * 4
                + self.meta.len() * 80
                + 4096,
        );
        w.u64(self.n_islands as u64);
        w.u64(self.target_m as u64);
        w.vec_u32(&self.codes);
        w.vec_u32(&self.best_codes);
        w.vec_u32(&self.tabu_rings);
        w.vec_u32(&self.word_tabus);
        w.u64(self.meta.len() as u64);
        for m in &self.meta {
            w.island_meta(m);
        }
        w.u64(self.host_rng_state);
        w.vec_u64(&self.completed_snapped);
        w.vec_u64(&self.seen_valid_hashes);
        w.vec_u64(&self.saved_record_hashes);
        w.vec_u32(&self.best_valid_code);
        w.u64(self.best_valid_ooh as u64);
        w.u64(self.best_valid_size as u64);
        w.snapshot(&self.best_snap_p1);
        w.snapshot(&self.best_snap_p2);
        w.f64(self.elapsed_sec);
        w.u64(self.total_moves);
        w.f64(self.gpu_modeb_ms);
        w.f64(self.gpu_scan_ms);
        w.u64(self.snap_submitted);
        w.u64(self.snap_completed);
        w.u64(self.snap_overflows);
        w.u64(self.snap_too_large);
        w.u64(self.snap_regrows);
        w.u64(self.snap_timeouts);
        w.u64(self.snap_novel_hits);
        w.u64(self.snap_escape_hits);
        w.u64(self.snap_record_hits);
        w.u64(self.feedback_injections);
        w.u64(self.zero_e_record_hits);
        w.u64(self.total_duplicates_seen);
        w.u64(self.max_valid_drift as u64);
        w.u64(self.max_valid_out_of_hull as u64);
        w.u64(self.max_melted_base_drift as u64);
        w.vec_u8(&self.word_wt);
        w.vec_u32(&self.pt_ladders);
        w.vec_f64(&self.pt_scale);
        w.u64(self.pt_phase);
        write_atomic_framed(path, MODE_TAG_MODE_B, params, self.target_m, seed_hash, &w.buf)
    }

    pub fn load_verified(
        path: &Path,
        params: CwcParams,
        target_m: usize,
        seed_hash: u64,
    ) -> Result<Self, String> {
        let (hdr, body) =
            read_verified_framed(path, MODE_TAG_MODE_B, params, target_m, seed_hash)?;
        let mut r = BinReader::new(&body);
        let n_islands = r.u64()? as usize;
        let ck_target_m = r.u64()? as usize;
        if ck_target_m != target_m {
            return Err(format!("mode-b checkpoint target_m mismatch: {ck_target_m} vs {target_m}"));
        }
        let codes = r.vec_u32()?;
        let best_codes = r.vec_u32()?;
        let tabu_rings = r.vec_u32()?;
        let word_tabus = r.vec_u32()?;
        let meta_len = r.u64()? as usize;
        if codes.len() != n_islands * target_m
            || best_codes.len() != n_islands * target_m
            || word_tabus.len() != n_islands * target_m
            || tabu_rings.len() != n_islands * 64
            || meta_len != n_islands
        {
            return Err("mode-b checkpoint internal array dimension mismatch".into());
        }
        // L2: Validate restored Mode B words (exact bitmask, exact weight w, and distinct per island).
        let mask = params.word_mask();
        let mut seen = HashSet::with_capacity(target_m * 2);
        for isl in 0..n_islands {
            let off = isl * target_m;
            for (kind, slice) in [
                ("cur", &codes[off..off + target_m]),
                ("best", &best_codes[off..off + target_m]),
            ] {
                seen.clear();
                for &wd in slice {
                    if (wd & !mask) != 0 || wd.count_ones() != params.w {
                        return Err(format!(
                            "mode-b checkpoint corrupt {kind} word {wd:#x} in island {isl} (expected weight {} within n={})",
                            params.w, params.n
                        ));
                    }
                    if !seen.insert(wd) {
                        return Err(format!(
                            "mode-b checkpoint duplicate {kind} word {wd:#x} in island {isl}"
                        ));
                    }
                }
            }
        }
        let mut meta = Vec::with_capacity(meta_len);
        for _ in 0..meta_len {
            meta.push(r.island_meta()?);
        }
        let host_rng_state = r.u64()?;
        let completed_snapped = r.vec_u64()?;
        let seen_valid_hashes = r.vec_u64()?;
        let saved_record_hashes = r.vec_u64()?;
        let best_valid_code = r.vec_u32()?;
        let best_valid_ooh = r.u64()? as usize;
        let best_valid_size = r.u64()? as usize;
        let best_snap_p1 = r.snapshot()?;
        let best_snap_p2 = r.snapshot()?;
        let elapsed_sec = r.f64()?;
        let total_moves = r.u64()?;
        let gpu_modeb_ms = r.f64()?;
        let gpu_scan_ms = r.f64()?;
        let snap_submitted = r.u64()?;
        let snap_completed = r.u64()?;
        let snap_overflows = r.u64()?;
        let snap_too_large = r.u64()?;
        let snap_regrows = r.u64()?;
        let snap_timeouts = r.u64()?;
        let snap_novel_hits = r.u64()?;
        let snap_escape_hits = r.u64()?;
        let snap_record_hits = r.u64()?;
        let feedback_injections = r.u64()?;
        let zero_e_record_hits = r.u64()?;
        let total_duplicates_seen = r.u64()?;
        let max_valid_drift = r.u64()? as usize;
        let max_valid_out_of_hull = r.u64()? as usize;
        let max_melted_base_drift = r.u64()? as usize;
        let (word_wt, pt_ladders, pt_scale, pt_phase) = if hdr.version >= 3 {
            let wt = r.vec_u8()?;
            let lad = r.vec_u32()?;
            let sc = r.vec_f64()?;
            let ph = r.u64()?;
            if !wt.is_empty() && wt.len() != n_islands * target_m {
                return Err("mode-b checkpoint word_wt dimension mismatch".into());
            }
            if lad.iter().any(|&i| i as usize >= n_islands) {
                return Err("mode-b checkpoint PT ladder references an out-of-range island".into());
            }
            // Two layouts: four positive whole-ladder scales, or the `--pt-ladder pinned` state
            // [-2.0 tag, (ln_t0, log gaps...) x 4] whose ln_t0 may be negative but gaps are > 0.
            let pinned = sc.first() == Some(&-2.0) && sc.len() > 5 && (sc.len() - 1) % 4 == 0;
            let bad = if pinned {
                let per = (sc.len() - 1) / 4;
                sc[1..].iter().enumerate().any(|(i, x)| !x.is_finite() || (i % per != 0 && *x <= 0.0))
            } else {
                sc.iter().any(|x| !x.is_finite() || *x <= 0.0)
            };
            if bad {
                return Err("mode-b checkpoint has a non-positive PT scale".into());
            }
            (wt, lad, sc, ph)
        } else {
            (Vec::new(), Vec::new(), Vec::new(), 0)
        };
        r.ensure_eof()?;
        Ok(Self {
            n_islands,
            target_m,
            codes,
            best_codes,
            tabu_rings,
            word_tabus,
            meta,
            host_rng_state,
            completed_snapped,
            seen_valid_hashes,
            saved_record_hashes,
            best_valid_code,
            best_valid_ooh,
            best_valid_size,
            best_snap_p1,
            best_snap_p2,
            elapsed_sec,
            total_moves,
            gpu_modeb_ms,
            gpu_scan_ms,
            snap_submitted,
            snap_completed,
            snap_overflows,
            snap_too_large,
            snap_regrows,
            snap_timeouts,
            snap_novel_hits,
            snap_escape_hits,
            snap_record_hits,
            feedback_injections,
            zero_e_record_hits,
            total_duplicates_seen,
            max_valid_drift,
            max_valid_out_of_hull,
            max_melted_base_drift,
            word_wt,
            pt_ladders,
            pt_scale,
            pt_phase,
        })
    }
}

// =========================================================================
// Destroy & Repair (D&R) Checkpoint
// =========================================================================

#[derive(Clone, Debug)]
pub struct DrIslandCheckpoint {
    pub code: Vec<u32>,
    pub step: u64,
    pub core_stall: u64,
    pub dip_budget_left: u64,
    pub best_core_drift_seen: usize,
    pub pre_dip_ooh: usize,
}

pub struct DrCheckpoint {
    pub start_size: usize,
    /// N5: Persisted core_set reference so resumed runs use the exact same core_set.
    pub core_set: Vec<u32>,
    /// N5: Persisted reservoir refresh counter.
    pub holes_since_res_refresh: u64,
    pub islands: Vec<DrIslandCheckpoint>,
    pub visited: Vec<u64>,
    pub rattled_until: Vec<(u32, u64)>,
    pub global_step: u64,
    pub host_rng_state: u64,
    pub best_size: usize,
    pub best_code: Vec<u32>,
    pub best_drifted_code: Vec<u32>,
    pub best_drifted_key: (usize, u64, usize),
    pub elapsed_sec: f64,
    pub total_holes: u64,
    pub overflow_holes: u64,
    pub too_large_holes: u64,
    pub scan_regrows: u64,
    pub bbmc_timeouts: u64,
    pub novel_k_moves: u64,
    pub escape_accepts: u64,
    pub escape_rejects_in_hull: u64,
    pub rejected_cycle_moves: u64,
    pub upgrades: u64,
    pub dip_entries: u64,
    pub dip_recoveries: u64,
    pub max_seed_drift: usize,
    pub max_core_drift_valid: usize,
    pub max_core_drift_any: usize,
    pub max_out_of_hull_valid: usize,
    pub max_out_of_hull_any: usize,
    pub gpu_busy_ms: f64,
}

impl DrCheckpoint {
    pub fn save_atomic(
        &self,
        path: &Path,
        params: CwcParams,
        seed_hash: u64,
    ) -> Result<(), String> {
        let mut w = BinWriter::with_capacity(65_536);
        w.u64(self.start_size as u64);
        w.vec_u32(&self.core_set);
        w.u64(self.holes_since_res_refresh);
        w.u64(self.islands.len() as u64);
        for isl in &self.islands {
            w.vec_u32(&isl.code);
            w.u64(isl.step);
            w.u64(isl.core_stall);
            w.u64(isl.dip_budget_left);
            w.u64(isl.best_core_drift_seen as u64);
            w.u64(isl.pre_dip_ooh as u64);
        }
        w.vec_u64(&self.visited);
        w.u64(self.rattled_until.len() as u64);
        for &(word, exp) in &self.rattled_until {
            w.u32(word);
            w.u64(exp);
        }
        w.u64(self.global_step);
        w.u64(self.host_rng_state);
        w.u64(self.best_size as u64);
        w.vec_u32(&self.best_code);
        w.vec_u32(&self.best_drifted_code);
        w.u64(self.best_drifted_key.0 as u64);
        w.u64(self.best_drifted_key.1);
        w.u64(self.best_drifted_key.2 as u64);
        w.f64(self.elapsed_sec);
        w.u64(self.total_holes);
        w.u64(self.overflow_holes);
        w.u64(self.too_large_holes);
        w.u64(self.scan_regrows);
        w.u64(self.bbmc_timeouts);
        w.u64(self.novel_k_moves);
        w.u64(self.escape_accepts);
        w.u64(self.escape_rejects_in_hull);
        w.u64(self.rejected_cycle_moves);
        w.u64(self.upgrades);
        w.u64(self.dip_entries);
        w.u64(self.dip_recoveries);
        w.u64(self.max_seed_drift as u64);
        w.u64(self.max_core_drift_valid as u64);
        w.u64(self.max_core_drift_any as u64);
        w.u64(self.max_out_of_hull_valid as u64);
        w.u64(self.max_out_of_hull_any as u64);
        w.f64(self.gpu_busy_ms);
        write_atomic_framed(path, MODE_TAG_DR, params, self.start_size, seed_hash, &w.buf)
    }

    pub fn load_verified(
        path: &Path,
        params: CwcParams,
        start_size: usize,
        seed_hash: u64,
    ) -> Result<Self, String> {
        let (_hdr, body) =
            read_verified_framed(path, MODE_TAG_DR, params, start_size, seed_hash)?;
        let mut r = BinReader::new(&body);
        let ck_start = r.u64()? as usize;
        let core_set = r.vec_u32()?;
        let holes_since_res_refresh = r.u64()?;
        let n_isl = r.u64()? as usize;
        let mut islands = Vec::with_capacity(n_isl);
        for _ in 0..n_isl {
            islands.push(DrIslandCheckpoint {
                code: r.vec_u32()?,
                step: r.u64()?,
                core_stall: r.u64()?,
                dip_budget_left: r.u64()?,
                best_core_drift_seen: r.u64()? as usize,
                pre_dip_ooh: r.u64()? as usize,
            });
        }
        let visited = r.vec_u64()?;
        let n_rat = r.u64()? as usize;
        let mut rattled_until = Vec::with_capacity(n_rat);
        for _ in 0..n_rat {
            let wd = r.u32()?;
            let exp = r.u64()?;
            rattled_until.push((wd, exp));
        }
        let global_step = r.u64()?;
        let host_rng_state = r.u64()?;
        let best_size = r.u64()? as usize;
        let best_code = r.vec_u32()?;
        let best_drifted_code = r.vec_u32()?;
        let best_drifted_key = (r.u64()? as usize, r.u64()?, r.u64()? as usize);
        let elapsed_sec = r.f64()?;
        let total_holes = r.u64()?;
        let overflow_holes = r.u64()?;
        let too_large_holes = r.u64()?;
        let scan_regrows = r.u64()?;
        let bbmc_timeouts = r.u64()?;
        let novel_k_moves = r.u64()?;
        let escape_accepts = r.u64()?;
        let escape_rejects_in_hull = r.u64()?;
        let rejected_cycle_moves = r.u64()?;
        let upgrades = r.u64()?;
        let dip_entries = r.u64()?;
        let dip_recoveries = r.u64()?;
        let max_seed_drift = r.u64()? as usize;
        let max_core_drift_valid = r.u64()? as usize;
        let max_core_drift_any = r.u64()? as usize;
        let max_out_of_hull_valid = r.u64()? as usize;
        let max_out_of_hull_any = r.u64()? as usize;
        let gpu_busy_ms = r.f64()?;
        r.ensure_eof()?;
        Ok(Self {
            start_size: ck_start,
            core_set,
            holes_since_res_refresh,
            islands,
            visited,
            rattled_until,
            global_step,
            host_rng_state,
            best_size,
            best_code,
            best_drifted_code,
            best_drifted_key,
            elapsed_sec,
            total_holes,
            overflow_holes,
            too_large_holes,
            scan_regrows,
            bbmc_timeouts,
            novel_k_moves,
            escape_accepts,
            escape_rejects_in_hull,
            rejected_cycle_moves,
            upgrades,
            dip_entries,
            dip_recoveries,
            max_seed_drift,
            max_core_drift_valid,
            max_core_drift_any,
            max_out_of_hull_valid,
            max_out_of_hull_any,
            gpu_busy_ms,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checkpoint_roundtrip_corruption_and_param_rejection() {
        let p = CwcParams::new(32, 12, 15).unwrap();
        let seed_hash = 0xDEAD_BEEF_1234_5678u64;
        let tmp = std::env::temp_dir().join("cwc_ckpt_unit_test.bin");
        let ck = DrCheckpoint {
            start_size: 4,
            core_set: vec![0x7FFF, 0x0F0F_0F0F],
            holes_since_res_refresh: 77,
            islands: vec![DrIslandCheckpoint {
                code: vec![0x7FFF, 0xFFFF_0000 >> 1, 0x0F0F_0F0F, 0x3333_3333],
                step: 17,
                core_stall: 5,
                dip_budget_left: 0,
                best_core_drift_seen: 2,
                pre_dip_ooh: 1,
            }],
            visited: vec![111, 222, 333],
            rattled_until: vec![(0x7FFF, 99)],
            global_step: 42,
            host_rng_state: 0x1234_5678_9ABC_DEF0,
            best_size: 4,
            best_code: vec![1, 2, 3, 4],
            best_drifted_code: vec![1, 2, 3, 4],
            best_drifted_key: (1, 63, 18),
            elapsed_sec: 12.5,
            total_holes: 500,
            overflow_holes: 0,
            too_large_holes: 4,
            scan_regrows: 1,
            bbmc_timeouts: 3,
            novel_k_moves: 100,
            escape_accepts: 4,
            escape_rejects_in_hull: 10,
            rejected_cycle_moves: 7,
            upgrades: 0,
            dip_entries: 2,
            dip_recoveries: 1,
            max_seed_drift: 19,
            max_core_drift_valid: 18,
            max_core_drift_any: 25,
            max_out_of_hull_valid: 1,
            max_out_of_hull_any: 3,
            gpu_busy_ms: 450.25,
        };
        ck.save_atomic(&tmp, p, seed_hash).unwrap();
        // Verify atomic save leaves no stray .tmp file
        assert!(!Path::new(&format!("{}.tmp", tmp.display())).exists());

        // Exact reload succeeds
        let loaded = DrCheckpoint::load_verified(&tmp, p, 4, seed_hash).unwrap();
        assert_eq!(loaded.total_holes, 500);
        assert_eq!(loaded.too_large_holes, 4);
        assert_eq!(loaded.core_set, vec![0x7FFF, 0x0F0F_0F0F]);
        assert_eq!(loaded.holes_since_res_refresh, 77);
        assert_eq!(loaded.islands[0].pre_dip_ooh, 1);
        assert_eq!(loaded.host_rng_state, 0x1234_5678_9ABC_DEF0);
        assert_eq!(loaded.best_drifted_key, (1, 63, 18));
        assert_eq!(loaded.rattled_until, vec![(0x7FFF, 99)]);

        // Wrong params rejected
        let p_bad = CwcParams::new(32, 12, 13).unwrap();
        assert!(DrCheckpoint::load_verified(&tmp, p_bad, 4, seed_hash).is_err());
        // Wrong seed_hash rejected
        assert!(DrCheckpoint::load_verified(&tmp, p, 4, seed_hash ^ 1).is_err());
        // Wrong mode_tag rejected
        assert!(ModeBCheckpoint::load_verified(&tmp, p, 4, seed_hash).is_err());

        // Single-bit corruption in body rejected by CRC-64!
        let mut bytes = fs::read(&tmp).unwrap();
        let last = bytes.len() - 1;
        bytes[last] ^= 0x01;
        fs::write(&tmp, &bytes).unwrap();
        let err = DrCheckpoint::load_verified(&tmp, p, 4, seed_hash).err().unwrap();
        assert!(err.contains("CRC-64"), "unexpected error: {err}");

        let _ = fs::remove_file(&tmp);
    }
}
