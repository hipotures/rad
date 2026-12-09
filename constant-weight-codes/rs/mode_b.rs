//! Safe Rust wrapper for CUDA Mode B (Soft-Penalty Single Bit-Swap Tabu / Annealed Gibbs)
//! with Phase-2.5 hardening:
//!   - H1: Duplicate-word ban in GPU Step B + host duplicate assertions
//!   - H2/M2: Genuine novel Snap-Back accounting, island feedback injection, coherent best snapshots,
//!            and post-completion snapped-hash recording
//!   - H3: Exact GF(2) affine-hull escape metrics (out_of_hull, non_mod4_pairs, dist_hist)
//!   - H4: Dynamic scan_cap regrowth on overflow + explicit validity check
//!   - H5: Genuinely melted populations only (no frozen seed+1 cohort)
//!   - P2: Pipelined CPU BBMC Snap-Back worker pool so RTX 4090 stays ~90%+ busy
//!   - P3: O(1) bitmask tabu lookup in GPU Step B
//!   - M1: Independent CPU Step-B per-swap delta / duplicate-ban / tabu parity verification

use crate::checkpoint::ModeBCheckpoint;
use crate::code::{
    AffineHullF2, CodeStructureStats, CwcParams, Rng, analyze_structure, canonical_code_hash,
    dist_hist_json, save_canonical_hex, seed_drift, verify_code,
};
use crate::dr::{percentile_f64, percentile_u32};
use crate::gpu::GpuScanner;
use crate::maxclique::solve_snap_back_budgeted;
use crate::ml_ctrl::{CwcMlController, HoleObservation, N_ML_FEATURES, refit_report_jsonl};
use crate::neighbor::{augment_to_target_best, greedy_pack_from_scratch};
use crate::telemetry::{
    HeartbeatTimer, RunEndSummary, RunMeta, RunTelemetryWriter, emit_end_summary,
    emit_hull_escape, emit_new_best_e, emit_new_record, emit_stderr_line, fmt_budget, fmt_commas,
    stop_flag, stop_requested, utc_now_iso_and_epoch,
};
use std::collections::{HashMap, HashSet};
use std::ffi::{CStr, c_char, c_void};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct ModeBIslandMeta {
    pub rng_state: u64,
    pub step: u32,
    pub cur_strict_e: u32,
    pub cur_conf_words: u32,
    pub best_strict_e: u32,
    pub best_conf_words: u32,
    pub stall: u32,
    pub reheat_left: u32,
    pub ring_pos: u32,
    pub temp_base: f32,
    pub temp_reheat: f32,
    pub tabu_len: u32,
    pub word_tenure: u32,
    pub stall_limit: u32,
    pub reheat_steps: u32,
    pub core_pct: u32,
    pub strict_pow: u32,
    pub margin_w: u32,
    pub initialized: u32,
    /// M-1: exact total soft energy actually sampled by the move kernel (strict x16 + margin per
    /// kissing pair when the margin is on; equals `cur_strict_e` otherwise). Not serialized:
    /// the GPU recomputes it whenever `initialized != 1`.
    pub cur_soft_e: u32,
    pub pad0: u32,
}

// Permanent FFI layout assertion matching static_assert(sizeof(ModeBIslandMeta) == 88) in mode_b.cu.
const _: () = assert!(std::mem::size_of::<ModeBIslandMeta>() == 88);

#[cfg(feature = "gpu")]
unsafe extern "C" {
    fn cwc_modeb_last_error() -> *const c_char;
    fn cwc_modeb_create(
        n: i32,
        w: i32,
        max_ov: i32,
        m: i32,
        n_islands: i32,
        init_codes: *const u32,
        init_meta: *const ModeBIslandMeta,
        out_handle: *mut *mut c_void,
    ) -> i32;
    fn cwc_modeb_step_async(handle: *mut c_void, n_steps: i32) -> i32;
    fn cwc_modeb_set_block_threads(handle: *mut c_void, block_threads: i32) -> i32;
    fn cwc_modeb_step_wait(
        handle: *mut c_void,
        host_meta_out: *mut ModeBIslandMeta,
        any_zero_out: *mut u32,
        kernel_ms_out: *mut f32,
    ) -> i32;
    fn cwc_modeb_get_island(
        handle: *mut c_void,
        island_idx: i32,
        best_flag: i32,
        host_code_out: *mut u32,
        host_conf_e_out: *mut u32,
        host_conf_deg_out: *mut u16,
    ) -> i32;
    fn cwc_modeb_set_island(
        handle: *mut c_void,
        island_idx: i32,
        host_code: *const u32,
        host_meta: *const ModeBIslandMeta,
    ) -> i32;
    fn cwc_modeb_update_meta(handle: *mut c_void, host_meta: *const ModeBIslandMeta) -> i32;
    fn cwc_modeb_dump_state(
        handle: *mut c_void,
        host_codes_out: *mut u32,
        host_best_codes_out: *mut u32,
        host_tabu_rings_out: *mut u32,
        host_word_tabus_out: *mut u32,
        host_meta_out: *mut ModeBIslandMeta,
    ) -> i32;
    fn cwc_modeb_restore_state(
        handle: *mut c_void,
        host_codes: *const u32,
        host_best_codes: *const u32,
        host_tabu_rings: *const u32,
        host_word_tabus: *const u32,
        host_meta: *const ModeBIslandMeta,
    ) -> i32;
    fn cwc_modeb_eval_step_b(
        n: i32,
        w: i32,
        max_ov: i32,
        m: i32,
        u: i32,
        strict_pow: u32,
        margin_w: u32,
        host_code: *const u32,
        host_tabu_ring: *const u32,
        ring_pos: u32,
        tabu_len: u32,
        host_dsoft: *mut i32,
        host_dstrict: *mut i32,
        host_is_dup: *mut u8,
        host_is_tabu: *mut u8,
    ) -> i32;
    fn cwc_modeb_get_word_wt(handle: *mut c_void, host_out: *mut u8) -> i32;
    fn cwc_modeb_set_word_wt(handle: *mut c_void, host_in: *const u8) -> i32;
    fn cwc_modeb_destroy(handle: *mut c_void);
}

#[cfg(feature = "gpu")]
fn last_err() -> String {
    unsafe { CStr::from_ptr(cwc_modeb_last_error()) }
        .to_string_lossy()
        .into_owned()
}

#[cfg(feature = "gpu")]
pub struct ModeBGpu {
    h: *mut c_void,
    pub params: CwcParams,
    pub m: usize,
    pub n_islands: usize,
}

#[cfg(feature = "gpu")]
impl ModeBGpu {
    pub fn new(
        params: CwcParams,
        m: usize,
        init_codes: &[u32],
        init_meta: &[ModeBIslandMeta],
    ) -> Result<Self, String> {
        let n_islands = init_meta.len();
        if init_codes.len() != n_islands * m {
            return Err(format!(
                "init_codes len {} != n_islands({n_islands}) * m({m})",
                init_codes.len()
            ));
        }
        let mut h = std::ptr::null_mut();
        let rc = unsafe {
            cwc_modeb_create(
                params.n as i32,
                params.w as i32,
                params.max_overlap() as i32,
                m as i32,
                n_islands as i32,
                init_codes.as_ptr(),
                init_meta.as_ptr(),
                &mut h,
            )
        };
        if rc != 0 {
            return Err(last_err());
        }
        Ok(Self {
            h,
            params,
            m,
            n_islands,
        })
    }

    /// B5: select the 128- or 256-thread main-kernel instantiation (bit-identical trajectories).
    pub fn set_block_threads(&self, block_threads: u32) -> Result<(), String> {
        let rc = unsafe { cwc_modeb_set_block_threads(self.h, block_threads as i32) };
        if rc != 0 {
            return Err(last_err());
        }
        Ok(())
    }

    pub fn step(&self, n_steps: usize) -> Result<(Vec<ModeBIslandMeta>, u32, f32), String> {
        self.step_async(n_steps)?;
        self.step_wait()
    }

    pub fn step_async(&self, n_steps: usize) -> Result<(), String> {
        let rc = unsafe { cwc_modeb_step_async(self.h, n_steps as i32) };
        if rc != 0 {
            return Err(last_err());
        }
        Ok(())
    }

    pub fn step_wait(&self) -> Result<(Vec<ModeBIslandMeta>, u32, f32), String> {
        let mut meta = vec![
            ModeBIslandMeta {
                rng_state: 0,
                step: 0,
                cur_strict_e: 0,
                cur_conf_words: 0,
                best_strict_e: 0,
                best_conf_words: 0,
                stall: 0,
                reheat_left: 0,
                ring_pos: 0,
                temp_base: 0.0,
                temp_reheat: 0.0,
                tabu_len: 0,
                word_tenure: 0,
                stall_limit: 0,
                reheat_steps: 0,
                core_pct: 0,
                strict_pow: 1,
                margin_w: 0,
                initialized: 0,
                cur_soft_e: 0,
                pad0: 0,
            };
            self.n_islands
        ];
        let mut any_zero = 0u32;
        let mut kernel_ms = 0f32;
        let rc = unsafe {
            cwc_modeb_step_wait(
                self.h,
                meta.as_mut_ptr(),
                &mut any_zero,
                &mut kernel_ms,
            )
        };
        if rc != 0 {
            return Err(last_err());
        }
        Ok((meta, any_zero, kernel_ms))
    }

    pub fn get_island_full(
        &self,
        isl: usize,
        best: bool,
    ) -> Result<(Vec<u32>, Vec<u32>, Vec<u16>), String> {
        let mut code = vec![0u32; self.m];
        let mut ce = vec![0u32; self.m];
        let mut cd = vec![0u16; self.m];
        let rc = unsafe {
            cwc_modeb_get_island(
                self.h,
                isl as i32,
                if best { 1 } else { 0 },
                code.as_mut_ptr(),
                ce.as_mut_ptr(),
                cd.as_mut_ptr(),
            )
        };
        if rc != 0 {
            return Err(last_err());
        }
        Ok((code, ce, cd))
    }

    pub fn get_island_code(&self, isl: usize, best: bool) -> Result<Vec<u32>, String> {
        let mut code = vec![0u32; self.m];
        let rc = unsafe {
            cwc_modeb_get_island(
                self.h,
                isl as i32,
                if best { 1 } else { 0 },
                code.as_mut_ptr(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        };
        if rc != 0 {
            return Err(last_err());
        }
        Ok(code)
    }

    pub fn set_island(&self, isl: usize, code: &[u32], meta: &ModeBIslandMeta) -> Result<(), String> {
        let rc = unsafe { cwc_modeb_set_island(self.h, isl as i32, code.as_ptr(), meta) };
        if rc != 0 {
            return Err(last_err());
        }
        Ok(())
    }

    pub fn update_meta(&self, meta: &[ModeBIslandMeta]) -> Result<(), String> {
        if meta.len() != self.n_islands {
            return Err(format!(
                "update_meta len {} != n_islands {}",
                meta.len(),
                self.n_islands
            ));
        }
        let rc = unsafe { cwc_modeb_update_meta(self.h, meta.as_ptr()) };
        if rc != 0 {
            return Err(last_err());
        }
        Ok(())
    }

    pub fn dump_state(
        &self,
    ) -> Result<(Vec<u32>, Vec<u32>, Vec<u32>, Vec<u32>, Vec<ModeBIslandMeta>), String> {
        let tot = self.n_islands * self.m;
        let mut codes = vec![0u32; tot];
        let mut best_codes = vec![0u32; tot];
        let mut tabu_rings = vec![0u32; self.n_islands * 64];
        let mut word_tabus = vec![0u32; tot];
        let mut meta = vec![
            ModeBIslandMeta {
                rng_state: 0,
                step: 0,
                cur_strict_e: 0,
                cur_conf_words: 0,
                best_strict_e: 0,
                best_conf_words: 0,
                stall: 0,
                reheat_left: 0,
                ring_pos: 0,
                temp_base: 0.0,
                temp_reheat: 0.0,
                tabu_len: 0,
                word_tenure: 0,
                stall_limit: 0,
                reheat_steps: 0,
                core_pct: 0,
                strict_pow: 1,
                margin_w: 0,
                initialized: 0,
                cur_soft_e: 0,
                pad0: 0,
            };
            self.n_islands
        ];
        let rc = unsafe {
            cwc_modeb_dump_state(
                self.h,
                codes.as_mut_ptr(),
                best_codes.as_mut_ptr(),
                tabu_rings.as_mut_ptr(),
                word_tabus.as_mut_ptr(),
                meta.as_mut_ptr(),
            )
        };
        if rc != 0 {
            return Err(last_err());
        }
        Ok((codes, best_codes, tabu_rings, word_tabus, meta))
    }

    pub fn restore_state(
        &self,
        codes: &[u32],
        best_codes: &[u32],
        tabu_rings: &[u32],
        word_tabus: &[u32],
        meta: &[ModeBIslandMeta],
    ) -> Result<(), String> {
        let tot = self.n_islands * self.m;
        if codes.len() != tot
            || best_codes.len() != tot
            || word_tabus.len() != tot
            || tabu_rings.len() != self.n_islands * 64
            || meta.len() != self.n_islands
        {
            return Err("restore_state buffer length mismatch".into());
        }
        // Set initialized = 2 so the GPU rebuilds exact s_conf_e/s_conf_deg while preserving
        // all restored codes, best_codes, tabu_rings, word_tabus, rng_state, step, stall, reheat.
        let mut meta_resume = meta.to_vec();
        for mi in &mut meta_resume {
            if mi.initialized != 0 {
                mi.initialized = 2;
            }
        }
        let rc = unsafe {
            cwc_modeb_restore_state(
                self.h,
                codes.as_ptr(),
                best_codes.as_ptr(),
                tabu_rings.as_ptr(),
                word_tabus.as_ptr(),
                meta_resume.as_ptr(),
            )
        };
        if rc != 0 {
            return Err(last_err());
        }
        Ok(())
    }

    /// PAWS per-word weights of every island (`n_islands * m` bytes).
    pub fn dump_word_wt(&self) -> Result<Vec<u8>, String> {
        let mut out = vec![1u8; self.n_islands * self.m];
        let rc = unsafe { cwc_modeb_get_word_wt(self.h, out.as_mut_ptr()) };
        if rc != 0 {
            return Err(last_err());
        }
        Ok(out)
    }

    /// Restore PAWS per-word weights (must precede the first step after `restore_state`).
    pub fn restore_word_wt(&self, wt: &[u8]) -> Result<(), String> {
        if wt.len() != self.n_islands * self.m {
            return Err("restore_word_wt buffer length mismatch".into());
        }
        let rc = unsafe { cwc_modeb_set_word_wt(self.h, wt.as_ptr()) };
        if rc != 0 {
            return Err(last_err());
        }
        Ok(())
    }
}

#[cfg(feature = "gpu")]
impl Drop for ModeBGpu {
    fn drop(&mut self) {
        unsafe { cwc_modeb_destroy(self.h) }
    }
}

/// Host-side duplicate assertion (H1 guard).
pub fn assert_no_duplicates(words: &[u32], ctx: &str) -> Result<(), String> {
    let mut seen = HashSet::with_capacity(words.len());
    for (i, &w) in words.iter().enumerate() {
        if !seen.insert(w) {
            return Err(format!("H1 DUPLICATE VIOLATION in {ctx}: word[{i}]={w:#x} duplicated"));
        }
    }
    Ok(())
}

/// Full O(M^2) CPU reference energy computation for zero-trust parity verification.
pub fn cpu_recompute_energy(
    p: CwcParams,
    words: &[u32],
    strict_pow: u32,
) -> (u32, u32, Vec<u32>, Vec<u16>) {
    let m = words.len();
    let max_ov = p.max_overlap();
    let mut conf_e = vec![0u32; m];
    let mut conf_deg = vec![0u16; m];
    let mut tot_e = 0u32;
    for i in 0..m {
        let xi = words[i];
        assert_eq!(xi.count_ones(), p.w, "word {i} weight mismatch");
        assert_eq!(xi & !p.word_mask(), 0, "word {i} out of n-bit mask");
        for j in (i + 1)..m {
            let ov = (xi & words[j]).count_ones();
            if ov > max_ov {
                let ex = ov - max_ov;
                let pen = if strict_pow == 2 { ex * ex } else { ex };
                tot_e += pen;
                conf_e[i] += pen;
                conf_e[j] += pen;
                conf_deg[i] += 1;
                conf_deg[j] += 1;
            }
        }
    }
    let num_cw = conf_deg.iter().filter(|&&d| d > 0).count() as u32;
    (tot_e, num_cw, conf_e, conf_deg)
}

/// Exact total soft energy as sampled by the GPU move kernel (M-1): sum over pairs of
/// `strict_pen(ov) * (16 if margin else 1) + margin * [ov == max_ov]`, margin = low 16 bits.
pub fn cpu_soft_energy(p: CwcParams, words: &[u32], strict_pow: u32, margin_w: u32) -> u32 {
    let max_ov = p.max_overlap();
    let margin = margin_w & 0xFFFF;
    let scale = if margin > 0 { 16 } else { 1 };
    let mut tot = 0u32;
    for i in 0..words.len() {
        for j in (i + 1)..words.len() {
            let ov = (words[i] & words[j]).count_ones();
            if ov > max_ov {
                let ex = ov - max_ov;
                tot += scale * if strict_pow == 2 { ex * ex } else { ex };
            } else if ov == max_ov {
                tot += margin;
            }
        }
    }
    tot
}

/// Generate a random constant-weight word of weight `p.w` within `p.n` bits.
pub fn random_cw_word(p: CwcParams, rng: &mut Rng) -> u32 {
    let mut bits: Vec<u32> = (0..p.n).collect();
    rng.shuffle(&mut bits);
    let mut x = 0u32;
    for &b in bits.iter().take(p.w as usize) {
        x |= 1u32 << b;
    }
    x
}

/// Perform `k_swaps` random single bit-swaps on word `x` (preserving exact weight `p.w`).
pub fn random_bit_swaps(mut x: u32, p: CwcParams, k_swaps: usize, rng: &mut Rng) -> u32 {
    let mut ones = Vec::with_capacity(p.w as usize);
    let mut zeros = Vec::with_capacity((p.n - p.w) as usize);
    for _ in 0..k_swaps {
        ones.clear();
        zeros.clear();
        for bit in 0..p.n {
            if ((x >> bit) & 1) != 0 {
                ones.push(bit);
            } else {
                zeros.push(bit);
            }
        }
        let b1 = ones[rng.below(ones.len())];
        let b0 = zeros[rng.below(zeros.len())];
        x ^= (1u32 << b1) ^ (1u32 << b0);
    }
    x
}

/// Ensure an initial Mode B island has exact length `target_m` with strictly distinct words (H1).
fn ensure_distinct_cw_set(p: CwcParams, words: &mut Vec<u32>, target_m: usize, rng: &mut Rng) {
    let mut seen: HashSet<u32> = HashSet::with_capacity(target_m * 2);
    let mut out = Vec::with_capacity(target_m);
    for &w in words.iter() {
        if out.len() >= target_m {
            break;
        }
        if seen.insert(w) {
            out.push(w);
        }
    }
    while out.len() < target_m {
        let x = random_cw_word(p, rng);
        if seen.insert(x) {
            out.push(x);
        }
    }
    *words = out;
}

/// Greedy minimum conflict-vertex cover: iteratively removes the highest-conflict word
/// until 0 conflicts remain. Asserts zero duplicates first (H1).
pub fn strip_conflict_vertex_cover(
    p: CwcParams,
    words: &[u32],
    rng: &mut Rng,
) -> Result<(Vec<u32>, Vec<u32>), String> {
    assert_no_duplicates(words, "strip_conflict_vertex_cover")?;
    let m = words.len();
    let max_ov = p.max_overlap();
    let mut keep = vec![true; m];
    let mut adj: Vec<Vec<usize>> = vec![Vec::new(); m];
    let mut deg = vec![0usize; m];
    for i in 0..m {
        let xi = words[i];
        for j in (i + 1)..m {
            if (xi & words[j]).count_ones() > max_ov {
                adj[i].push(j);
                adj[j].push(i);
                deg[i] += 1;
                deg[j] += 1;
            }
        }
    }
    let mut stripped = Vec::new();
    loop {
        let mut worst_deg = 0usize;
        let mut worst_idx = usize::MAX;
        let mut ties = 0usize;
        for i in 0..m {
            if keep[i] && deg[i] > 0 {
                if deg[i] > worst_deg {
                    worst_deg = deg[i];
                    worst_idx = i;
                    ties = 1;
                } else if deg[i] == worst_deg {
                    ties += 1;
                    if rng.below(ties) == 0 {
                        worst_idx = i;
                    }
                }
            }
        }
        if worst_idx == usize::MAX {
            break;
        }
        keep[worst_idx] = false;
        stripped.push(words[worst_idx]);
        deg[worst_idx] = 0;
        for &nb in &adj[worst_idx] {
            if keep[nb] {
                deg[nb] -= 1;
            }
        }
    }
    let valid_base: Vec<u32> = (0..m).filter(|&i| keep[i]).map(|i| words[i]).collect();
    Ok((valid_base, stripped))
}

/// Independent CPU reference for Step B per-swap (delta_soft, delta_strict, is_dup, is_tabu) (M1).
#[cfg(feature = "gpu")]
fn verify_step_b_exact(p: CwcParams, code: &[u32], u: usize, strict_pow: u32, margin_w: u32) -> Result<(), String> {
    let m = code.len();
    let max_ov = p.max_overlap();
    let xu = code[u];
    let mut ones = Vec::new();
    let mut zeros = Vec::new();
    for bit in 0..p.n {
        if ((xu >> bit) & 1) != 0 {
            ones.push(bit);
        } else {
            zeros.push(bit);
        }
    }
    let n_swaps = ones.len() * zeros.len();
    // Build a realistic tabu ring with multiple entries on word `u` and other words.
    let mut ring = [0xFFFF_FFFFu32; 64];
    let ring_pos = 137u32;
    let tabu_len = 25u32;
    for t in 0..40u32 {
        let slot = (ring_pos.wrapping_sub(1 + t) & 63) as usize;
        let w_idx = if t % 4 == 0 { u as u32 } else { ((u + 1 + t as usize) % m) as u32 };
        // A prior move dropped `pb1` (so pb1 is currently in `zeros`) and added `pb0` (currently in `ones`).
        let pb1 = zeros[(t as usize) % zeros.len()];
        let pb0 = ones[(t as usize * 3) % ones.len()];
        ring[slot] = (w_idx << 16) | (pb1 << 8) | pb0;
    }

    let mut gpu_dsoft = vec![0i32; n_swaps];
    let mut gpu_dstrict = vec![0i32; n_swaps];
    let mut gpu_dup = vec![0u8; n_swaps];
    let mut gpu_tabu = vec![0u8; n_swaps];
    let rc = unsafe {
        cwc_modeb_eval_step_b(
            p.n as i32,
            p.w as i32,
            max_ov as i32,
            m as i32,
            u as i32,
            strict_pow,
            margin_w,
            code.as_ptr(),
            ring.as_ptr(),
            ring_pos,
            tabu_len,
            gpu_dsoft.as_mut_ptr(),
            gpu_dstrict.as_mut_ptr(),
            gpu_dup.as_mut_ptr(),
            gpu_tabu.as_mut_ptr(),
        )
    };
    if rc != 0 {
        return Err(last_err());
    }

    let pen_strict = |ov: u32| -> i32 {
        if ov > max_ov {
            let ex = (ov - max_ov) as i32;
            if strict_pow == 2 { ex * ex } else { ex }
        } else {
            0
        }
    };
    let pen_soft = |ov: u32| -> i32 {
        let scale = if margin_w > 0 { 16 } else { 1 };
        let mut s = pen_strict(ov) * scale;
        if ov == max_ov {
            s += margin_w as i32;
        }
        s
    };

    let mut dup_hits = 0usize;
    let mut tabu_hits = 0usize;
    for (tid, (&b1, &b0)) in ones
        .iter()
        .flat_map(|b1| zeros.iter().map(move |b0| (b1, b0)))
        .enumerate()
    {
        let x_new = xu ^ (1u32 << b1) ^ (1u32 << b0);
        let mut ref_dsoft = 0i32;
        let mut ref_dstrict = 0i32;
        let mut ref_dup = 0u8;
        for (j, &xj) in code.iter().enumerate() {
            if j == u {
                continue;
            }
            let o_old = (xu & xj).count_ones();
            let o_new = (x_new & xj).count_ones();
            if x_new == xj {
                ref_dup = 1;
            }
            ref_dsoft += pen_soft(o_new) - pen_soft(o_old);
            ref_dstrict += pen_strict(o_new) - pen_strict(o_old);
        }
        let mut ref_tabu = 0u8;
        for t in 0..tabu_len {
            let entry = ring[(ring_pos.wrapping_sub(1 + t) & 63) as usize];
            if (entry >> 16) == (u as u32) {
                let pb1 = (entry >> 8) & 0xFF;
                let pb0 = entry & 0xFF;
                if b0 == pb1 || b1 == pb0 {
                    ref_tabu = 1;
                    break;
                }
            }
        }
        if ref_dup != 0 {
            dup_hits += 1;
        }
        if ref_tabu != 0 {
            tabu_hits += 1;
        }
        if gpu_dsoft[tid] != ref_dsoft
            || gpu_dstrict[tid] != ref_dstrict
            || gpu_dup[tid] != ref_dup
            || gpu_tabu[tid] != ref_tabu
        {
            return Err(format!(
                "STEP-B PARITY MISMATCH A({},{},{}) u={u} pow={strict_pow} margin={margin_w} swap={tid}(b1={b1},b0={b0}): gpu=({},{},{},{}) vs cpu=({},{},{},{})",
                p.n, p.d, p.w,
                gpu_dsoft[tid], gpu_dstrict[tid], gpu_dup[tid], gpu_tabu[tid],
                ref_dsoft, ref_dstrict, ref_dup, ref_tabu
            ));
        }
    }
    assert!(dup_hits > 0, "Step-B test fixture must trigger at least one duplicate-ban swap");
    assert!(tabu_hits > 0, "Step-B test fixture must trigger at least one bitmask-tabu swap");
    Ok(())
}

/// Zero-trust parity verification for GPU Mode B:
///   1. Step-B per-swap exact delta_soft, delta_strict, H1 duplicate-ban, and P3 bitmask tabu
///   2. Step-C full O(M^2) incremental energy + zero-duplicate guarantee over 3,000 steps x 32 islands
#[cfg(not(feature = "gpu"))]
pub fn run_mode_b_parity(_p: CwcParams, _seed_code: &[u32]) -> Result<(), String> {
    Err("cwc was built without the `gpu` feature; rebuild with default features (CUDA) for this command".to_string())
}

#[cfg(feature = "gpu")]
pub fn run_mode_b_parity(p: CwcParams, seed_code: &[u32]) -> Result<(), String> {
    let m = seed_code.len() + 1;
    let n_islands = 32usize;
    let mut rng = Rng::new(0xB0DE_2026);

    // 1. Step-B exact per-swap parity including a deliberate ov == w-1 near-duplicate trigger!
    {
        let mut test_c = seed_code.to_vec();
        // Append a word at exact Hamming distance 2 (1 bit-swap away) from test_c[0], so exactly
        // one swap on u = m - 1 would create an exact duplicate of test_c[0]!
        let near_dup = random_bit_swaps(test_c[0], p, 1, &mut rng);
        test_c.push(near_dup);
        for &(pow, mw) in &[(1u32, 0u32), (2, 0), (1, 2), (2, 1)] {
            verify_step_b_exact(p, &test_c, m - 1, pow, mw)?;
        }
    }

    // 2. Step-C + zero-duplicate parity over 3,000 steps across 32 islands (including near-duplicate seeds!)
    let mut init_codes = Vec::with_capacity(n_islands * m);
    let mut init_meta = Vec::with_capacity(n_islands);

    for isl in 0..n_islands {
        let mut c = seed_code.to_vec();
        // Deliberately place near-duplicate (1 swap away) words in half the islands to stress H1 ban!
        if isl % 2 == 0 {
            let near_dup = random_bit_swaps(c[isl % c.len()], p, 1, &mut rng);
            c.push(near_dup);
        } else {
            for _ in 0..6 {
                let idx = rng.below(c.len());
                c[idx] = random_bit_swaps(c[idx], p, 2, &mut rng);
            }
            c.push(random_cw_word(p, &mut rng));
        }
        ensure_distinct_cw_set(p, &mut c, m, &mut rng);
        init_codes.extend_from_slice(&c);

        let strict_pow = if isl % 2 == 0 { 1 } else { 2 };
        // L-6: margin 0 / 2 / 1 and PAWS (period 16 in the upper 16 bits) islands.
        let margin_w = match (isl / 2) % 4 {
            0 => 0,
            1 => 2,
            2 => 16u32 << 16,
            _ => 1,
        };
        let temp_base = if (isl / 8) % 2 == 0 { 0.0 } else { 0.8 };
        init_meta.push(ModeBIslandMeta {
            rng_state: rng.next_u64() | 1,
            step: 0,
            cur_strict_e: 0,
            cur_conf_words: 0,
            best_strict_e: u32::MAX,
            best_conf_words: u32::MAX,
            stall: 0,
            reheat_left: 0,
            ring_pos: 0,
            temp_base,
            temp_reheat: 2.5,
            tabu_len: 16 + (isl as u32 % 40),
            word_tenure: 3,
            stall_limit: 200,
            reheat_steps: 40,
            core_pct: 15,
            strict_pow,
            margin_w,
            initialized: 0,
            cur_soft_e: 0,
            pad0: 0,
        });
    }

    // B5: run the 256-thread and the 128-thread kernel from the same initial state; both must
    // match the CPU recomputation AND each other bit-for-bit (codes, best codes, tabu state,
    // PAWS weights, RNG/meta) after every round.
    let gpu = ModeBGpu::new(p, m, &init_codes, &init_meta)?;
    gpu.set_block_threads(256)?;
    let gpu128 = ModeBGpu::new(p, m, &init_codes, &init_meta)?;
    gpu128.set_block_threads(128)?;
    let mut total_ms = 0f32;
    for round in 0..3 {
        for (bt, g) in [(256u32, &gpu), (128u32, &gpu128)] {
            let (last_meta, _any_zero, ms) = g.step(1000)?;
            total_ms += ms;
            for isl in 0..n_islands {
                let (code, ce, cd) = g.get_island_full(isl, false)?;
                assert_no_duplicates(&code, &format!("parity_cur bt={bt} round={round} isl={isl}"))?;
                let (ref_e, ref_cw, ref_ce, ref_cd) =
                    cpu_recompute_energy(p, &code, last_meta[isl].strict_pow);
                let ref_soft = cpu_soft_energy(p, &code, last_meta[isl].strict_pow, last_meta[isl].margin_w);
                if last_meta[isl].cur_strict_e != ref_e
                    || last_meta[isl].cur_conf_words != ref_cw
                    || last_meta[isl].cur_soft_e != ref_soft
                    || ce != ref_ce
                    || cd != ref_cd
                {
                    return Err(format!(
                        "MODE B PARITY MISMATCH bt={bt} round={round} isl={isl} pow={} margin={:#x}: gpu(E={}, soft={}, cw={}) vs cpu(E={}, soft={}, cw={})",
                        last_meta[isl].strict_pow,
                        last_meta[isl].margin_w,
                        last_meta[isl].cur_strict_e,
                        last_meta[isl].cur_soft_e,
                        last_meta[isl].cur_conf_words,
                        ref_e,
                        ref_soft,
                        ref_cw
                    ));
                }
                let best_code = g.get_island_code(isl, true)?;
                assert_no_duplicates(&best_code, &format!("parity_best bt={bt} round={round} isl={isl}"))?;
                let (best_ref_e, best_ref_cw, _, _) =
                    cpu_recompute_energy(p, &best_code, last_meta[isl].strict_pow);
                if last_meta[isl].best_strict_e != best_ref_e
                    || last_meta[isl].best_conf_words != best_ref_cw
                {
                    return Err(format!(
                        "MODE B BEST-SNAPSHOT MISMATCH bt={bt} round={round} isl={isl}: gpu(E={}, cw={}) vs cpu(E={}, cw={})",
                        last_meta[isl].best_strict_e,
                        last_meta[isl].best_conf_words,
                        best_ref_e,
                        best_ref_cw
                    ));
                }
            }
        }
        if !same_modeb_state(&gpu, &gpu128)? {
            return Err(format!("MODE B 128 vs 256 BLOCK-THREADS TRAJECTORY MISMATCH after round {round}"));
        }
    }
    // Part 6 zero-trust bit-exact checkpoint/resume parity:
    // Run 500 uninterrupted steps on `gpu` (256 threads) vs dump -> restore into fresh
    // `gpu_resumed` running the 128-thread kernel -> 500 steps (resume + cross-block-size check).
    let (d_codes, d_best, d_rings, d_wtabu, d_meta) = gpu.dump_state()?;
    let d_wt = gpu.dump_word_wt()?;
    if !d_wt.iter().any(|&x| x > 1) {
        return Err("MODE B PARITY: PAWS islands never raised a word weight (L-6 coverage)".into());
    }
    let gpu_resumed = ModeBGpu::new(p, m, &d_codes, &d_meta)?;
    gpu_resumed.set_block_threads(128)?;
    gpu_resumed.restore_state(&d_codes, &d_best, &d_rings, &d_wtabu, &d_meta)?;
    gpu_resumed.restore_word_wt(&d_wt)?;
    let _ = gpu.step(500)?;
    let _ = gpu_resumed.step(500)?;
    if !same_modeb_state(&gpu, &gpu_resumed)? {
        return Err("MODE B BIT-EXACT CHECKPOINT/RESUME MISMATCH (256 -> resume on 128 threads)".into());
    }
    println!(
        "PASS Mode B zero-trust parity A({},{},{}) M={m}: Step-B per-swap+dup-ban+bitmask-tabu, 32x3000 Step-C (strict+soft energy, incl. PAWS islands) on 256- AND 128-thread kernels (bit-identical trajectories) & bit-exact GPU resume 256->128 (incl. PAWS weights) 100% exact, 0 duplicates ({total_ms:.2} ms)",
        p.n, p.d, p.w
    );
    Ok(())
}

/// Phase E: `auto` threshold for the 128-thread Mode B kernel. With the bit-transposed
/// 2nd-difference kernel (`cuda/mode_b.cu`), Step B runs in O(c0 + n_extra) popcounts and total
/// SMEM stays <= 15.8 KiB even at M=647 (6 blocks/SM = 1 wave for 768 islands on RTX 4090),
/// so 128 threads/block beats 256 threads/block by 1.36x-1.63x across all M up to 1024.
pub const AUTO_BLOCK128_MAX_M: usize = 1024;

/// B5: `--block-threads auto` policy: 128 threads for M <= AUTO_BLOCK128_MAX_M, else 256.
pub fn auto_block_threads(m: usize) -> u32 {
    if m <= AUTO_BLOCK128_MAX_M { 128 } else { 256 }
}

/// True when two Mode B handles hold bit-identical state (codes, best codes, tabu rings, word
/// tenures, PAWS weights and all trajectory-relevant meta fields).
#[cfg(feature = "gpu")]
fn same_modeb_state(a: &ModeBGpu, b: &ModeBGpu) -> Result<bool, String> {
    let (c1, b1, r1, w1, m1) = a.dump_state()?;
    let (c2, b2, r2, w2, m2) = b.dump_state()?;
    if c1 != c2 || b1 != b2 || r1 != r2 || w1 != w2 || a.dump_word_wt()? != b.dump_word_wt()? {
        return Ok(false);
    }
    Ok(m1.iter().zip(&m2).all(|(x, y)| {
        x.rng_state == y.rng_state
            && x.step == y.step
            && x.cur_strict_e == y.cur_strict_e
            && x.cur_soft_e == y.cur_soft_e
            && x.cur_conf_words == y.cur_conf_words
            && x.best_strict_e == y.best_strict_e
            && x.best_conf_words == y.best_conf_words
            && x.stall == y.stall
            && x.reheat_left == y.reheat_left
            && x.ring_pos == y.ring_pos
    }))
}

/// Coherent snapshot metrics from a SINGLE actual Mode B state (fixes M2 independent-minima bug).
#[derive(Clone, Debug, Default)]
pub struct CoherentSnapshot {
    pub present: bool,
    pub strict_pow: u32,
    pub strict_e: u32,
    pub conf_words: u32,
    pub vc_size: usize,
    pub drift_vs_seed: usize,
    pub out_of_hull: usize,
    pub non_mod4_pairs: u64,
    pub duplicates: usize,
}

/// Exact Metropolis Parallel Tempering replica-exchange acceptance probability:
///   P_acc = min(1, exp((beta_a - beta_b) * (E_a - E_b))), where beta = 1 / T.
#[inline]
pub fn pt_accept_prob(t_a: f64, t_b: f64, e_a: f64, e_b: f64) -> f64 {
    if t_a <= 0.0 || t_b <= 0.0 || !t_a.is_finite() || !t_b.is_finite() {
        return 0.0;
    }
    let delta = (1.0 / t_a - 1.0 / t_b) * (e_a - e_b);
    if delta >= 0.0 {
        1.0
    } else {
        delta.exp().clamp(0.0, 1.0)
    }
}

/// PT ladder Hamiltonian per regime: `(t_min, t_max, margin_w)`. Regime 3 enables PAWS
/// dynamic conflict weighting (period 64 in the upper 16 bits of `margin_w`).
pub fn pt_regime_params(regime: usize) -> (f32, f32, u32) {
    match regime {
        0 => (0.08, 1.15, 0),
        1 => (0.12, 1.75, 0),
        2 => (0.90, 10.0, 1),
        _ => (0.08, 1.40, 64u32 << 16),
    }
}

/// M-1: replica exchange only where every rung samples one stationary energy. PAWS ladders
/// (regime 3) re-weight conflicts on the fly, so their energy is not stationary: no exchange.
pub fn pt_regime_exchanges(regime: usize) -> bool {
    regime != 3
}

/// Robbins-Monro step for one regime's PT temperature scale (target acceptance 0.27,
/// at most +/-8 % per step, absolute scale clamped to [0.40, 2.50] of the base ladder).
pub fn pt_scale_step(scale: f64, acc: f64) -> Option<f64> {
    if !acc.is_finite() {
        return None;
    }
    let err = 0.27 - acc;
    if err.abs() < 0.03 {
        return None;
    }
    let factor = (1.0 + (err * 0.45).clamp(-0.08, 0.08)).clamp(0.92, 1.08);
    let next = (scale * factor).clamp(0.40, 2.50);
    if (next / scale - 1.0).abs() < 0.005 {
        return None;
    }
    Some(next)
}

/// `--pt-ladder pinned` (opt-in): see `pt_gap_step`.
/// Target replica-exchange acceptance of every adjacent rung pair.
pub const PT_TARGET_ACC: f64 = 0.27;
/// Smallest allowed adjacent log-temperature gap, as a fraction of the design gap.
pub const PT_GAP_MIN_FRAC: f64 = 0.5;
/// Leading tag of the per-pair PT state stored in the checkpoint `pt_scale` vector (legacy
/// checkpoints hold four positive per-regime scale factors there).
const PT_STATE_TAG: f64 = -2.0;

/// Robbins-Monro step for ONE adjacent rung pair's log-temperature gap (target acceptance
/// `PT_TARGET_ACC`, at most +/-8 % per step). The coldest rung stays pinned at the regime design
/// T_min and a gap may only shrink, down to `PT_GAP_MIN_FRAC` of the design gap: low acceptance
/// compresses the ladder toward its cold end instead of heating the whole ladder.
pub fn pt_gap_step(gap: f64, design_gap: f64, acc: f64) -> Option<f64> {
    if !acc.is_finite() || design_gap.is_nan() || design_gap <= 0.0 {
        return None;
    }
    let err = acc - PT_TARGET_ACC;
    if err.abs() < 0.03 {
        return None;
    }
    let factor = 1.0 + (err * 0.45).clamp(-0.08, 0.08);
    let next = (gap * factor).clamp(design_gap * PT_GAP_MIN_FRAC, design_gap);
    // Outside the dead band an unclamped step moves >= 1.35 %; only a clamped step can be a no-op.
    if (next - gap).abs() <= 1e-12 * gap.abs() {
        return None;
    }
    Some(next)
}

/// Rung temperatures from the pinned cold-end log-temperature and the adjacent log gaps.
pub fn pt_ladder_temps(ln_t0: f64, gaps: &[f64]) -> Vec<f32> {
    let mut out = Vec::with_capacity(gaps.len() + 1);
    let mut lt = ln_t0;
    out.push(lt.exp() as f32);
    for &g in gaps {
        lt += g;
        out.push(lt.exp() as f32);
    }
    out
}

/// Checkpoint encoding of the per-regime PT state: `[TAG, (ln_t0, gaps...) x 4]`.
fn pt_state_encode(ln_t0: &[f64; 4], gaps: &[Vec<f64>]) -> Vec<f64> {
    let mut v = vec![PT_STATE_TAG];
    for reg in 0..4 {
        v.push(ln_t0[reg]);
        v.extend_from_slice(&gaps[reg]);
    }
    v
}

/// `--pt-ladder pinned`: ratio of the current to the design hottest-rung temperature, averaged
/// over exchanging regimes (reported as `pt_t_scale` in telemetry).
fn pt_hot_scale(ln_t0: &[f64; 4], gaps: &[Vec<f64>], design_gap: &[f64; 4], rungs: usize) -> f64 {
    let mut acc = 0.0;
    let mut n = 0usize;
    for reg in 0..4 {
        if !pt_regime_exchanges(reg) {
            continue;
        }
        let (t_min, _, _) = pt_regime_params(reg);
        let design_top = (t_min as f64).ln() + design_gap[reg] * rungs.saturating_sub(1) as f64;
        let cur_top = ln_t0[reg] + gaps[reg].iter().sum::<f64>();
        acc += (cur_top - design_top).exp();
        n += 1;
    }
    acc / n.max(1) as f64
}

/// Geometric temperature ladder T_0 < T_1 < ... < T_{L-1}.
pub fn geometric_temp_ladder(t_min: f32, t_max: f32, rungs: usize) -> Vec<f32> {
    if rungs <= 1 {
        return vec![t_min];
    }
    let ratio = (t_max as f64 / (t_min as f64).max(1e-6)).max(1.0);
    (0..rungs)
        .map(|r| {
            let frac = (r as f64) / ((rungs - 1) as f64);
            ((t_min as f64) * ratio.powf(frac)) as f32
        })
        .collect()
}

pub struct ModeBCampaignConfig {
    pub params: CwcParams,
    pub target_m: usize,
    pub islands: usize,
    pub steps_per_round: usize,
    pub seconds: f64,
    pub snap_k_max: usize,
    pub snap_extra_k: usize,
    pub snap_per_round: usize,
    pub snap_workers: usize,
    pub max_scan_cap: u32,
    /// N1: Hard BBMC candidate cap (strictly separate from GPU scan_cap; default 12_000).
    pub max_bbmc_cands: usize,
    pub bbmc_node_budget: u64,
    pub bbmc_time_ms: u64,
    pub seed: u64,
    pub out_dir: PathBuf,
    pub records_dir: PathBuf,
    pub label: String,
    pub alt_target_seed: Option<Vec<u32>>,
    /// Phase 3: Extra neighbor/orbit starting seeds for multi-cohort Mode B.
    pub extra_seeds: Vec<Vec<u32>>,
    pub extra_seed_names: Vec<String>,
    /// Phase 3: Parallel Tempering replica exchange cadence in GPU rounds (default 4; 0 disables).
    pub pt_every: usize,
    /// Phase 3: Number of geometric temperature rungs per ladder (default 8).
    pub pt_rungs: usize,
    /// PT tuner: false = whole-ladder scale tuner (default; may heat T_min up to 2.5x),
    /// true = `--pt-ladder pinned`: cold end pinned at the design T_min, per-pair gaps shrink
    /// toward 27 % acceptance (colder islands, fewer fresh snap candidates).
    pub pt_pinned: bool,
    /// Initialization mix (H5: NO frozen seed+1 cohort!): "mixed", "melt", "lifted", "random".
    pub init_mode: String,
    pub force_pow: u32,
    /// B5: Mode B kernel block size: 0 = auto (by M, see `auto_block_threads`), 128 or 256.
    pub block_threads: u32,
    /// Periodic heartbeat interval in seconds (default 60; 0 disables periodic lines).
    pub report_sec: u64,
    /// Optional path to write atomic self-verifying checkpoints.
    pub checkpoint_path: Option<PathBuf>,
    /// Periodic checkpoint interval in seconds (default 300; 0 disables timer saves).
    pub checkpoint_sec: u64,
    /// Optional path to resume from a previously saved atomic checkpoint.
    pub resume_path: Option<PathBuf>,
    /// Optional run directory for structured cwc-dash JSONL/JSON telemetry.
    pub run_dir: Option<PathBuf>,
    /// Structured timeseries emission interval in seconds (default 5; 0 disables periodic rows).
    pub metrics_sec: u64,
    /// Provenance metadata for meta.json.
    pub seed_path: String,
    pub seed_sha256: String,
    pub argv: Vec<String>,
}

#[derive(Debug)]
pub struct ModeBCampaignSummary {
    pub label: String,
    pub target_m: usize,
    pub base_record_m: usize,
    pub islands: usize,
    pub elapsed_sec: f64,
    pub total_moves: u64,
    pub moves_per_sec: f64,
    pub cand_swaps_per_sec: f64,
    pub gpu_modeb_ms: f64,
    /// Lower bound of GPU busy time: max(Mode B kernel ms, scan kernel ms) / wall (kernels overlap).
    pub gpu_busy_pct: f64,
    pub best_snap_p1: CoherentSnapshot,
    pub best_snap_p2: CoherentSnapshot,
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
    pub pt_attempts: u64,
    pub pt_accepts: u64,
    pub pt_rung_accept_pct: Vec<f64>,
    pub barrier_breaker_sweeps: u64,
    /// Total GPU kernel time of all Mode A snap scans (ms).
    pub gpu_scan_ms: f64,
    pub max_valid_drift: usize,
    pub max_valid_out_of_hull: usize,
    pub max_melted_base_drift: usize,
    pub best_valid_size: usize,
    pub best_valid_stats: CodeStructureStats,
    pub best_valid_path: Option<PathBuf>,
    pub record_paths: Vec<PathBuf>,
    pub valid_run: bool,
}

struct SnapJob {
    base_hash: u64,
    valid_base: Vec<u32>,
    candidates: Vec<u32>,
    k_hole: usize,
    src_regime: u8,
    src_cohort: u8,
    /// N2: Exact pre-extra valid base metrics (before removing snap_extra_k words).
    pre_extra_hash: u64,
    pre_extra_drift: usize,
    pre_extra_ooh: usize,
    /// Phase-4 ML causal feature vector and pre-solve shadow hard-hole probability.
    ml_features: [f64; N_ML_FEATURES],
    pred_hard_prob: f64,
}

struct SnapOutcome {
    base_hash: u64,
    src_regime: u8,
    src_cohort: u8,
    bbmc_ms: f64,
    cand_len: u32,
    timed_out: bool,
    skipped_too_large: bool,
    pre_extra_hash: u64,
    pre_extra_drift: usize,
    pre_extra_ooh: usize,
    ml_features: [f64; N_ML_FEATURES],
    pred_hard_prob: f64,
    upgrade_code: Option<Vec<u32>>,
    alt_codes: Vec<Vec<u32>>,
}

/// Fast greedy clique completion over Mode-A candidates for sub-record cohort climbing.
/// Guaranteed valid because every candidate already satisfies `ov <= max_ov` vs `valid_base`.
fn greedy_climb_from_candidates(valid_base: &[u32], candidates: &[u32], max_ov: u32) -> Vec<u32> {
    let mut out = valid_base.to_vec();
    let mut added: Vec<u32> = Vec::new();
    for &c in candidates {
        if added.iter().all(|&a| (a & c).count_ones() <= max_ov) {
            added.push(c);
            out.push(c);
        }
    }
    out.sort_unstable();
    out
}

#[cfg(not(feature = "gpu"))]
pub fn run_mode_b_campaign(
    _ref_seed_code: &[u32],
    _cfg: &ModeBCampaignConfig,
) -> Result<ModeBCampaignSummary, String> {
    Err("cwc was built without the `gpu` feature; rebuild with default features (CUDA) for this command".to_string())
}

#[cfg(feature = "gpu")]
pub fn run_mode_b_campaign(
    ref_seed_code: &[u32],
    cfg: &ModeBCampaignConfig,
) -> Result<ModeBCampaignSummary, String> {
    let p = cfg.params;
    verify_code(p, ref_seed_code)?;
    std::fs::create_dir_all(&cfg.out_dir)
        .map_err(|e| format!("{}: {e}", cfg.out_dir.display()))?;
    std::fs::create_dir_all(&cfg.records_dir)
        .map_err(|e| format!("{}: {e}", cfg.records_dir.display()))?;

    let base_record_m = ref_seed_code.len();
    let target_m = cfg.target_m;
    let seed_hash = canonical_code_hash(ref_seed_code);
    let seed_set: HashSet<u32> = ref_seed_code.iter().copied().collect();
    let hull = AffineHullF2::from_seed(ref_seed_code);
    let mut rng = Rng::new(cfg.seed);

    let loaded_ckpt: Option<ModeBCheckpoint> = if let Some(ref rpath) = cfg.resume_path {
        let ck = ModeBCheckpoint::load_verified(rpath, p, target_m, seed_hash)?;
        if ck.n_islands != cfg.islands {
            return Err(format!(
                "mode-b checkpoint {} has {} islands, but CLI requested --islands {}",
                rpath.display(),
                ck.n_islands,
                cfg.islands
            ));
        }
        eprintln!(
            "RESUMED Mode B from {}: prev_elapsed={:.1}s moves={} best_M={} hull_out={} states={}",
            rpath.display(),
            ck.elapsed_sec,
            fmt_commas(ck.total_moves),
            ck.best_valid_size,
            ck.max_valid_out_of_hull,
            fmt_commas(ck.seen_valid_hashes.len() as u64),
        );
        Some(ck)
    } else {
        None
    };

    // Phase 3: Build cohort layout + Parallel Tempering temperature ladders!
    let pt_enabled = cfg.pt_every > 0 && cfg.pt_rungs >= 2 && cfg.islands >= cfg.pt_rungs;
    let pt_rungs = if pt_enabled { cfg.pt_rungs } else { 1 };
    let n_ladders = if pt_enabled { cfg.islands / pt_rungs } else { 0 };

    let mut cohort_names: Vec<String> = Vec::new();
    if cfg.init_mode == "cavity" {
        cohort_names.push("cavity_direct".into());
        cohort_names.push("cavity_shell".into());
        cohort_names.push("melt_near".into());
        cohort_names.push("melt_deep".into());
    } else if cfg.init_mode == "melt" {
        cohort_names.push("melt_near".into());
        cohort_names.push("melt_deep".into());
    } else if !cfg.extra_seeds.is_empty() {
        cohort_names.push("melt_near".into());
        cohort_names.push("melt_deep".into());
        for (ei, _) in cfg.extra_seeds.iter().enumerate() {
            let nm = cfg
                .extra_seed_names
                .get(ei)
                .cloned()
                .unwrap_or_else(|| format!("extra{ei}"));
            cohort_names.push(format!("nb_{nm}"));
        }
        cohort_names.push("greedy_pack".into());
    } else {
        cohort_names.push("melt_near".into());
        cohort_names.push("melt_deep".into());
        cohort_names.push(if cfg.alt_target_seed.is_some() {
            "lifted".into()
        } else {
            "parity_melt".into()
        });
        cohort_names.push("greedy_pack".into());
    }
    let n_cohorts = cohort_names.len();
    let mut island_cohort: Vec<usize> = vec![0; cfg.islands];
    let mut ladders: Vec<Vec<usize>> = (0..n_ladders)
        .map(|lid| (0..pt_rungs).map(|r| lid * pt_rungs + r).collect())
        .collect();
    // One consistent Hamiltonian per ladder; base (unscaled) rung temperatures.
    let ladder_regime: Vec<usize> = (0..n_ladders).map(|lid| (lid / n_cohorts.max(1)) % 4).collect();
    let ladder_base_t: Vec<Vec<f32>> = ladder_regime
        .iter()
        .map(|&reg| {
            let (t_min, t_max, _) = pt_regime_params(reg);
            geometric_temp_ladder(t_min, t_max, pt_rungs)
        })
        .collect();

    for isl in 0..cfg.islands {
        let group_idx = if pt_enabled { isl / pt_rungs } else { isl };
        island_cohort[isl] = group_idx % n_cohorts;
    }
    // Hamiltonian regime of every island (PT ladder regime, or the legacy (isl / 4) % 4 split).
    let island_regime: Vec<usize> = (0..cfg.islands)
        .map(|isl| {
            if pt_enabled && isl < n_ladders * pt_rungs {
                ladder_regime[isl / pt_rungs]
            } else {
                (isl / 4) % 4
            }
        })
        .collect();

    let mut scanner = GpuScanner::new(p, 32_768.min(cfg.max_scan_cap))?;
    let cavity_pool: Vec<(u32, u16)> = if cfg.init_mode == "cavity" && loaded_ckpt.is_none() {
        let (e_min, cav) = scanner.scan_min_e_cavities(ref_seed_code, 2, 16_384)?;
        let n_min = cav.words.iter().filter(|&&(_, e)| e as u32 == e_min).count();
        emit_stderr_line(&format!(
            "Mode B cavity init: exact E_min={e_min} ({n_min} words at E={e_min}, {} total <= E={}) in {:.2} ms",
            cav.words.len(),
            cav.max_e,
            cav.kernel_ms,
        ));
        cav.words
    } else {
        Vec::new()
    };
    let cavity_min_only_len = if let Some(&(_, e0)) = cavity_pool.first() {
        cavity_pool.iter().take_while(|&&(_, e)| e == e0).count().max(1)
    } else {
        0
    };

    // Build genuinely melted / cavity-seeded / neighbor-seeded / greedy-packed initial island population
    // (H5: ZERO frozen seed+1 islands!) or restore exact state from verified checkpoint.
    let mut init_codes = Vec::with_capacity(cfg.islands * target_m);
    let mut init_meta = Vec::with_capacity(cfg.islands);

    if let Some(ref ck) = loaded_ckpt {
        init_codes.extend_from_slice(&ck.codes);
        init_meta.extend_from_slice(&ck.meta);
        rng = Rng::from_state(ck.host_rng_state);
    } else {
        for isl in 0..cfg.islands {
            let cid = island_cohort[isl];
            let mut c: Vec<u32> = match cfg.init_mode.as_str() {
                "cavity" => {
                    let mut v = ref_seed_code.to_vec();
                    let max_ov = p.max_overlap();
                    if cid == 0 && !cavity_pool.is_empty() {
                        // Direct min-E cavity seed + light perturbation on its conflict set N(x)
                        let xw = cavity_pool[isl % cavity_min_only_len].0;
                        let mut conf_idx: Vec<usize> = v
                            .iter()
                            .enumerate()
                            .filter(|&(_, &cw)| (cw & xw).count_ones() > max_ov)
                            .map(|(i, _)| i)
                            .collect();
                        rng.shuffle(&mut conf_idx);
                        let n_pert = (1 + (isl / 4) % 3).min(conf_idx.len());
                        for &idx in conf_idx.iter().take(n_pert) {
                            v[idx] = random_bit_swaps(v[idx], p, 1, &mut rng);
                        }
                        if v.len() < target_m {
                            v.push(xw);
                        }
                        augment_to_target_best(&v, p, target_m, Some(&scanner), &mut rng).0
                    } else if cid == 1 && !cavity_pool.is_empty() {
                        // Cavity shell seed: exact cavity word + medium perturbation on N(x) & 1-hop shell
                        let xw = cavity_pool[isl % cavity_pool.len()].0;
                        let mut by_ov: Vec<(u32, usize)> = v
                            .iter()
                            .enumerate()
                            .map(|(i, &cw)| ((cw & xw).count_ones(), i))
                            .collect();
                        by_ov.sort_unstable_by(|a, b| b.0.cmp(&a.0));
                        let n_pert = (6 + (isl / 4) % 8).min(v.len());
                        for &(_, idx) in by_ov.iter().take(n_pert) {
                            v[idx] = random_bit_swaps(v[idx], p, 1 + rng.below(2), &mut rng);
                        }
                        if v.len() < target_m {
                            v.push(xw);
                        }
                        augment_to_target_best(&v, p, target_m, Some(&scanner), &mut rng).0
                    } else if cid == 2 {
                        // Localized spatial core-ball melt (8%..17% words)
                        let pivot = v[rng.below(v.len())];
                        let mut by_ov: Vec<(u32, usize)> = v
                            .iter()
                            .enumerate()
                            .map(|(i, &x)| ((x & pivot).count_ones(), i))
                            .collect();
                        by_ov.sort_unstable_by(|a, b| b.0.cmp(&a.0));
                        let frac_pct = 8 + ((isl / 4) % 4) * 3;
                        let n_pert = ((v.len() * frac_pct) / 100).max(8).min(v.len());
                        for &(_, idx) in by_ov.iter().take(n_pert) {
                            v[idx] = random_bit_swaps(v[idx], p, 1 + rng.below(2), &mut rng);
                        }
                        if !cavity_pool.is_empty() && v.len() < target_m {
                            v.push(cavity_pool[rng.below(cavity_pool.len())].0);
                        }
                        augment_to_target_best(&v, p, target_m, Some(&scanner), &mut rng).0
                    } else {
                        // Deep spatial core-ball melt (18%..36% words)
                        let pivot = v[rng.below(v.len())];
                        let mut by_ov: Vec<(u32, usize)> = v
                            .iter()
                            .enumerate()
                            .map(|(i, &x)| ((x & pivot).count_ones(), i))
                            .collect();
                        by_ov.sort_unstable_by(|a, b| b.0.cmp(&a.0));
                        let frac_pct = 18 + ((isl / 4) % 5) * 4;
                        let n_pert = ((v.len() * frac_pct) / 100).max(12).min(v.len());
                        for &(_, idx) in by_ov.iter().take(n_pert) {
                            v[idx] = random_bit_swaps(v[idx], p, 1 + rng.below(2), &mut rng);
                        }
                        augment_to_target_best(&v, p, target_m, Some(&scanner), &mut rng).0
                    }
                }
                "random" => greedy_pack_from_scratch(p, target_m, 32, &mut rng),
                "lifted" => {
                    if let Some(ref alt) = cfg.alt_target_seed {
                        let mut v = alt.clone();
                        let n_pert = 1 + (isl % 8);
                        for _ in 0..n_pert {
                            let idx = rng.below(v.len());
                            v[idx] = random_bit_swaps(v[idx], p, 1, &mut rng);
                        }
                        v
                    } else {
                        greedy_pack_from_scratch(p, target_m, 32, &mut rng)
                    }
                }
                "melt" => {
                    let mut v = ref_seed_code.to_vec();
                    if isl % 2 == 0 {
                        let pivot = v[rng.below(v.len())];
                        let mut by_ov: Vec<(u32, usize)> = v
                            .iter()
                            .enumerate()
                            .map(|(i, &x)| ((x & pivot).count_ones(), i))
                            .collect();
                        by_ov.sort_unstable_by(|a, b| b.0.cmp(&a.0));
                        let frac_pct = 10 + ((isl / 2) % 6) * 6;
                        let n_pert = ((v.len() * frac_pct) / 100).max(8).min(v.len());
                        for &(_, idx) in by_ov.iter().take(n_pert) {
                            v[idx] = random_bit_swaps(v[idx], p, 1 + rng.below(2), &mut rng);
                        }
                    } else {
                        let frac_pct = 12 + ((isl / 2) % 5) * 10;
                        let n_pert = ((v.len() * frac_pct) / 100).max(8).min(v.len());
                        for _ in 0..n_pert {
                            let idx = rng.below(v.len());
                            v[idx] = random_bit_swaps(v[idx], p, 1 + rng.below(2), &mut rng);
                        }
                    }
                    augment_to_target_best(&v, p, target_m, Some(&scanner), &mut rng).0
                }
                _ => {
                    if cid == 0 {
                        // Localized spatial core-ball melt (8%..17% words perturbed by 1..2 swaps)
                        let mut v = ref_seed_code.to_vec();
                        let pivot = v[rng.below(v.len())];
                        let mut by_ov: Vec<(u32, usize)> = v
                            .iter()
                            .enumerate()
                            .map(|(i, &x)| ((x & pivot).count_ones(), i))
                            .collect();
                        by_ov.sort_unstable_by(|a, b| b.0.cmp(&a.0));
                        let frac_pct = 8 + ((isl / 4) % 4) * 3;
                        let n_pert = ((v.len() * frac_pct) / 100).max(8).min(v.len());
                        for &(_, idx) in by_ov.iter().take(n_pert) {
                            v[idx] = random_bit_swaps(v[idx], p, 1 + rng.below(2), &mut rng);
                        }
                        augment_to_target_best(&v, p, target_m, Some(&scanner), &mut rng).0
                    } else if cid == 1 {
                        // Deep spatial core-ball melt (20%..45% words)
                        let mut v = ref_seed_code.to_vec();
                        let pivot = v[rng.below(v.len())];
                        let mut by_ov: Vec<(u32, usize)> = v
                            .iter()
                            .enumerate()
                            .map(|(i, &x)| ((x & pivot).count_ones(), i))
                            .collect();
                        by_ov.sort_unstable_by(|a, b| b.0.cmp(&a.0));
                        let frac_pct = 20 + ((isl / 4) % 6) * 5;
                        let n_pert = ((v.len() * frac_pct) / 100).max(12).min(v.len());
                        for &(_, idx) in by_ov.iter().take(n_pert) {
                            v[idx] = random_bit_swaps(v[idx], p, 1 + rng.below(2), &mut rng);
                        }
                        augment_to_target_best(&v, p, target_m, Some(&scanner), &mut rng).0
                    } else if !cfg.extra_seeds.is_empty() && cid >= 2 && cid < 2 + cfg.extra_seeds.len() {
                        // Neighbor / orbit seed cohort (outside target seed's GF(2) affine hull!)
                        let mut v = cfg.extra_seeds[cid - 2].clone();
                        let n_pert = if v.len() >= target_m { 2 + (isl % 10) } else { 0 };
                        for _ in 0..n_pert {
                            let idx = rng.below(v.len());
                            v[idx] = random_bit_swaps(v[idx], p, 1, &mut rng);
                        }
                        augment_to_target_best(&v, p, target_m, Some(&scanner), &mut rng).0
                    } else if cfg.extra_seeds.is_empty() && cid == 2 {
                        if let Some(ref alt) = cfg.alt_target_seed {
                            let mut v = alt.clone();
                            let n_pert = 1 + ((isl / 4) % 8);
                            for _ in 0..n_pert {
                                let idx = rng.below(v.len());
                                v[idx] = random_bit_swaps(v[idx], p, 1, &mut rng);
                            }
                            v
                        } else {
                            // 100% single-swap melt (breaks GF(2) hull & mod-4 parity on every word!)
                            let mut v = ref_seed_code.to_vec();
                            for w_ref in &mut v {
                                *w_ref = random_bit_swaps(*w_ref, p, 1, &mut rng);
                            }
                            augment_to_target_best(&v, p, target_m, Some(&scanner), &mut rng).0
                        }
                    } else {
                        // From-scratch conflict-minimizing greedy packing
                        greedy_pack_from_scratch(p, target_m, 32, &mut rng)
                    }
                }
            };
            ensure_distinct_cw_set(p, &mut c, target_m, &mut rng);
            init_codes.extend_from_slice(&c);

            let (regime, rung_in_ladder) = if pt_enabled && isl < n_ladders * pt_rungs {
                let lid = isl / pt_rungs;
                let r = isl % pt_rungs;
                // Assign one consistent Hamiltonian (strict_pow, margin_w) to the entire PT ladder!
                let reg = (lid / n_cohorts.max(1)) % 4;
                (reg, Some(r))
            } else {
                ((isl / 4) % 4, None)
            };

            let strict_pow = if cfg.force_pow == 1 || cfg.force_pow == 2 {
                cfg.force_pow
            } else if regime == 1 || (regime == 3 && ((isl / pt_rungs.max(1)) % 2 == 1)) {
                2
            } else {
                1
            };

            let (temp_base, temp_reheat, margin_w, core_pct, tabu_len, stall_limit, reheat_steps) =
                if let Some(r) = rung_in_ladder {
                    // Geometric PT ladder with one Hamiltonian (strict_pow, margin) per ladder. The swap
                    // rule uses the sampled soft energy (M-1); the tabu/Gumbel move kernel has no exact
                    // Boltzmann stationary law, so this is tempering in the heuristic sense.
                    let (t_min, t_max, mw) = pt_regime_params(regime);
                    let ladder_ts = geometric_temp_ladder(t_min, t_max, pt_rungs);
                    let t_r = ladder_ts[r];
                    (
                        t_r,
                        t_r,
                        mw,
                        6 + (isl as u32 % 10),
                        12 + (isl as u32 % 24),
                        0u32, // Disable ad-hoc reheat spikes inside PT ladders to preserve Boltzmann balance!
                        0u32,
                    )
                } else {
                    match regime {
                        0 => (
                            0.18 + 0.06 * ((isl / 16) % 4) as f32,
                            1.20f32,
                            0u32,
                            6 + (isl as u32 % 10),
                            12 + (isl as u32 % 28),
                            15_000,
                            4_000,
                        ),
                        1 => (
                            0.22 + 0.08 * ((isl / 16) % 4) as f32,
                            1.60f32,
                            0u32,
                            6 + (isl as u32 % 10),
                            12 + (isl as u32 % 28),
                            15_000,
                            4_000,
                        ),
                        2 => (
                            3.2 + 1.0 * ((isl / 16) % 4) as f32,
                            18.0f32,
                            1 + ((isl / 16) as u32 % 2),
                            8 + (isl as u32 % 12),
                            14 + (isl as u32 % 28),
                            15_000,
                            4_000,
                        ),
                        _ => (
                            0.08 + 0.10 * ((isl / 16) % 6) as f32,
                            1.40 + 0.35 * ((isl / 16) % 4) as f32,
                            0u32,
                            8 + (isl as u32 % 14),
                            10 + (isl as u32 % 24),
                            12_000,
                            5_000,
                        ),
                    }
                };

            init_meta.push(ModeBIslandMeta {
                rng_state: rng.next_u64() | 1,
                step: 0,
                cur_strict_e: 0,
                cur_conf_words: 0,
                best_strict_e: u32::MAX,
                best_conf_words: u32::MAX,
                stall: 0,
                reheat_left: reheat_steps,
                ring_pos: 0,
                temp_base,
                temp_reheat,
                tabu_len: tabu_len.min(60),
                word_tenure: 2 + (isl as u32 % 4),
                stall_limit,
                reheat_steps,
                core_pct,
                strict_pow,
                margin_w,
                initialized: 0,
                cur_soft_e: 0,
                pad0: 0,
            });
        }
    }

    let modeb = ModeBGpu::new(p, target_m, &init_codes, &init_meta)?;
    let block_threads = if cfg.block_threads == 0 {
        auto_block_threads(target_m)
    } else {
        cfg.block_threads
    };
    modeb.set_block_threads(block_threads)?;
    let mut pt_scale = [1.0f64; 4];
    // `--pt-ladder pinned` state: cold-end log temperature + per-pair log gaps per regime.
    let pt_n_pairs = pt_rungs.saturating_sub(1);
    let mut pt_design_gap = [0.0f64; 4];
    let mut pt_ln_t0 = [0.0f64; 4];
    for reg in 0..4 {
        let (t_min, t_max, _) = pt_regime_params(reg);
        pt_ln_t0[reg] = (t_min as f64).ln();
        if pt_n_pairs > 0 {
            pt_design_gap[reg] = ((t_max as f64) / (t_min as f64)).ln() / pt_n_pairs as f64;
        }
    }
    let mut pt_gaps: Vec<Vec<f64>> = (0..4).map(|reg| vec![pt_design_gap[reg]; pt_n_pairs]).collect();
    let mut resumed_pt_phase = 0usize;
    if let Some(ref ck) = loaded_ckpt {
        modeb.restore_state(&ck.codes, &ck.best_codes, &ck.tabu_rings, &ck.word_tabus, &ck.meta)?;
        if !ck.word_wt.is_empty() {
            modeb.restore_word_wt(&ck.word_wt)?;
        }
        if pt_enabled {
            // M-3: restore the ladder permutation (v3) or rebuild it from the stored temperatures (v2).
            let pinned_state = ck.pt_scale.len() == 1 + 4 * pt_rungs && ck.pt_scale[0] == PT_STATE_TAG;
            let valid_v3 = ck.pt_ladders.len() == n_ladders * pt_rungs
                && (ck.pt_scale.len() == 4 || pinned_state)
                && ck.pt_ladders.chunks(pt_rungs).enumerate().all(|(lid, ch)| {
                    let mut v: Vec<usize> = ch.iter().map(|&i| i as usize).collect();
                    v.sort_unstable();
                    v == (lid * pt_rungs..(lid + 1) * pt_rungs).collect::<Vec<_>>()
                });
            if valid_v3 {
                for (lid, ch) in ck.pt_ladders.chunks(pt_rungs).enumerate() {
                    ladders[lid] = ch.iter().map(|&i| i as usize).collect();
                }
                if pinned_state {
                    // Pinned-ladder checkpoint: restore (ln_t0, gaps); the scale tuner, if selected
                    // now, continues from the cold-end ratio.
                    for reg in 0..4 {
                        let o = 1 + reg * pt_rungs;
                        pt_ln_t0[reg] = ck.pt_scale[o];
                        pt_gaps[reg].copy_from_slice(&ck.pt_scale[o + 1..o + pt_rungs]);
                        let (t_min, _, _) = pt_regime_params(reg);
                        pt_scale[reg] = (pt_ln_t0[reg].exp() / t_min as f64).clamp(0.40, 2.50);
                    }
                } else {
                    pt_scale.copy_from_slice(&ck.pt_scale);
                    for reg in 0..4 {
                        let (t_min, _, _) = pt_regime_params(reg);
                        pt_ln_t0[reg] = (t_min as f64 * pt_scale[reg]).ln();
                    }
                }
                resumed_pt_phase = ck.pt_phase as usize;
            } else {
                let mut ratios: Vec<Vec<f64>> = vec![Vec::new(); 4];
                for (lid, ladder) in ladders.iter_mut().enumerate() {
                    ladder.sort_by(|&a, &b| ck.meta[a].temp_base.total_cmp(&ck.meta[b].temp_base));
                    let base0 = ladder_base_t[lid][0] as f64;
                    if base0 > 0.0 {
                        ratios[ladder_regime[lid]].push(ck.meta[ladder[0]].temp_base as f64 / base0);
                    }
                }
                for (reg, mut r) in ratios.into_iter().enumerate() {
                    if !r.is_empty() {
                        r.sort_by(|a, b| a.total_cmp(b));
                        pt_scale[reg] = r[r.len() / 2].clamp(0.40, 2.50);
                        let (t_min, _, _) = pt_regime_params(reg);
                        pt_ln_t0[reg] = (t_min as f64 * pt_scale[reg]).ln();
                    }
                }
                eprintln!("RESUME: v2 checkpoint has no PT ladder order; rebuilt {n_ladders} ladders by temperature");
            }
        }
    }

    // P2 + N1: Background CPU BBMC worker pool with immediate abort on deadline or SIGINT!
    let n_workers = cfg.snap_workers.max(1);
    let (job_tx, job_rx) = mpsc::sync_channel::<SnapJob>(n_workers * 2 + 2);
    let (res_tx, res_rx) = mpsc::channel::<SnapOutcome>();
    let job_rx = Arc::new(std::sync::Mutex::new(job_rx));
    let worker_abort = Arc::new(AtomicBool::new(false));
    let mut worker_handles = Vec::with_capacity(n_workers);
    for _ in 0..n_workers {
        let rx_c = Arc::clone(&job_rx);
        let tx_c = res_tx.clone();
        let abort_c = Arc::clone(&worker_abort);
        let max_ov = p.max_overlap();
        let max_bbmc_cands = cfg.max_bbmc_cands;
        let node_budget = cfg.bbmc_node_budget;
        let time_ms = cfg.bbmc_time_ms;
        worker_handles.push(std::thread::spawn(move || {
            loop {
                if stop_requested() || abort_c.load(Ordering::Relaxed) {
                    break;
                }
                let job = {
                    let g = rx_c.lock().unwrap();
                    match g.recv() {
                        Ok(j) => j,
                        Err(_) => break,
                    }
                };
                if stop_requested() || abort_c.load(Ordering::Relaxed) {
                    let _ = tx_c.send(SnapOutcome {
                        base_hash: job.base_hash,
                        src_regime: job.src_regime,
                        src_cohort: job.src_cohort,
                        bbmc_ms: 0.0,
                        cand_len: job.candidates.len() as u32,
                        timed_out: true,
                        skipped_too_large: false,
                        pre_extra_hash: job.pre_extra_hash,
                        pre_extra_drift: job.pre_extra_drift,
                        pre_extra_ooh: job.pre_extra_ooh,
                        ml_features: job.ml_features,
                        pred_hard_prob: job.pred_hard_prob,
                        upgrade_code: None,
                        alt_codes: Vec::new(),
                    });
                    break;
                }
                let cand_len = job.candidates.len() as u32;
                let clq = solve_snap_back_budgeted(
                    &job.candidates,
                    max_ov,
                    job.k_hole,
                    6,
                    node_budget,
                    time_ms,
                    max_bbmc_cands,
                    Some(if stop_requested() { stop_flag() } else { &abort_c }),
                );
                let upgrade_code = clq.upgrade.map(|up| {
                    let mut full = job.valid_base.clone();
                    full.extend_from_slice(&up);
                    full.sort_unstable();
                    full
                });
                let alt_codes: Vec<Vec<u32>> = clq
                    .alt_cliques
                    .into_iter()
                    .map(|(_, alt)| {
                        let mut full = job.valid_base.clone();
                        full.extend_from_slice(&alt);
                        full.sort_unstable();
                        full
                    })
                    .collect();
                let _ = tx_c.send(SnapOutcome {
                    base_hash: job.base_hash,
                    src_regime: job.src_regime,
                    src_cohort: job.src_cohort,
                    bbmc_ms: clq.elapsed_ms,
                    cand_len,
                    timed_out: clq.timed_out,
                    skipped_too_large: clq.skipped_too_large,
                    pre_extra_hash: job.pre_extra_hash,
                    pre_extra_drift: job.pre_extra_drift,
                    pre_extra_ooh: job.pre_extra_ooh,
                    ml_features: job.ml_features,
                    pred_hard_prob: job.pred_hard_prob,
                    upgrade_code,
                    alt_codes,
                });
            }
        }));
    }
    drop(res_tx);

    let t0 = Instant::now();
    let deadline = t0 + Duration::from_secs_f64(cfg.seconds);
    let mut hb = HeartbeatTimer::new(cfg.report_sec);
    let mut ckpt_timer = HeartbeatTimer::new(cfg.checkpoint_sec);

    let prev_elapsed_sec = loaded_ckpt.as_ref().map_or(0.0, |c| c.elapsed_sec);
    let mut total_moves = loaded_ckpt.as_ref().map_or(0u64, |c| c.total_moves);
    let mut gpu_modeb_ms = loaded_ckpt.as_ref().map_or(0f64, |c| c.gpu_modeb_ms);
    let mut gpu_scan_ms = loaded_ckpt.as_ref().map_or(0f64, |c| c.gpu_scan_ms);
    let mut best_snap_p1 = loaded_ckpt
        .as_ref()
        .map_or_else(CoherentSnapshot::default, |c| c.best_snap_p1.clone());
    let mut best_snap_p2 = loaded_ckpt
        .as_ref()
        .map_or_else(CoherentSnapshot::default, |c| c.best_snap_p2.clone());
    let mut best_ecw_p1: (u32, u32) = if best_snap_p1.present {
        (best_snap_p1.strict_e, best_snap_p1.conf_words)
    } else {
        (u32::MAX, u32::MAX)
    };
    let mut best_ecw_p2: (u32, u32) = if best_snap_p2.present {
        (best_snap_p2.strict_e, best_snap_p2.conf_words)
    } else {
        (u32::MAX, u32::MAX)
    };

    let mut snap_submitted = loaded_ckpt.as_ref().map_or(0u64, |c| c.snap_submitted);
    let mut snap_completed = loaded_ckpt.as_ref().map_or(0u64, |c| c.snap_completed);
    let mut snap_overflows = loaded_ckpt.as_ref().map_or(0u64, |c| c.snap_overflows);
    let mut snap_too_large = loaded_ckpt.as_ref().map_or(0u64, |c| c.snap_too_large);
    let mut snap_regrows = loaded_ckpt.as_ref().map_or(0u64, |c| c.snap_regrows);
    let mut snap_timeouts = loaded_ckpt.as_ref().map_or(0u64, |c| c.snap_timeouts);
    let mut snap_novel_hits = loaded_ckpt.as_ref().map_or(0u64, |c| c.snap_novel_hits);
    let mut snap_escape_hits = loaded_ckpt.as_ref().map_or(0u64, |c| c.snap_escape_hits);
    let mut snap_record_hits = loaded_ckpt.as_ref().map_or(0u64, |c| c.snap_record_hits);
    let mut feedback_injections = loaded_ckpt.as_ref().map_or(0u64, |c| c.feedback_injections);
    let mut zero_e_record_hits = loaded_ckpt.as_ref().map_or(0u64, |c| c.zero_e_record_hits);
    let mut total_duplicates_seen = loaded_ckpt.as_ref().map_or(0u64, |c| c.total_duplicates_seen);

    let mut max_valid_drift = loaded_ckpt.as_ref().map_or(0usize, |c| c.max_valid_drift);
    let mut max_valid_out_of_hull = loaded_ckpt.as_ref().map_or(0usize, |c| c.max_valid_out_of_hull);
    let mut max_melted_base_drift = loaded_ckpt.as_ref().map_or(0usize, |c| c.max_melted_base_drift);
    let mut best_valid_size = loaded_ckpt.as_ref().map_or(base_record_m, |c| c.best_valid_size);
    let mut best_valid_code = loaded_ckpt
        .as_ref()
        .map_or_else(|| ref_seed_code.to_vec(), |c| c.best_valid_code.clone());
    let mut best_valid_ooh = loaded_ckpt.as_ref().map_or(0usize, |c| c.best_valid_ooh);
    let mut best_valid_nm4 = analyze_structure(&best_valid_code, &hull).non_mod4_pairs;
    let mut record_paths: Vec<PathBuf> = Vec::new();

    // H2/N6: `completed_snapped` records finished bases OR bases that exhausted max retries (2).
    const MAX_SNAP_RETRIES: u8 = 2;
    let mut completed_snapped: HashSet<u64> = loaded_ckpt
        .as_ref()
        .map(|c| c.completed_snapped.iter().copied().collect())
        .unwrap_or_else(|| HashSet::with_capacity(16_384));
    let mut snap_retries: HashMap<u64, u8> = HashMap::with_capacity(1024);
    let mut inflight_snapped: HashSet<u64> = HashSet::with_capacity(64);
    // Avoid re-fetching unchanged `(isl, best=true)` snapshots every round so Snap-Back explores
    // fresh islands down the sorted list with zero wasted D2H transfers.
    let mut fetched_best_sig: HashMap<usize, (u32, u32, u32)> = HashMap::with_capacity(cfg.islands);
    let mut seen_valid_hashes: HashSet<u64> = loaded_ckpt
        .as_ref()
        .map(|c| c.seen_valid_hashes.iter().copied().collect())
        .unwrap_or_else(|| HashSet::with_capacity(16_384));
    seen_valid_hashes.insert(seed_hash);
    let mut saved_record_hashes: HashSet<u64> = loaded_ckpt
        .as_ref()
        .map(|c| c.saved_record_hashes.iter().copied().collect())
        .unwrap_or_default();
    drop(loaded_ckpt);

    let mut last_ckpt_best_m = best_valid_size;
    let mut last_ckpt_ooh = max_valid_out_of_hull;
    let swaps_per_move = (p.w * (p.n - p.w)) as u64;

    // Optional structured run-dir telemetry writer (zero cost when --run-dir is not set).
    let hull_is_full = hull.dim >= (p.n as usize).saturating_sub(1);
    let seed_stats = analyze_structure(ref_seed_code, &hull);
    let seed_dist_json = dist_hist_json(&seed_stats.dist_hist);
    let mut seen_dist_sigs: HashSet<String> = HashSet::new();
    seen_dist_sigs.insert(seed_dist_json.clone());
    let mut tel = if let Some(ref rdir) = cfg.run_dir {
        let meta = RunMeta {
            run_id: String::new(),
            label: cfg.label.clone(),
            mode: "mode-b".into(),
            n: p.n,
            d: p.d,
            w: p.w,
            base_record_m,
            target_m,
            islands: cfg.islands,
            budget_sec: cfg.seconds,
            seed_path: cfg.seed_path.clone(),
            seed_sha256: cfg.seed_sha256.clone(),
            seed_hash,
            seed_hull_dim: hull.dim,
            seed_linear_rank: hull.linear_rank,
            argv: cfg.argv.clone(),
            started_utc: String::new(),
            resumed_count: 0,
        };
        Some(RunTelemetryWriter::open(
            rdir,
            meta,
            cfg.metrics_sec,
            cfg.resume_path.is_some(),
        )?)
    } else {
        None
    };

    let mut isl_injected = vec![false; cfg.islands];
    let mut regime_snap_tries = [0u64; 4];
    let mut regime_novel_hits = [0u64; 4];
    let mut regime_escape_hits = [0u64; 4];
    let mut cohort_snap_tries = vec![0u64; n_cohorts];
    let mut cohort_novel_hits = vec![0u64; n_cohorts];
    let mut cohort_escape_hits = vec![0u64; n_cohorts];
    let pt_pairs = pt_rungs.saturating_sub(1);
    let mut pt_rung_attempts = vec![0u64; pt_pairs];
    let mut pt_rung_accepts = vec![0u64; pt_pairs];
    let mut pt_round_ctr = 0usize;
    let mut pt_phase = resumed_pt_phase;
    let mut pt_reg_attempts = [0u64; 4];
    let mut pt_reg_accepts = [0u64; 4];
    let mut pt_pair_attempts = vec![vec![0u64; pt_pairs]; 4];
    let mut pt_pair_accepts = vec![vec![0u64; pt_pairs]; 4];
    let mut pt_tune_cycles = 0usize;
    let mut barrier_breaker_sweeps = 0u64;
    let mut ml_ctrl = CwcMlController::new(cohort_names.clone());
    let mut cohort_best_m: Vec<usize> = vec![0; n_cohorts];
    let mut pending_climb_injections: Vec<(usize, Vec<u32>)> = Vec::new();
    let mut recent_bbmc_ms: Vec<f64> = Vec::with_capacity(512);
    let mut recent_cand_len: Vec<u32> = Vec::with_capacity(512);
    let mut prev_tel_wall = t0;
    let mut prev_tel_moves = total_moves;
    let mut prev_tel_modeb_ms = gpu_modeb_ms;
    let mut prev_tel_scan_ms = gpu_scan_ms;
    let mut warned_ovf = false;
    let mut warned_to = false;
    let mut last_meta_for_tel: Vec<ModeBIslandMeta> = init_meta.clone();

    if let Some(ref mut tw) = tel {
        let best_st = analyze_structure(&best_valid_code, &hull);
        let (ts, epoch) = utc_now_iso_and_epoch();
        let spec = format!(
            "{{\"ts\":\"{ts}\",\"ts_epoch\":{epoch},\"n\":{},\"d\":{},\"w\":{},\"seed_m\":{base_record_m},\"best_m\":{},\"seed_non_mod4_pairs\":{},\"best_non_mod4_pairs\":{},\"seed_dist_hist\":{seed_dist_json},\"best_dist_hist\":{},\"islands\":[]}}",
            p.n,
            p.d,
            p.w,
            best_valid_code.len(),
            seed_stats.non_mod4_pairs,
            best_st.non_mod4_pairs,
            dist_hist_json(&best_st.dist_hist),
        );
        tw.write_spectrum_atomic(&spec);
    }

    // N7: Async Mode B execution pipeline!
    // Launch round 0 asynchronously; while the GPU runs round r+1 on `modeb.stream`, the host
    // drains BBMC results, verifies codes, runs O(M^2) vertex-cover stripping, and queues Snap-Back
    // scans/jobs. Between `step_wait` and `step_async` only tiny D2H/H2D island copies occur (~30 us).
    let mut pending_injections: Vec<Vec<u32>> = Vec::new();
    let mut step_inflight = false;
    if Instant::now() < deadline && !stop_requested() {
        modeb.step_async(cfg.steps_per_round)?;
        step_inflight = true;
    }

    while step_inflight {
        let (mut last_meta, any_zero, ms) = modeb.step_wait()?;
        step_inflight = false;
        gpu_modeb_ms += ms as f64;
        total_moves += (cfg.islands * cfg.steps_per_round) as u64;
        pt_round_ctr += 1;

        // Feed live per-cohort minimum GPU energy into ML bandit so stalled high-E cohorts
        // never steal UCB exploration weight from active low-E cohorts.
        {
            let mut coh_min_e = vec![u32::MAX; n_cohorts.max(1)];
            for (isl, m_i) in last_meta.iter().enumerate() {
                let cid = island_cohort[isl].min(coh_min_e.len() - 1);
                let e_eff = m_i.best_strict_e.min(m_i.cur_strict_e);
                if e_eff < coh_min_e[cid] {
                    coh_min_e[cid] = e_eff;
                }
            }
            ml_ctrl.update_cohort_min_e(&coh_min_e);
        }

        // ---- Brief synchronous GPU boundary (only fast D2H/H2D island/meta copies, ZERO CPU O(M^2)!) ----

        // 0. Phase 3 Parallel Tempering: alternating even/odd Metropolis replica exchange across
        //    adjacent rungs in every temperature ladder. Swaps ONLY lightweight temp metadata
        //    (ZERO codeword memory copies!).
        if pt_enabled && pt_round_ctr % cfg.pt_every == 0 && !ladders.is_empty() {
            let start_r = pt_phase & 1;
            pt_phase = pt_phase.wrapping_add(1);
            let mut any_swap = false;
            for (lid, ladder) in ladders.iter_mut().enumerate() {
                let reg = ladder_regime[lid];
                if !pt_regime_exchanges(reg) {
                    continue;
                }
                let mut r = start_r;
                while r + 1 < ladder.len() {
                    let ia = ladder[r];
                    let ib = ladder[r + 1];
                    let t_a = last_meta[ia].temp_base as f64;
                    let t_b = last_meta[ib].temp_base as f64;
                    // M-1: exchange on the exact energy the move kernel samples (soft = strict x16
                    // + margin per kissing pair on margin ladders; equal to strict otherwise).
                    let e_a = last_meta[ia].cur_soft_e as f64;
                    let e_b = last_meta[ib].cur_soft_e as f64;
                    let prob = pt_accept_prob(t_a, t_b, e_a, e_b);
                    pt_rung_attempts[r] += 1;
                    pt_reg_attempts[reg] += 1;
                    pt_pair_attempts[reg][r] += 1;
                    let u = ((rng.next_u64() >> 11) as f64) / ((1u64 << 53) as f64);
                    if u < prob {
                        let tmp_tb = last_meta[ia].temp_base;
                        let tmp_tr = last_meta[ia].temp_reheat;
                        last_meta[ia].temp_base = last_meta[ib].temp_base;
                        last_meta[ia].temp_reheat = last_meta[ib].temp_reheat;
                        last_meta[ib].temp_base = tmp_tb;
                        last_meta[ib].temp_reheat = tmp_tr;
                        ladder.swap(r, r + 1);
                        pt_rung_accepts[r] += 1;
                        pt_reg_accepts[reg] += 1;
                        pt_pair_accepts[reg][r] += 1;
                        any_swap = true;
                    }
                    r += 2;
                }
            }
            // Per-regime Robbins-Monro temperature scale (every 20 exchange cycles). Rung
            // temperatures are rewritten as base_ladder[r] * scale (ladder islands only), so
            // repeated tuning can neither drift nor collapse rungs (I-3).
            pt_tune_cycles += 1;
            let mut tuned_temps = false;
            if cfg.pt_pinned && pt_tune_cycles >= 20 {
                // `--pt-ladder pinned`: per-pair Robbins-Monro gap tuning, cold end fixed.
                pt_tune_cycles = 0;
                for reg in 0..4 {
                    if pt_reg_attempts[reg] < 200 {
                        continue;
                    }
                    pt_reg_attempts[reg] = 0;
                    pt_reg_accepts[reg] = 0;
                    let mut changed = false;
                    for r in 0..pt_pairs {
                        let att = pt_pair_attempts[reg][r];
                        if att < 25 {
                            continue;
                        }
                        let acc = pt_pair_accepts[reg][r] as f64 / att as f64;
                        pt_pair_attempts[reg][r] = 0;
                        pt_pair_accepts[reg][r] = 0;
                        if let Some(g) = pt_gap_step(pt_gaps[reg][r], pt_design_gap[reg], acc) {
                            pt_gaps[reg][r] = g;
                            changed = true;
                        }
                    }
                    if changed {
                        let temps = pt_ladder_temps(pt_ln_t0[reg], &pt_gaps[reg]);
                        for (lid, ladder) in ladders.iter().enumerate() {
                            if ladder_regime[lid] != reg {
                                continue;
                            }
                            for (r, &isl) in ladder.iter().enumerate() {
                                last_meta[isl].temp_base = temps[r];
                                last_meta[isl].temp_reheat = temps[r];
                            }
                        }
                        ml_ctrl.pt_updates += 1;
                        tuned_temps = true;
                    }
                }
                ml_ctrl.pt_t_scale = pt_hot_scale(&pt_ln_t0, &pt_gaps, &pt_design_gap, pt_rungs);
            }
            if !cfg.pt_pinned && pt_tune_cycles >= 20 {
                pt_tune_cycles = 0;
                for reg in 0..4 {
                    if pt_reg_attempts[reg] < 200 {
                        continue;
                    }
                    let acc = pt_reg_accepts[reg] as f64 / pt_reg_attempts[reg] as f64;
                    pt_reg_attempts[reg] = 0;
                    pt_reg_accepts[reg] = 0;
                    if let Some(ns) = pt_scale_step(pt_scale[reg], acc) {
                        pt_scale[reg] = ns;
                        for (lid, ladder) in ladders.iter().enumerate() {
                            if ladder_regime[lid] != reg {
                                continue;
                            }
                            for (r, &isl) in ladder.iter().enumerate() {
                                let t = (ladder_base_t[lid][r] as f64 * ns) as f32;
                                last_meta[isl].temp_base = t;
                                last_meta[isl].temp_reheat = t;
                            }
                        }
                        ml_ctrl.pt_updates += 1;
                        tuned_temps = true;
                    }
                }
                let active: Vec<f64> = (0..4).filter(|&g| pt_regime_exchanges(g)).map(|g| pt_scale[g]).collect();
                ml_ctrl.pt_t_scale = active.iter().sum::<f64>() / active.len().max(1) as f64;
            }
            if any_swap || tuned_temps {
                modeb.update_meta(&last_meta)?;
            }
        }

        // 1b. Phase-4 Sub-record cohort climbing injections: seed each climbing non-base cohort's
        //     worst island with its newly climbed valid packing augmented to target_m!
        if !pending_climb_injections.is_empty() {
            let mut climb_used: HashSet<usize> = HashSet::new();
            for (coh_id, valid_code) in pending_climb_injections.drain(..) {
                if let Some((worst_isl, _)) = last_meta
                    .iter()
                    .enumerate()
                    .filter(|(isl, _)| island_cohort[*isl] == coh_id && !climb_used.contains(isl))
                    .max_by_key(|(_, m_i)| (m_i.cur_conf_words, m_i.stall))
                {
                    climb_used.insert(worst_isl);
                    // M-4: exact min-E cavity augmentation of the climbed packing.
                    let (mut aug, _add_e, fb) =
                        augment_to_target_best(&valid_code, p, target_m, Some(&scanner), &mut rng);
                    if let Some(why) = fb {
                        eprintln!("climb injection: exact cavity augmentation fell back to random greedy ({why})");
                    }
                    ensure_distinct_cw_set(p, &mut aug, target_m, &mut rng);
                    let mut reset_m = last_meta[worst_isl];
                    reset_m.initialized = 0;
                    reset_m.step = 0;
                    reset_m.cur_strict_e = 0;
                    reset_m.stall = 0;
                    reset_m.best_strict_e = u32::MAX;
                    reset_m.best_conf_words = u32::MAX;
                    reset_m.rng_state = rng.next_u64() | 1;
                    modeb.set_island(worst_isl, &aug, &reset_m)?;
                    last_meta[worst_isl] = reset_m;
                    isl_injected[worst_isl] = true;
                    fetched_best_sig.remove(&worst_isl);
                    ml_ctrl.climb_injects += 1;
                }
            }
        }

        // 1. N3: Apply queued winning Snap-Back feedback codes to DISTINCT worst islands!
        if !pending_injections.is_empty() {
            let mut injected_this_round: HashSet<usize> = HashSet::with_capacity(pending_injections.len() * 2);
            for mut fb_code in pending_injections.drain(..) {
                if let Some((worst_isl, _)) = last_meta
                    .iter()
                    .enumerate()
                    .filter(|(isl, _)| !injected_this_round.contains(isl))
                    .max_by_key(|(_, m_i)| (m_i.cur_conf_words, m_i.stall))
                {
                    injected_this_round.insert(worst_isl);
                    for _ in 0..4 {
                        let idx = rng.below(fb_code.len());
                        fb_code[idx] = random_bit_swaps(fb_code[idx], p, 1, &mut rng);
                    }
                    ensure_distinct_cw_set(p, &mut fb_code, target_m, &mut rng);
                    let mut reset_m = last_meta[worst_isl];
                    reset_m.initialized = 0;
                    reset_m.step = 0;
                    reset_m.cur_strict_e = 0;
                    reset_m.stall = 0;
                    reset_m.reheat_left = reset_m.reheat_steps / 2;
                    reset_m.best_strict_e = u32::MAX;
                    reset_m.best_conf_words = u32::MAX;
                    reset_m.rng_state = rng.next_u64() | 1;
                    modeb.set_island(worst_isl, &fb_code, &reset_m)?;
                    last_meta[worst_isl] = reset_m;
                    isl_injected[worst_isl] = true;
                    fetched_best_sig.remove(&worst_isl);
                    feedback_injections += 1;
                }
            }
        }

        // 2. Immediate E == 0 record handling (rare breakthrough path).
        if any_zero > 0 {
            for (isl, m_i) in last_meta.iter().enumerate() {
                if m_i.best_strict_e == 0 {
                    let rec = modeb.get_island_code(isl, true)?;
                    assert_no_duplicates(&rec, "E==0_record")?;
                    if let Err(e) = verify_code(p, &rec) {
                        let (cpu_e, cpu_cw, _, _) = cpu_recompute_energy(p, &rec, m_i.strict_pow);
                        return Err(format!(
                            "E==0 best snapshot of island {isl} is invalid ({e}); gpu best_strict_e=0 vs cpu E={cpu_e} cw={cpu_cw}; meta={m_i:?}"
                        ));
                    }
                    let h = canonical_code_hash(&rec);
                    if saved_record_hashes.insert(h) {
                        zero_e_record_hits += 1;
                        let drift = seed_drift(&rec, &seed_set);
                        let ooh = hull.out_of_hull_count(&rec);
                        max_valid_drift = max_valid_drift.max(drift);
                        if ooh > max_valid_out_of_hull {
                            max_valid_out_of_hull = ooh;
                            let nm4 = analyze_structure(&rec, &hull).non_mod4_pairs;
                            emit_hull_escape(rec.len(), ooh, nm4, drift);
                            if let Some(ref mut tw) = tel {
                                tw.emit_event(
                                    "HULL_ESCAPE",
                                    &format!("Mode B E=0 valid M={} out_of_hull={ooh} non_mod4={nm4} drift={drift}", rec.len()),
                                    &format!("\"m\":{},\"out_of_hull\":{ooh},\"non_mod4\":{nm4},\"drift\":{drift}", rec.len()),
                                );
                            }
                        }
                        if rec.len() > best_valid_size {
                            best_valid_size = rec.len();
                            best_valid_ooh = ooh;
                            best_valid_code = rec.clone();
                            best_valid_nm4 = analyze_structure(&best_valid_code, &hull).non_mod4_pairs;
                        }
                        let rpath = cfg
                            .records_dir
                            .join(format!("{}_M{}_modeb_E0_{h:016x}.hex", cfg.label, rec.len()));
                        save_canonical_hex(&rpath, p, &rec)?;
                        emit_new_record(rec.len(), base_record_m, &rpath);
                        if let Some(ref mut tw) = tel {
                            tw.emit_event(
                                "NEW_RECORD",
                                &format!("Mode B E=0 record M={} (+{}) saved to {}", rec.len(), rec.len().saturating_sub(base_record_m), rpath.display()),
                                &format!("\"m\":{},\"base_m\":{base_record_m}", rec.len()),
                            );
                        }
                        record_paths.push(rpath);
                    }
                    let mut fresh = best_valid_code.clone();
                    for _ in 0..8 {
                        let idx = rng.below(fresh.len());
                        fresh[idx] = random_bit_swaps(fresh[idx], p, 2, &mut rng);
                    }
                    ensure_distinct_cw_set(p, &mut fresh, target_m, &mut rng);
                    let mut reset_m = *m_i;
                    reset_m.initialized = 0;
                    reset_m.step = 0;
                    reset_m.cur_strict_e = 0;
                    reset_m.stall = 0;
                    reset_m.reheat_left = reset_m.reheat_steps;
                    reset_m.best_strict_e = u32::MAX;
                    reset_m.best_conf_words = u32::MAX;
                    reset_m.rng_state = rng.next_u64() | 1;
                    modeb.set_island(isl, &fresh, &reset_m)?;
                }
            }
        }

        // 3. Pre-fetch coherent best snapshot words if (best_strict_e, best_conf_words) improved (M2).
        let mut best_isl_p1: Option<(u32, u32, usize)> = None;
        let mut best_isl_p2: Option<(u32, u32, usize)> = None;
        for (isl, m_i) in last_meta.iter().enumerate() {
            let key = (m_i.best_strict_e, m_i.best_conf_words);
            if m_i.strict_pow == 1 {
                if key < best_ecw_p1 && best_isl_p1.map_or(true, |(e, cw, _)| key < (e, cw)) {
                    best_isl_p1 = Some((m_i.best_strict_e, m_i.best_conf_words, isl));
                }
            } else if key < best_ecw_p2 && best_isl_p2.map_or(true, |(e, cw, _)| key < (e, cw)) {
                best_isl_p2 = Some((m_i.best_strict_e, m_i.best_conf_words, isl));
            }
        }
        let mut fetched_best_snaps: Vec<(u32, u32, u32, usize, Vec<u32>)> = Vec::with_capacity(2);
        if let Some((e_val, cw_val, isl)) = best_isl_p1 {
            fetched_best_snaps.push((1, e_val, cw_val, isl, modeb.get_island_code(isl, true)?));
        }
        if let Some((e_val, cw_val, isl)) = best_isl_p2 {
            fetched_best_snaps.push((2, e_val, cw_val, isl, modeb.get_island_code(isl, true)?));
        }

        // 4. Pre-fetch bounded Snap-Back candidate island codes using per-cohort stratification
        //    so low-E base-seed clones never starve out-of-hull neighbor/orbit cohorts, while
        //    prioritizing Phase-3 Low-Energy Barrier Breaker states (E <= 12) at the front!
        let mut prefetched_snap_words: Vec<(u8, u8, bool, u32, u32, Vec<u32>)> = Vec::new();
        if cfg.snap_per_round > 0 && cfg.snap_k_max > 0 {
            let cw_pre_cap = cfg.snap_k_max.saturating_mul(3);
            let mut per_coh: Vec<Vec<(u8, u32, u32, usize, bool)>> = vec![Vec::new(); n_cohorts.max(1)];
            for (isl, m_i) in last_meta.iter().enumerate() {
                let cid = island_cohort[isl].min(per_coh.len() - 1);
                if m_i.best_strict_e > 0 && (m_i.best_conf_words as usize) <= cw_pre_cap {
                    let sig = (m_i.best_strict_e, m_i.best_conf_words, m_i.step.saturating_sub(m_i.stall));
                    if fetched_best_sig.get(&isl).copied() != Some(sig) {
                        let prio = if m_i.best_strict_e <= 12 { 0u8 } else { 1u8 };
                        per_coh[cid].push((prio, m_i.best_conf_words, m_i.best_strict_e, isl, true));
                    }
                }
                if m_i.cur_strict_e > 0
                    && m_i.cur_strict_e != m_i.best_strict_e
                    && (m_i.cur_conf_words as usize) <= cw_pre_cap
                {
                    let prio = if m_i.cur_strict_e <= 12 { 0u8 } else { 1u8 };
                    per_coh[cid].push((prio, m_i.cur_conf_words, m_i.cur_strict_e, isl, false));
                }
            }
            for bucket in &mut per_coh {
                bucket.sort_unstable_by_key(|&(prio, cw, e, _, _)| (prio, e, cw));
            }
            let prefetch_cap = (cfg.snap_per_round * 2).max(n_cohorts);
            let mut selected: Vec<(u8, u32, u32, usize, bool)> = Vec::with_capacity(prefetch_cap);
            let mut taken_isl: HashSet<(usize, bool)> = HashSet::with_capacity(prefetch_cap * 2);
            // Round-robin pass 1: pick the single best eligible candidate from each cohort first.
            let rot = pt_round_ctr % per_coh.len();
            for offset in 0..per_coh.len() {
                if selected.len() >= prefetch_cap {
                    break;
                }
                let bucket = &per_coh[(rot + offset) % per_coh.len()];
                if let Some(&cand) = bucket.first()
                    && taken_isl.insert((cand.3, cand.4))
                {
                    selected.push(cand);
                }
            }
            // Pass 2: fill remaining prefetch slots using live ML `arm_shares` (UCB + GPU energy-gap)
            // so higher-ranked active cohorts receive proportionally more Snap-Back sweeps!
            if selected.len() < prefetch_cap {
                let arm_pcts: Vec<f64> = ml_ctrl.arm_shares().into_iter().map(|(_, pct)| pct).collect();
                let mut rest: Vec<(u8, u32, u32, usize, bool, f64)> = per_coh
                    .into_iter()
                    .enumerate()
                    .flat_map(|(cid, bucket)| {
                        let share = arm_pcts.get(cid).copied().unwrap_or(0.0);
                        bucket.into_iter().map(move |c| (c.0, c.1, c.2, c.3, c.4, share))
                    })
                    .filter(|c| !taken_isl.contains(&(c.3, c.4)))
                    .collect();
                rest.sort_by(|a, b| {
                    a.0.cmp(&b.0)
                        .then_with(|| b.5.total_cmp(&a.5))
                        .then_with(|| a.2.cmp(&b.2))
                        .then_with(|| a.1.cmp(&b.1))
                });
                for (prio, cw, e, isl, ub, _) in rest {
                    if selected.len() >= prefetch_cap {
                        break;
                    }
                    if taken_isl.insert((isl, ub)) {
                        selected.push((prio, cw, e, isl, ub));
                    }
                }
            }
            // Keep barrier-breaker candidates (prio == 0) at the front of the queue.
            selected.sort_unstable_by_key(|&(prio, cw, e, _, _)| (prio, e, cw));
            for &(prio, _, _, isl, use_best) in &selected {
                if use_best {
                    let m_i = &last_meta[isl];
                    fetched_best_sig.insert(
                        isl,
                        (m_i.best_strict_e, m_i.best_conf_words, m_i.step.saturating_sub(m_i.stall)),
                    );
                }
                let reg = island_regime[isl] as u8;
                let coh = (island_cohort[isl] as u8).min(n_cohorts.saturating_sub(1) as u8);
                let m_snap = &last_meta[isl];
                let e_snap = if use_best { m_snap.best_strict_e } else { m_snap.cur_strict_e };
                let cw_snap = if use_best { m_snap.best_conf_words } else { m_snap.cur_conf_words };
                prefetched_snap_words.push((reg, coh, prio == 0, e_snap, cw_snap, modeb.get_island_code(isl, use_best)?));
            }
        }

        // 5. Periodic/breakthrough GPU state dump (if due) BEFORE launching next async batch.
        let breakthrough =
            best_valid_size > last_ckpt_best_m || max_valid_out_of_hull > last_ckpt_ooh;
        let dumped_for_ckpt = if cfg.checkpoint_path.is_some() && (breakthrough || ckpt_timer.due())
        {
            Some((modeb.dump_state()?, modeb.dump_word_wt()?))
        } else {
            None
        };

        // 6. N7: IMMEDIATELY launch next Mode B GPU batch asynchronously before doing host work!
        if Instant::now() < deadline && !stop_requested() {
            modeb.step_async(cfg.steps_per_round)?;
            step_inflight = true;
        }

        // ---- Host & Scanner work overlapped with the running RTX 4090 Mode B kernel! ----

        // Write checkpoint disk I/O overlapped with GPU!
        if let (Some(cpath), Some(((codes, best_codes, tabu_rings, word_tabus, meta), word_wt))) =
            (&cfg.checkpoint_path, dumped_for_ckpt)
        {
            let ck = ModeBCheckpoint {
                n_islands: cfg.islands,
                target_m,
                codes,
                best_codes,
                tabu_rings,
                word_tabus,
                meta,
                host_rng_state: rng.state(),
                completed_snapped: completed_snapped.iter().copied().collect(),
                seen_valid_hashes: seen_valid_hashes.iter().copied().collect(),
                saved_record_hashes: saved_record_hashes.iter().copied().collect(),
                best_valid_code: best_valid_code.clone(),
                best_valid_ooh,
                best_valid_size,
                best_snap_p1: best_snap_p1.clone(),
                best_snap_p2: best_snap_p2.clone(),
                elapsed_sec: prev_elapsed_sec + t0.elapsed().as_secs_f64(),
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
                pt_ladders: ladders.iter().flatten().map(|&i| i as u32).collect(),
                pt_scale: if cfg.pt_pinned { pt_state_encode(&pt_ln_t0, &pt_gaps) } else { pt_scale.to_vec() },
                pt_phase: pt_phase as u64,
            };
            ck.save_atomic(cpath, p, seed_hash)?;
            if let Some(ref mut tw) = tel {
                tw.emit_event(
                    "CHECKPOINT_SAVED",
                    &format!("Checkpoint saved to {}", cpath.display()),
                    &format!("\"best_m\":{best_valid_size},\"out_of_hull\":{max_valid_out_of_hull}"),
                );
            }
            last_ckpt_best_m = best_valid_size;
            last_ckpt_ooh = max_valid_out_of_hull;
        }

        // Analyze fetched best snapshots on CPU while GPU runs.
        for (pow_v, e_val, cw_val, isl, words) in fetched_best_snaps {
            let st = analyze_structure(&words, &hull);
            total_duplicates_seen += st.duplicates as u64;
            assert_no_duplicates(&words, &format!("best_snap_p{pow_v}_isl{isl}"))?;
            let (_, stripped) = strip_conflict_vertex_cover(p, &words, &mut rng)?;
            let (dst_snap, dst_ecw) = if pow_v == 1 {
                (&mut best_snap_p1, &mut best_ecw_p1)
            } else {
                (&mut best_snap_p2, &mut best_ecw_p2)
            };
            let was_init = dst_ecw.0 != u32::MAX;
            let strictly_lower_e = e_val < dst_ecw.0;
            *dst_ecw = (e_val, cw_val);
            *dst_snap = CoherentSnapshot {
                present: true,
                strict_pow: pow_v,
                strict_e: e_val,
                conf_words: cw_val,
                vc_size: stripped.len(),
                drift_vs_seed: seed_drift(&words, &seed_set),
                out_of_hull: st.out_of_hull,
                non_mod4_pairs: st.non_mod4_pairs,
                duplicates: st.duplicates,
            };
            if was_init && strictly_lower_e {
                emit_new_best_e(target_m, pow_v, e_val, cw_val, stripped.len(), st.out_of_hull);
                if let Some(ref mut tw) = tel {
                    tw.emit_event(
                        "NEW_BEST_E",
                        &format!("M_target={target_m} (p={pow_v}) E={e_val} cw={cw_val} vc={} hull_out={}", stripped.len(), st.out_of_hull),
                        &format!("\"strict_pow\":{pow_v},\"e\":{e_val},\"cw\":{cw_val},\"vc\":{},\"out_of_hull\":{}", stripped.len(), st.out_of_hull),
                    );
                }
            }
        }

        // Drain completed CPU BBMC Snap-Back outcomes while GPU runs!
        while let Ok(out) = res_rx.try_recv() {
            inflight_snapped.remove(&out.base_hash);
            snap_completed += 1;
            let reg_i = (out.src_regime as usize).min(3);
            let coh_i = (out.src_cohort as usize).min(n_cohorts.saturating_sub(1));
            regime_snap_tries[reg_i] += 1;
            cohort_snap_tries[coh_i] += 1;
            if out.bbmc_ms > 0.0 {
                if recent_bbmc_ms.len() >= 512 {
                    recent_bbmc_ms.remove(0);
                }
                recent_bbmc_ms.push(out.bbmc_ms);
            }
            if out.cand_len > 0 {
                if recent_cand_len.len() >= 512 {
                    recent_cand_len.remove(0);
                }
                recent_cand_len.push(out.cand_len);
            }
            if out.skipped_too_large {
                snap_too_large += 1;
                completed_snapped.insert(out.base_hash);
                let obs = HoleObservation {
                    features: out.ml_features,
                    cohort_id: coh_i,
                    base_hash: out.base_hash,
                    bbmc_ms: out.bbmc_ms,
                    cand_len: out.cand_len as usize,
                    timed_out: false,
                    too_large: true,
                    reward: -0.05,
                    pred_hard_prob: out.pred_hard_prob,
                };
                if let Some(rep) = ml_ctrl.observe(obs) {
                    if let Some(ref mut tw) = tel {
                        let (ts_s, ts_e) = utc_now_iso_and_epoch();
                        let line = refit_report_jsonl(&ts_s, ts_e as u64, prev_elapsed_sec + t0.elapsed().as_secs_f64(), &rep);
                        tw.append_ml_refit(&line);
                    }
                }
                continue;
            }
            if out.timed_out {
                snap_timeouts += 1;
                // N6: Bounded retry counter so workers never spin forever on one hard base!
                let cnt = snap_retries.entry(out.base_hash).or_insert(0);
                *cnt = cnt.saturating_add(1);
                if *cnt >= MAX_SNAP_RETRIES {
                    completed_snapped.insert(out.base_hash);
                }
            } else {
                completed_snapped.insert(out.base_hash);
            }

            let mut ml_reward = 0.0f64;
            if let Some(full) = out.upgrade_code {
                ml_reward = 1.0;
                verify_code(p, &full)?;
                let h = canonical_code_hash(&full);
                if saved_record_hashes.insert(h) {
                    snap_record_hits += 1;
                    let drift = seed_drift(&full, &seed_set);
                    let ooh = hull.out_of_hull_count(&full);
                    max_valid_drift = max_valid_drift.max(drift);
                    if ooh > max_valid_out_of_hull {
                        max_valid_out_of_hull = ooh;
                        let nm4 = analyze_structure(&full, &hull).non_mod4_pairs;
                        emit_hull_escape(full.len(), ooh, nm4, drift);
                        if let Some(ref mut tw) = tel {
                            tw.emit_event(
                                "HULL_ESCAPE",
                                &format!("Snap-Back record M={} out_of_hull={ooh} non_mod4={nm4} drift={drift}", full.len()),
                                &format!("\"m\":{},\"out_of_hull\":{ooh},\"non_mod4\":{nm4},\"drift\":{drift}", full.len()),
                            );
                        }
                    }
                    if full.len() > best_valid_size
                        || (full.len() == best_valid_size
                            && (ooh, drift) > (best_valid_ooh, seed_drift(&best_valid_code, &seed_set)))
                    {
                        best_valid_size = full.len();
                        best_valid_ooh = ooh;
                        best_valid_code = full.clone();
                        best_valid_nm4 = analyze_structure(&best_valid_code, &hull).non_mod4_pairs;
                    }
                    let rpath = cfg.records_dir.join(format!(
                        "{}_M{}_snap_{h:016x}.hex",
                        cfg.label,
                        full.len()
                    ));
                    save_canonical_hex(&rpath, p, &full)?;
                    emit_new_record(full.len(), base_record_m, &rpath);
                    if let Some(ref mut tw) = tel {
                        tw.emit_event(
                            "NEW_RECORD",
                            &format!("Snap-Back record M={} (+{}) saved to {}", full.len(), full.len().saturating_sub(base_record_m), rpath.display()),
                            &format!("\"m\":{},\"base_m\":{base_record_m}", full.len()),
                        );
                    }
                    record_paths.push(rpath);
                    pending_injections.push(full);
                }
            } else {
                // N2: Strict pre-extra base check — reject self-reconstructions and require strict
                // novelty gain. When `hull_dim >= n - 1` (`ooh` is vacuous), rank by
                // `(novel_dist_hist, drift)` instead of `(ooh, drift)`!
                let mut best_alt: Option<(usize, usize, usize, Vec<u32>)> = None;
                for full in out.alt_codes {
                    if verify_code(p, &full).is_err() {
                        continue;
                    }
                    let h = canonical_code_hash(&full);
                    if h == out.pre_extra_hash || !seen_valid_hashes.insert(h) {
                        continue;
                    }
                    let drift = seed_drift(&full, &seed_set);
                    let st = analyze_structure(&full, &hull);
                    let ooh = st.out_of_hull;
                    let dsig = dist_hist_json(&st.dist_hist);
                    let novel_dist = seen_dist_sigs.insert(dsig);
                    let is_novel = if hull_is_full {
                        novel_dist || drift > out.pre_extra_drift
                    } else {
                        novel_dist || (ooh, drift) > (out.pre_extra_ooh, out.pre_extra_drift)
                    };
                    if is_novel {
                        snap_novel_hits += 1;
                        regime_novel_hits[reg_i] += 1;
                        cohort_novel_hits[coh_i] += 1;
                        if ooh > out.pre_extra_ooh || (hull_is_full && novel_dist) {
                            snap_escape_hits += 1;
                            regime_escape_hits[reg_i] += 1;
                            cohort_escape_hits[coh_i] += 1;
                        }
                        max_valid_drift = max_valid_drift.max(drift);
                        if novel_dist {
                            let bpath = cfg.out_dir.join(format!(
                                "{}_basin_M{}_drift{}_{h:016x}.hex",
                                cfg.label,
                                full.len(),
                                drift
                            ));
                            let _ = save_canonical_hex(&bpath, p, &full);
                            if let Some(ref mut tw) = tel {
                                tw.emit_event(
                                    "NEW_BASIN",
                                    &format!(
                                        "Non-isomorphic valid M={} basin (dist_sigs={}) drift={} ooh={} non_mod4={}",
                                        full.len(),
                                        seen_dist_sigs.len(),
                                        drift,
                                        ooh,
                                        st.non_mod4_pairs,
                                    ),
                                    &format!("\"m\":{},\"drift\":{drift},\"ooh\":{ooh},\"dist_sigs\":{}", full.len(), seen_dist_sigs.len()),
                                );
                            }
                        }
                        if ooh > max_valid_out_of_hull {
                            max_valid_out_of_hull = ooh;
                            let nm4 = st.non_mod4_pairs;
                            emit_hull_escape(full.len(), ooh, nm4, drift);
                            if let Some(ref mut tw) = tel {
                                tw.emit_event(
                                    "HULL_ESCAPE",
                                    &format!("Snap-Back valid M={} out_of_hull={ooh} non_mod4={nm4} drift={drift}", full.len()),
                                    &format!("\"m\":{},\"out_of_hull\":{ooh},\"non_mod4\":{nm4},\"drift\":{drift}", full.len()),
                                );
                            }
                        }
                        let rank_key = if hull_is_full {
                            (0usize, usize::from(novel_dist), drift)
                        } else {
                            (ooh, usize::from(novel_dist), drift)
                        };
                        let cur_best_key = if hull_is_full {
                            (0usize, 0usize, seed_drift(&best_valid_code, &seed_set))
                        } else {
                            (best_valid_ooh, 0usize, seed_drift(&best_valid_code, &seed_set))
                        };
                        if full.len() >= best_valid_size && rank_key > cur_best_key {
                            best_valid_size = full.len();
                            best_valid_ooh = ooh;
                            best_valid_code = full.clone();
                            best_valid_nm4 = st.non_mod4_pairs;
                        }
                        if best_alt
                            .as_ref()
                            .map_or(true, |&(bo, bn, bd, _)| rank_key > (bo, bn, bd))
                        {
                            best_alt = Some((rank_key.0, rank_key.1, rank_key.2, full));
                        }
                    }
                }
                if let Some((_, bn, _, win_code)) = best_alt {
                    ml_reward = if bn > 0 { 0.85 } else { 0.6 };
                    pending_injections.push(win_code);
                }
            }

            let obs = HoleObservation {
                features: out.ml_features,
                cohort_id: coh_i,
                base_hash: out.base_hash,
                bbmc_ms: out.bbmc_ms,
                cand_len: out.cand_len as usize,
                timed_out: out.timed_out,
                too_large: out.skipped_too_large,
                reward: if out.timed_out { ml_reward - 0.05 } else { ml_reward },
                pred_hard_prob: out.pred_hard_prob,
            };
            if let Some(rep) = ml_ctrl.observe(obs) {
                if let Some(ref mut tw) = tel {
                    let (ts_s, ts_e) = utc_now_iso_and_epoch();
                    let line = refit_report_jsonl(&ts_s, ts_e as u64, prev_elapsed_sec + t0.elapsed().as_secs_f64(), &rep);
                    tw.append_ml_refit(&line);
                    if rep.refit_idx <= 3 || rep.refit_idx % 5 == 0 {
                        tw.emit_event(
                            "ML_REFIT",
                            &format!(
                                "Tier-{} refit #{}: R2={:.3} AUC={:.3} gate={} pt_scale={:.3}",
                                ml_ctrl.tier(),
                                rep.refit_idx,
                                rep.cost_r2,
                                rep.hard_auc,
                                rep.gate_open,
                                rep.pt_t_scale,
                            ),
                            &format!(
                                "\"refit_idx\":{},\"cost_r2\":{:.4},\"hard_auc\":{:.4},\"gate_open\":{}",
                                rep.refit_idx, rep.cost_r2, rep.hard_auc, rep.gate_open
                            ),
                        );
                    }
                }
            }
        }

        // Process pre-fetched Snap-Back candidates on CPU + Mode A scanner while GPU runs Mode B!
        let mut submitted_this_round = 0usize;
        for (src_regime, src_cohort, is_barrier_cand, e_snap, cw_snap, words) in prefetched_snap_words {
            if submitted_this_round >= cfg.snap_per_round
                || Instant::now() >= deadline
                || stop_requested()
            {
                break;
            }
            assert_no_duplicates(&words, "snap_candidate")?;
            let (base_stripped, stripped) = strip_conflict_vertex_cover(p, &words, &mut rng)?;
            let k_vc = stripped.len();
            if k_vc == 0 || k_vc > cfg.snap_k_max {
                continue;
            }
            // N2: Compute pre-extra base hash, drift, and out_of_hull BEFORE removing snap_extra_k!
            let pre_extra_hash = canonical_code_hash(&base_stripped);
            let pre_extra_drift = seed_drift(&base_stripped, &seed_set);
            let pre_extra_ooh = hull.out_of_hull_count(&base_stripped);
            if pre_extra_drift > max_melted_base_drift {
                max_melted_base_drift = pre_extra_drift;
            }

            // Phase 3 Low-Energy Barrier Breaker (E <= 12, vc <= 6):
            // Sweep small extra_k in {0, 4, 8, 12} to test if exact Mode A + BBMC snaps straight to M+1.
            let barrier_active = is_barrier_cand && k_vc <= 6;
            let extra_ks: Vec<usize> = if barrier_active {
                vec![0, 4, 8, 12]
            } else {
                vec![cfg.snap_extra_k]
            };

            let mut scored_neighbors: Option<Vec<(u32, usize)>> = None;
            let mut ready_jobs: Vec<(f64, bool, usize, SnapJob)> = Vec::with_capacity(extra_ks.len());
            for &ek in &extra_ks {
                if Instant::now() >= deadline || stop_requested() {
                    break;
                }
                let valid_base = if ek > 0 && base_stripped.len() > ek {
                    let scored = scored_neighbors.get_or_insert_with(|| {
                        let mut s: Vec<(u32, usize)> = base_stripped
                            .iter()
                            .enumerate()
                            .map(|(i, &w)| {
                                let max_o = stripped
                                    .iter()
                                    .map(|&sw| (w & sw).count_ones())
                                    .max()
                                    .unwrap_or(0);
                                (max_o, i)
                            })
                            .collect();
                        s.sort_unstable_by(|a, b| b.0.cmp(&a.0));
                        s
                    });
                    let mut drop_mask = vec![false; base_stripped.len()];
                    for &(_, idx) in scored.iter().take(ek) {
                        drop_mask[idx] = true;
                    }
                    base_stripped
                        .iter()
                        .enumerate()
                        .filter(|&(i, _)| !drop_mask[i])
                        .map(|(_, &w)| w)
                        .collect()
                } else {
                    base_stripped.clone()
                };

                let base_hash = canonical_code_hash(&valid_base);
                if completed_snapped.contains(&base_hash) || inflight_snapped.contains(&base_hash) {
                    continue;
                }
                if inflight_snapped.len() + ready_jobs.len() >= n_workers * 2 + 2 {
                    break;
                }
                let k_hole = target_m - valid_base.len();

                // H4: Dynamic scan_cap regrowth on overflow!
                let (scan, regrew) = scanner.scan_full_regrow(&valid_base, cfg.max_scan_cap)?;
                gpu_scan_ms += scan.kernel_ms as f64;
                snap_regrows += regrew as u64;
                if scan.overflowed {
                    snap_overflows += 1;
                    let cnt = snap_retries.entry(base_hash).or_insert(0);
                    *cnt = cnt.saturating_add(1);
                    if *cnt >= MAX_SNAP_RETRIES {
                        completed_snapped.insert(base_hash);
                    }
                    continue;
                }
                // N1: Hard BBMC candidate cap!
                if scan.words.len() > cfg.max_bbmc_cands {
                    snap_too_large += 1;
                    completed_snapped.insert(base_hash);
                    continue;
                }
                // Phase-4 Sub-record cohort climbing: for non-base cohorts (coh >= 2), even if
                // scan.words cannot reach base_record_m yet, greedily pack a strictly larger valid
                // out-of-hull code and feed it back into that cohort's worst island!
                let coh_idx = (src_cohort as usize).min(n_cohorts.saturating_sub(1));
                if coh_idx >= 2 && !scan.words.is_empty() && scan.words.len() < k_hole.saturating_sub(1) {
                    let climbed = greedy_climb_from_candidates(&valid_base, &scan.words, p.max_overlap());
                    if climbed.len() > cohort_best_m[coh_idx] && climbed.len() < base_record_m {
                        cohort_best_m[coh_idx] = climbed.len();
                        pending_climb_injections.push((coh_idx, climbed));
                    }
                    completed_snapped.insert(base_hash);
                    continue;
                }
                if scan.words.len() < k_hole.saturating_sub(1) {
                    completed_snapped.insert(base_hash);
                    continue;
                }

                let ml_features = ml_ctrl.build_features(
                    e_snap,
                    cw_snap,
                    k_vc,
                    ek,
                    k_hole,
                    target_m,
                    pre_extra_drift,
                    pre_extra_ooh,
                    0,
                    scan.words.len(),
                    coh_idx,
                    src_regime as usize,
                );
                let pred_hard_prob = ml_ctrl.predict_hard_prob(&ml_features);
                let ml_score = ml_ctrl.score_candidate(coh_idx, &ml_features);

                ready_jobs.push((
                    ml_score,
                    barrier_active,
                    ek,
                    SnapJob {
                        base_hash,
                        valid_base,
                        candidates: scan.words,
                        k_hole,
                        src_regime,
                        src_cohort,
                        pre_extra_hash,
                        pre_extra_drift,
                        pre_extra_ooh,
                        ml_features,
                        pred_hard_prob,
                    },
                ));
            }
            // Prioritize highest-utility / lowest-predicted-timeout holes first into bounded BBMC queue!
            ready_jobs.sort_by(|a, b| b.0.total_cmp(&a.0));
            let mut any_sent = false;
            for (_, b_act, ek, job) in ready_jobs {
                let bh = job.base_hash;
                match job_tx.try_send(job) {
                    Ok(()) => {
                        inflight_snapped.insert(bh);
                        snap_submitted += 1;
                        if b_act && ek > 0 {
                            barrier_breaker_sweeps += 1;
                        }
                        any_sent = true;
                    }
                    Err(mpsc::TrySendError::Full(_)) => {
                        break;
                    }
                    Err(mpsc::TrySendError::Disconnected(_)) => break,
                }
            }
            if any_sent {
                submitted_this_round += 1;
            }
        }

        last_meta_for_tel = last_meta;

        // Structured cwc-dash telemetry (strictly host-timer gated, overlapped with GPU kernel!).
        if let Some(ref mut tw) = tel {
            if tw.metrics_due() {
                let now_i = Instant::now();
                let dt_ms = now_i.duration_since(prev_tel_wall).as_secs_f64() * 1e3;
                let d_moves = total_moves.saturating_sub(prev_tel_moves);
                let d_modeb = (gpu_modeb_ms - prev_tel_modeb_ms).max(0.0);
                let d_scan = (gpu_scan_ms - prev_tel_scan_ms).max(0.0);
                // L-2: Mode B and scan kernels overlap (async pipeline), so busy time is the union,
                // bounded below by the larger of the two; the sum double-counts.
                let host_gap = (dt_ms - d_modeb.max(d_scan)).max(0.0);
                prev_tel_wall = now_i;
                prev_tel_moves = total_moves;
                prev_tel_modeb_ms = gpu_modeb_ms;
                prev_tel_scan_ms = gpu_scan_ms;

                let el = t0.elapsed().as_secs_f64();
                let cum_el = prev_elapsed_sec + el;
                let inst_mps = d_moves as f64 / (dt_ms / 1e3).max(1e-6);
                let gpu_pct = (100.0 * (d_modeb.max(d_scan) / dt_ms.max(1e-6))).clamp(0.0, 100.0);
                let tot_snaps = snap_submitted + snap_overflows + snap_too_large;
                let ovf_pct = if tot_snaps > 0 { 100.0 * snap_overflows as f64 / tot_snaps as f64 } else { 0.0 };
                let tl_pct = if tot_snaps > 0 { 100.0 * snap_too_large as f64 / tot_snaps as f64 } else { 0.0 };
                let to_pct = if snap_completed > 0 { 100.0 * snap_timeouts as f64 / snap_completed as f64 } else { 0.0 };

                if ovf_pct > 5.0 && !warned_ovf {
                    warned_ovf = true;
                    tw.emit_event("WARNING", &format!("Snap-Back overflow rate {ovf_pct:.1}% exceeds 5% threshold"), "");
                }
                if to_pct > 20.0 && !warned_to {
                    warned_to = true;
                    tw.emit_event("WARNING", &format!("BBMC timeout rate {to_pct:.1}% exceeds 20% threshold"), "");
                }

                let ml_json = ml_ctrl.telemetry_json(pt_enabled);
                let line = format_modeb_timeseries(
                    p,
                    target_m,
                    base_record_m,
                    cum_el,
                    el,
                    cfg.seconds,
                    inst_mps,
                    swaps_per_move,
                    total_moves,
                    gpu_pct,
                    d_modeb,
                    d_scan,
                    host_gap,
                    &best_snap_p1,
                    &best_snap_p2,
                    best_valid_size,
                    max_valid_out_of_hull,
                    best_valid_nm4,
                    max_valid_drift,
                    seen_valid_hashes.len(),
                    total_duplicates_seen,
                    ovf_pct,
                    tl_pct,
                    to_pct,
                    &recent_bbmc_ms,
                    &recent_cand_len,
                    snap_regrows,
                    snap_submitted,
                    snap_completed,
                    snap_novel_hits,
                    snap_escape_hits,
                    feedback_injections,
                    snap_record_hits + zero_e_record_hits,
                    &last_meta_for_tel,
                    &isl_injected,
                    &regime_snap_tries,
                    &regime_novel_hits,
                    &regime_escape_hits,
                    &island_cohort,
                    &island_regime,
                    &cohort_names,
                    &cohort_snap_tries,
                    &cohort_novel_hits,
                    &cohort_escape_hits,
                    &pt_rung_attempts,
                    &pt_rung_accepts,
                    barrier_breaker_sweeps,
                    &ml_json,
                );
                tw.append_timeseries(&line);
            }
            if tw.spectrum_due() {
                let spec = format_modeb_spectrum(
                    p,
                    base_record_m,
                    &seed_dist_json,
                    seed_stats.non_mod4_pairs,
                    &best_valid_code,
                    &hull,
                    &last_meta_for_tel,
                    &isl_injected,
                    &island_cohort,
                    &island_regime,
                );
                tw.write_spectrum_atomic(&spec);
            }
        }

        if hb.due() {
            let el = t0.elapsed().as_secs_f64();
            let cum_el = prev_elapsed_sec + el;
            let mps = total_moves as f64 / cum_el.max(1e-6);
            let gpu_pct = 100.0 * (gpu_modeb_ms.max(gpu_scan_ms) / 1e3) / cum_el.max(1e-6);
            let tot_snaps = snap_submitted + snap_overflows + snap_too_large;
            let ovf_pct = if tot_snaps > 0 {
                100.0 * snap_overflows as f64 / tot_snaps as f64
            } else {
                0.0
            };
            let to_pct = if snap_completed > 0 {
                100.0 * snap_timeouts as f64 / snap_completed as f64
            } else {
                0.0
            };
            let best_s = match (best_snap_p1.present, best_snap_p2.present) {
                (true, true) if best_snap_p2.strict_e < best_snap_p1.strict_e => &best_snap_p2,
                (true, _) => &best_snap_p1,
                (false, true) => &best_snap_p2,
                _ => &best_snap_p1,
            };
            let delta_m = best_valid_size as isize - base_record_m as isize;
            // L3: Strictly report valid-code `best_valid_nm4` next to valid `hull_out` and `drift`!
            emit_stderr_line(&format!(
                "{} {:.2}M mv/s | gpu={:.0}% | ovf={:.1}% to={:.1}% | moves={} states={} isl={} | best: M={}({delta_m:+}) E={}(cw={},vc={}) | escape: hull_out={} non_mod4={} drift={}",
                fmt_budget(el, cfg.seconds),
                mps / 1e6,
                gpu_pct.min(100.0),
                ovf_pct,
                to_pct,
                fmt_commas(total_moves),
                fmt_commas(seen_valid_hashes.len() as u64),
                cfg.islands,
                best_valid_size,
                best_s.strict_e,
                best_s.conf_words,
                best_s.vc_size,
                max_valid_out_of_hull,
                best_valid_nm4,
                max_valid_drift,
            ));
        }
    }

    // N1: Signal CPU BBMC workers to abort promptly, drain all completed outcomes cleanly!
    worker_abort.store(true, Ordering::Relaxed);
    drop(job_tx);
    for h in worker_handles {
        let _ = h.join();
    }
    while let Ok(out) = res_rx.try_recv() {
        snap_completed += 1;
        if out.skipped_too_large {
            snap_too_large += 1;
            completed_snapped.insert(out.base_hash);
            continue;
        }
        if out.timed_out {
            snap_timeouts += 1;
        } else {
            // L1: Record completed base BEFORE final checkpoint!
            completed_snapped.insert(out.base_hash);
        }
        if let Some(full) = out.upgrade_code {
            if let Err(e) = verify_code(p, &full) {
                eprintln!("ERROR: invalid upgrade during final drain: {e}");
                continue;
            }
            let h = canonical_code_hash(&full);
            if saved_record_hashes.insert(h) {
                snap_record_hits += 1;
                let drift = seed_drift(&full, &seed_set);
                let ooh = hull.out_of_hull_count(&full);
                max_valid_drift = max_valid_drift.max(drift);
                if ooh > max_valid_out_of_hull {
                    max_valid_out_of_hull = ooh;
                    let nm4 = analyze_structure(&full, &hull).non_mod4_pairs;
                    emit_hull_escape(full.len(), ooh, nm4, drift);
                }
                if full.len() > best_valid_size {
                    best_valid_size = full.len();
                    best_valid_ooh = ooh;
                    best_valid_code = full.clone();
                }
                let rpath = cfg
                    .records_dir
                    .join(format!("{}_M{}_snap_{h:016x}.hex", cfg.label, full.len()));
                // L1: Never silently swallow record write errors; always emit milestone banner!
                save_canonical_hex(&rpath, p, &full)?;
                emit_new_record(full.len(), base_record_m, &rpath);
                record_paths.push(rpath);
            }
        } else {
            for full in out.alt_codes {
                if verify_code(p, &full).is_err() {
                    continue;
                }
                let h = canonical_code_hash(&full);
                if h == out.pre_extra_hash || !seen_valid_hashes.insert(h) {
                    continue;
                }
                let drift = seed_drift(&full, &seed_set);
                let ooh = hull.out_of_hull_count(&full);
                if (ooh, drift) > (out.pre_extra_ooh, out.pre_extra_drift) {
                    snap_novel_hits += 1;
                    if ooh > out.pre_extra_ooh {
                        snap_escape_hits += 1;
                    }
                    max_valid_drift = max_valid_drift.max(drift);
                    if ooh > max_valid_out_of_hull {
                        max_valid_out_of_hull = ooh;
                        let nm4 = analyze_structure(&full, &hull).non_mod4_pairs;
                        emit_hull_escape(full.len(), ooh, nm4, drift);
                    }
                    if full.len() >= best_valid_size
                        && (ooh, drift) > (best_valid_ooh, seed_drift(&best_valid_code, &seed_set))
                    {
                        best_valid_size = full.len();
                        best_valid_ooh = ooh;
                        best_valid_code = full;
                    }
                }
            }
        }
    }

    let session_elapsed_sec = t0.elapsed().as_secs_f64();
    let elapsed_sec = prev_elapsed_sec + session_elapsed_sec;

    // Final atomic checkpoint on exit or graceful SIGINT/SIGTERM after draining all in-flight jobs!
    let saved_ckpt_str = if let Some(ref cpath) = cfg.checkpoint_path {
        let (codes, best_codes, tabu_rings, word_tabus, meta) = modeb.dump_state()?;
        let word_wt = modeb.dump_word_wt()?;
        let ck = ModeBCheckpoint {
            n_islands: cfg.islands,
            target_m,
            codes,
            best_codes,
            tabu_rings,
            word_tabus,
            meta,
            host_rng_state: rng.state(),
            completed_snapped: completed_snapped.iter().copied().collect(),
            seen_valid_hashes: seen_valid_hashes.iter().copied().collect(),
            saved_record_hashes: saved_record_hashes.iter().copied().collect(),
            best_valid_code: best_valid_code.clone(),
            best_valid_ooh,
            best_valid_size,
            best_snap_p1: best_snap_p1.clone(),
            best_snap_p2: best_snap_p2.clone(),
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
            pt_ladders: ladders.iter().flatten().map(|&i| i as u32).collect(),
            pt_scale: if cfg.pt_pinned { pt_state_encode(&pt_ln_t0, &pt_gaps) } else { pt_scale.to_vec() },
            pt_phase: pt_phase as u64,
        };
        ck.save_atomic(cpath, p, seed_hash)?;
        Some(cpath.display().to_string())
    } else {
        None
    };

    let best_valid_stats = analyze_structure(&best_valid_code, &hull);
    let best_path = cfg.out_dir.join(format!(
        "{}_modeb_best_M{}_ooh{}_drift{}.hex",
        cfg.label,
        best_valid_code.len(),
        best_valid_stats.out_of_hull,
        seed_drift(&best_valid_code, &seed_set)
    ));
    save_canonical_hex(&best_path, p, &best_valid_code)?;

    let moves_per_sec = total_moves as f64 / elapsed_sec.max(1e-6);
    let gpu_busy_pct =
        (100.0 * (gpu_modeb_ms.max(gpu_scan_ms) / 1e3) / elapsed_sec.max(1e-6)).min(100.0);
    let total_snap_tries = snap_submitted + snap_overflows + snap_too_large;
    let ovf_pct = if total_snap_tries > 0 {
        100.0 * snap_overflows as f64 / total_snap_tries as f64
    } else {
        0.0
    };
    let to_pct = if snap_completed > 0 {
        100.0 * snap_timeouts as f64 / snap_completed as f64
    } else {
        0.0
    };
    let tl_pct = if total_snap_tries > 0 {
        100.0 * snap_too_large as f64 / total_snap_tries as f64
    } else {
        0.0
    };
    if let Some(ref mut tw) = tel {
        let now_i = Instant::now();
        let dt_ms = now_i.duration_since(prev_tel_wall).as_secs_f64() * 1e3;
        let d_moves = total_moves.saturating_sub(prev_tel_moves);
        let d_modeb = (gpu_modeb_ms - prev_tel_modeb_ms).max(0.0);
        let d_scan = (gpu_scan_ms - prev_tel_scan_ms).max(0.0);
        let host_gap = (dt_ms - d_modeb.max(d_scan)).max(0.0);
        let inst_mps = if dt_ms > 50.0 {
            d_moves as f64 / (dt_ms / 1e3)
        } else {
            moves_per_sec
        };
        let ml_json = ml_ctrl.telemetry_json(pt_enabled);
        let line = format_modeb_timeseries(
            p,
            target_m,
            base_record_m,
            elapsed_sec,
            session_elapsed_sec,
            cfg.seconds,
            inst_mps,
            swaps_per_move,
            total_moves,
            gpu_busy_pct,
            d_modeb,
            d_scan,
            host_gap,
            &best_snap_p1,
            &best_snap_p2,
            best_valid_size,
            max_valid_out_of_hull,
            best_valid_stats.non_mod4_pairs,
            max_valid_drift,
            seen_valid_hashes.len(),
            total_duplicates_seen,
            ovf_pct,
            tl_pct,
            to_pct,
            &recent_bbmc_ms,
            &recent_cand_len,
            snap_regrows,
            snap_submitted,
            snap_completed,
            snap_novel_hits,
            snap_escape_hits,
            feedback_injections,
            snap_record_hits + zero_e_record_hits,
            &last_meta_for_tel,
            &isl_injected,
            &regime_snap_tries,
            &regime_novel_hits,
            &regime_escape_hits,
            &island_cohort,
            &island_regime,
            &cohort_names,
            &cohort_snap_tries,
            &cohort_novel_hits,
            &cohort_escape_hits,
            &pt_rung_attempts,
            &pt_rung_accepts,
            barrier_breaker_sweeps,
            &ml_json,
        );
        tw.append_timeseries(&line);
        let spec = format_modeb_spectrum(
            p,
            base_record_m,
            &seed_dist_json,
            seed_stats.non_mod4_pairs,
            &best_valid_code,
            &hull,
            &last_meta_for_tel,
            &isl_injected,
            &island_cohort,
            &island_regime,
        );
        tw.write_spectrum_atomic(&spec);
        tw.finish(
            stop_requested(),
            &format!(
                "Mode B finished: best M={best_valid_size} hull_out={max_valid_out_of_hull} moves={total_moves} gpu_busy={gpu_busy_pct:.1}%"
            ),
        );
    }
    let valid_run =
        ovf_pct <= 5.0 && tl_pct <= 20.0 && to_pct <= 20.0 && total_duplicates_seen == 0;
    let mut saved_paths: Vec<String> = record_paths.iter().map(|p| p.display().to_string()).collect();
    saved_paths.push(best_path.display().to_string());
    let pt_attempts: u64 = pt_rung_attempts.iter().sum();
    let pt_accepts: u64 = pt_rung_accepts.iter().sum();
    let pt_rung_accept_pct: Vec<f64> = pt_rung_attempts
        .iter()
        .zip(pt_rung_accepts.iter())
        .map(|(&a, &acc)| if a > 0 { 100.0 * acc as f64 / a as f64 } else { 0.0 })
        .collect();
    let pt_overall_pct = if pt_attempts > 0 {
        100.0 * pt_accepts as f64 / pt_attempts as f64
    } else {
        0.0
    };

    emit_end_summary(&RunEndSummary {
        mode: "mode-b",
        label: &cfg.label,
        n: p.n,
        d: p.d,
        w: p.w,
        elapsed_sec,
        interrupted: stop_requested(),
        work_desc: format!(
            "{} moves ({:.2}B cand swaps, {:.2}M mv/s) | {} Mode-A snap sweeps (barrier={}) | PT acc={:.1}% ({}/{}) | {} novel hits ({} escape) | {} feedback injects | {} too_large | {} dups",
            fmt_commas(total_moves),
            (total_moves as f64 * swaps_per_move as f64) / 1e9,
            moves_per_sec / 1e6,
            fmt_commas(snap_submitted),
            barrier_breaker_sweeps,
            pt_overall_pct,
            pt_accepts,
            pt_attempts,
            snap_novel_hits,
            snap_escape_hits,
            feedback_injections,
            snap_too_large,
            total_duplicates_seen,
        ),
        gpu_busy_pct: gpu_busy_pct.min(100.0),
        ovf_pct,
        timeout_pct: to_pct,
        valid_run,
        base_m: base_record_m,
        best_m: best_valid_size,
        max_out_of_hull: best_valid_stats.out_of_hull,
        non_mod4_pairs: best_valid_stats.non_mod4_pairs,
        drift: seed_drift(&best_valid_code, &seed_set),
        saved_paths,
        checkpoint_path: saved_ckpt_str,
    });

    Ok(ModeBCampaignSummary {
        label: cfg.label.clone(),
        target_m,
        base_record_m,
        islands: cfg.islands,
        elapsed_sec,
        total_moves,
        moves_per_sec,
        cand_swaps_per_sec: moves_per_move_swaps(moves_per_sec, swaps_per_move),
        gpu_modeb_ms,
        gpu_busy_pct,
        best_snap_p1,
        best_snap_p2,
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
        pt_attempts,
        pt_accepts,
        pt_rung_accept_pct,
        barrier_breaker_sweeps,
        gpu_scan_ms,
        max_valid_drift,
        max_valid_out_of_hull,
        max_melted_base_drift,
        best_valid_size,
        best_valid_stats,
        best_valid_path: Some(best_path),
        record_paths,
        valid_run,
    })
}

#[inline]
fn moves_per_move_swaps(mps: f64, swaps_per_move: u64) -> f64 {
    mps * swaps_per_move as f64
}

#[allow(clippy::too_many_arguments)]
fn format_modeb_timeseries(
    p: CwcParams,
    target_m: usize,
    base_m: usize,
    elapsed_sec: f64,
    session_elapsed_sec: f64,
    budget_sec: f64,
    moves_per_sec: f64,
    swaps_per_move: u64,
    total_moves: u64,
    gpu_busy_pct: f64,
    modeb_ms: f64,
    scan_ms: f64,
    host_gap_ms: f64,
    best_p1: &CoherentSnapshot,
    best_p2: &CoherentSnapshot,
    best_m: usize,
    valid_ooh: usize,
    valid_non_mod4: u64,
    drift: usize,
    unique_states: usize,
    duplicates_seen: u64,
    ovf_pct: f64,
    too_large_pct: f64,
    timeout_pct: f64,
    recent_bbmc_ms: &[f64],
    recent_cand_len: &[u32],
    scan_regrows: u64,
    snap_submitted: u64,
    snap_completed: u64,
    snap_novel_hits: u64,
    snap_escape_hits: u64,
    feedback_injections: u64,
    records_found: u64,
    meta: &[ModeBIslandMeta],
    isl_injected: &[bool],
    regime_tries: &[u64; 4],
    regime_novel: &[u64; 4],
    regime_escape: &[u64; 4],
    island_cohort: &[usize],
    island_regime: &[usize],
    cohort_names: &[String],
    cohort_tries: &[u64],
    cohort_novel: &[u64],
    cohort_escape: &[u64],
    pt_rung_attempts: &[u64],
    pt_rung_accepts: &[u64],
    barrier_sweeps: u64,
    ml_json: &str,
) -> String {
    let (ts, ts_epoch) = utc_now_iso_and_epoch();
    let best_s = match (best_p1.present, best_p2.present) {
        (true, true) if best_p2.strict_e < best_p1.strict_e => best_p2,
        (true, _) => best_p1,
        (false, true) => best_p2,
        _ => best_p1,
    };
    let e_p1 = if best_p1.present { best_p1.strict_e.to_string() } else { "null".into() };
    let e_p2 = if best_p2.present { best_p2.strict_e.to_string() } else { "null".into() };
    let bbmc_p50 = percentile_f64(recent_bbmc_ms, 0.50);
    let bbmc_p95 = percentile_f64(recent_bbmc_ms, 0.95);
    let cand_p50 = percentile_u32(recent_cand_len, 0.50);
    let cand_p95 = percentile_u32(recent_cand_len, 0.95);

    let mut cur_es: Vec<u32> = Vec::with_capacity(meta.len());
    let mut stalls: Vec<u32> = Vec::with_capacity(meta.len());
    let mut reheat_cnt = 0usize;
    let mut inj_alive = 0usize;
    let mut reg_cnt = [0u64; 4];
    let mut reg_esum = [0u64; 4];
    let mut reg_ecnt = [0u64; 4];
    for (isl, m_i) in meta.iter().enumerate() {
        if isl < isl_injected.len() && isl_injected[isl] {
            inj_alive += 1;
        }
        let r = island_regime.get(isl).copied().unwrap_or((isl / 4) % 4).min(3);
        reg_cnt[r] += 1;
        // Islands just (re)seeded by the host carry a cur_strict_e = 0 placeholder until the GPU
        // re-initializes them (`initialized == 0`); they are excluded from the energy/stall stats
        // (previously they showed up as a spurious isl_e_min = 0).
        if m_i.initialized == 0 {
            continue;
        }
        cur_es.push(m_i.cur_strict_e);
        stalls.push(m_i.stall);
        if m_i.reheat_left > 0 {
            reheat_cnt += 1;
        }
        reg_esum[r] += m_i.cur_strict_e as u64;
        reg_ecnt[r] += 1;
    }
    let e_min = cur_es.iter().copied().min().unwrap_or(0);
    let e_p10 = percentile_u32(&cur_es, 0.10);
    let e_p50 = percentile_u32(&cur_es, 0.50);
    let e_p90 = percentile_u32(&cur_es, 0.90);
    let e_max = cur_es.iter().copied().max().unwrap_or(0);
    let stall_p50 = percentile_u32(&stalls, 0.50);
    let stall_p90 = percentile_u32(&stalls, 0.90);
    let reheat_pct = if !meta.is_empty() { 100.0 * reheat_cnt as f64 / meta.len() as f64 } else { 0.0 };

    let mut inj_surviving = 0u64;
    for (isl, m_i) in meta.iter().enumerate() {
        if isl < isl_injected.len() && isl_injected[isl] && m_i.cur_strict_e <= e_p50 {
            inj_surviving += 1;
        }
    }

    let reg_names = ["r0_p1_cool", "r1_p2_quad", "r2_margin", "r3_paws"];
    let tot_isl = meta.len().max(1) as f64;
    let mut policies = String::from("{");
    for r in 0..4 {
        if r > 0 {
            policies.push(',');
        }
        let share = 100.0 * reg_cnt[r] as f64 / tot_isl;
        let mean_e = if reg_ecnt[r] > 0 { reg_esum[r] as f64 / reg_ecnt[r] as f64 } else { 0.0 };
        let yield_pct = if regime_tries[r] > 0 {
            100.0 * regime_novel[r] as f64 / regime_tries[r] as f64
        } else {
            0.0
        };
        use std::fmt::Write as _;
        let _ = write!(
            &mut policies,
            "\"{}\":{{\"share_pct\":{share:.2},\"tries\":{},\"hits\":{},\"escape_hits\":{},\"yield_pct\":{yield_pct:.2},\"mean_e\":{mean_e:.2}}}",
            reg_names[r],
            regime_tries[r],
            regime_novel[r],
            regime_escape[r],
        );
    }

    // Per-cohort yields & best energy (Phase 3)
    let n_c = cohort_names.len();
    let mut coh_cnt = vec![0u64; n_c];
    let mut coh_best_e = vec![u32::MAX; n_c];
    for (isl, m_i) in meta.iter().enumerate() {
        let c = island_cohort.get(isl).copied().unwrap_or(0).min(n_c.saturating_sub(1));
        coh_cnt[c] += 1;
        coh_best_e[c] = coh_best_e[c].min(m_i.best_strict_e);
    }
    let mut cohorts_json = String::from("{");
    for c in 0..n_c {
        if c > 0 {
            cohorts_json.push(',');
        }
        let share = 100.0 * coh_cnt[c] as f64 / tot_isl;
        let tries = cohort_tries.get(c).copied().unwrap_or(0);
        let hits = cohort_novel.get(c).copied().unwrap_or(0);
        let esc = cohort_escape.get(c).copied().unwrap_or(0);
        let yld = if tries > 0 { 100.0 * hits as f64 / tries as f64 } else { 0.0 };
        let be = if coh_best_e[c] == u32::MAX { 0 } else { coh_best_e[c] };
        let safe_nm: String = cohort_names[c]
            .chars()
            .map(|ch| if ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' { ch } else { '_' })
            .collect();
        use std::fmt::Write as _;
        let _ = write!(
            &mut cohorts_json,
            "\"{safe_nm}\":{{\"share_pct\":{share:.2},\"tries\":{tries},\"hits\":{hits},\"escape_hits\":{esc},\"yield_pct\":{yld:.2},\"best_e\":{be}}}"
        );
        // Also surface cohorts in `policies` so existing cwc-dash Yield panel renders them immediately!
        let _ = write!(
            &mut policies,
            ",\"coh:{safe_nm}\":{{\"share_pct\":{share:.2},\"tries\":{tries},\"hits\":{hits},\"escape_hits\":{esc},\"yield_pct\":{yld:.2},\"mean_e\":{be}}}"
        );
    }
    cohorts_json.push('}');
    policies.push('}');

    let pt_tot_att: u64 = pt_rung_attempts.iter().sum();
    let pt_tot_acc: u64 = pt_rung_accepts.iter().sum();
    let pt_accept_pct = if pt_tot_att > 0 {
        100.0 * pt_tot_acc as f64 / pt_tot_att as f64
    } else {
        0.0
    };
    let mut pt_rungs_json = String::from("[");
    for i in 0..pt_rung_attempts.len() {
        if i > 0 {
            pt_rungs_json.push(',');
        }
        let pct = if pt_rung_attempts[i] > 0 {
            100.0 * pt_rung_accepts[i] as f64 / pt_rung_attempts[i] as f64
        } else {
            0.0
        };
        use std::fmt::Write as _;
        let _ = write!(&mut pt_rungs_json, "{pct:.2}");
    }
    pt_rungs_json.push(']');

    format!(
        "{{\"ts\":\"{ts}\",\"ts_epoch\":{ts_epoch},\"mode\":\"mode-b\",\"target\":\"A({},{},{})\",\"elapsed_sec\":{elapsed_sec:.2},\"session_elapsed_sec\":{session_elapsed_sec:.2},\"budget_sec\":{budget_sec:.1},\"moves_per_sec\":{moves_per_sec:.1},\"cand_swaps_per_sec\":{:.1},\"sweeps_per_min\":{:.1},\"total_moves\":{total_moves},\"total_sweeps\":{snap_submitted},\"gpu_busy_pct\":{gpu_busy_pct:.2},\"modeb_ms\":{modeb_ms:.2},\"scan_ms\":{scan_ms:.2},\"host_gap_ms\":{host_gap_ms:.2},\"coh_m\":{target_m},\"coh_e_p1\":{e_p1},\"coh_e_p2\":{e_p2},\"coh_cw\":{},\"coh_vc\":{},\"coh_ooh\":{},\"coh_non_mod4\":{},\"best_m\":{best_m},\"base_m\":{base_m},\"valid_ooh\":{valid_ooh},\"valid_non_mod4\":{valid_non_mod4},\"core_drift\":{drift},\"drift\":{drift},\"unique_states\":{unique_states},\"duplicates_seen\":{duplicates_seen},\"ovf_pct\":{ovf_pct:.3},\"too_large_pct\":{too_large_pct:.3},\"timeout_pct\":{timeout_pct:.3},\"bbmc_p50_ms\":{bbmc_p50:.3},\"bbmc_p95_ms\":{bbmc_p95:.3},\"cand_p50\":{cand_p50},\"cand_p95\":{cand_p95},\"scan_regrows\":{scan_regrows},\"funnel_submitted\":{snap_submitted},\"funnel_completed\":{snap_completed},\"funnel_novel_hits\":{snap_novel_hits},\"funnel_escape_hits\":{snap_escape_hits},\"funnel_injected\":{feedback_injections},\"funnel_surviving\":{inj_surviving},\"funnel_records\":{records_found},\"dip_entries\":0,\"dip_recoveries\":0,\"isl_e_min\":{e_min},\"isl_e_p10\":{e_p10},\"isl_e_p50\":{e_p50},\"isl_e_p90\":{e_p90},\"isl_e_max\":{e_max},\"isl_stall_p50\":{stall_p50},\"isl_stall_p90\":{stall_p90},\"isl_reheat_pct\":{reheat_pct:.2},\"isl_injected_alive\":{inj_alive},\"pt_accept_pct\":{pt_accept_pct:.2},\"pt_rung_acc\":{pt_rungs_json},\"barrier_sweeps\":{barrier_sweeps},\"ml\":{ml_json},\"cohorts\":{cohorts_json},\"policies\":{policies}}}",
        p.n,
        p.d,
        p.w,
        moves_per_move_swaps(moves_per_sec, swaps_per_move),
        snap_submitted as f64 / (elapsed_sec / 60.0).max(1e-6),
        best_s.conf_words,
        best_s.vc_size,
        best_s.out_of_hull,
        best_s.non_mod4_pairs,
    )
}

#[allow(clippy::too_many_arguments)]
fn format_modeb_spectrum(
    p: CwcParams,
    seed_m: usize,
    seed_dist_json: &str,
    seed_nm4: u64,
    best_code: &[u32],
    hull: &AffineHullF2,
    meta: &[ModeBIslandMeta],
    isl_injected: &[bool],
    island_cohort: &[usize],
    island_regime: &[usize],
) -> String {
    let (ts, ts_epoch) = utc_now_iso_and_epoch();
    let best_st = analyze_structure(best_code, hull);
    let best_dist_json = dist_hist_json(&best_st.dist_hist);
    let mut isls = String::from("[");
    let step = (meta.len() / 256).max(1);
    let mut first = true;
    for (idx, m_i) in meta.iter().enumerate() {
        if idx % step != 0 && idx + 1 != meta.len() {
            continue;
        }
        if !first {
            isls.push(',');
        }
        first = false;
        // Hamiltonian regime of the island (was mislabelled as (idx / 4) % 4 for PT ladders).
        let reg = island_regime.get(idx).copied().unwrap_or((idx / 4) % 4);
        let inj = idx < isl_injected.len() && isl_injected[idx];
        let coh = island_cohort.get(idx).copied().unwrap_or(0);
        use std::fmt::Write as _;
        let _ = write!(
            &mut isls,
            "{{\"id\":{idx},\"regime\":\"r{reg}\",\"cohort\":{coh},\"temp\":{:.4},\"pow\":{},\"cur_e\":{},\"best_e\":{},\"cw\":{},\"stall\":{},\"reheat\":{},\"injected\":{inj}}}",
            m_i.temp_base,
            m_i.strict_pow,
            m_i.cur_strict_e,
            m_i.best_strict_e,
            m_i.cur_conf_words,
            m_i.stall,
            m_i.reheat_left > 0,
        );
    }
    isls.push(']');
    format!(
        "{{\"ts\":\"{ts}\",\"ts_epoch\":{ts_epoch},\"n\":{},\"d\":{},\"w\":{},\"seed_m\":{seed_m},\"best_m\":{},\"seed_non_mod4_pairs\":{seed_nm4},\"best_non_mod4_pairs\":{},\"seed_dist_hist\":{seed_dist_json},\"best_dist_hist\":{best_dist_json},\"islands\":{isls}}}",
        p.n,
        p.d,
        p.w,
        best_code.len(),
        best_st.non_mod4_pairs,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pt_accept_prob_formula_and_geometric_ladder() {
        // Cold rung T_a = 0.25 (beta_a = 4), hot rung T_b = 0.50 (beta_b = 2) -> d_beta = +2.
        // If cold rung has HIGHER energy than hot rung (E_a = 10 > E_b = 8), swap is always accepted (P = 1).
        assert_eq!(pt_accept_prob(0.25, 0.50, 10.0, 8.0), 1.0);
        // Equal energies -> P = 1.
        assert_eq!(pt_accept_prob(0.25, 0.50, 10.0, 10.0), 1.0);
        // Cold rung has LOWER energy (E_a = 8 < E_b = 10): delta = (4 - 2) * (8 - 10) = -4 -> exp(-4).
        let p = pt_accept_prob(0.25, 0.50, 8.0, 10.0);
        let expected = (-4.0f64).exp();
        assert!((p - expected).abs() < 1e-12, "got {p}, expected {expected}");
        // Symmetry: swapping (a, b) arguments gives identical acceptance probability.
        let p_sym = pt_accept_prob(0.50, 0.25, 10.0, 8.0);
        assert!((p - p_sym).abs() < 1e-12);
        // Invalid non-positive temperatures rejected safely.
        assert_eq!(pt_accept_prob(0.0, 0.5, 5.0, 5.0), 0.0);

        // Geometric ladder monotonicity & endpoints.
        let ts = geometric_temp_ladder(0.10, 1.60, 8);
        assert_eq!(ts.len(), 8);
        assert!((ts[0] - 0.10).abs() < 1e-5);
        assert!((ts[7] - 1.60).abs() < 1e-5);
        for w in ts.windows(2) {
            assert!(w[1] > w[0]);
        }
    }

    #[test]
    fn pt_regime_policy_and_scale_tuner_bounds() {
        // PAWS (regime 3) has a non-stationary energy: no exchanges there.
        assert!(pt_regime_exchanges(0) && pt_regime_exchanges(1) && pt_regime_exchanges(2));
        assert!(!pt_regime_exchanges(3));
        assert_eq!(pt_regime_params(3).2 >> 16, 64);
        // Inside the dead band: no change.
        assert_eq!(pt_scale_step(1.0, 0.27), None);
        // Low acceptance -> scale temperatures up (smaller beta gaps); high -> scale down.
        assert!(pt_scale_step(1.0, 0.05).unwrap() > 1.0);
        assert!(pt_scale_step(1.0, 0.80).unwrap() < 1.0);
        // Repeated steps never leave [0.40, 2.50] (I-3: no rung collapse / runaway).
        let mut s = 1.0;
        for _ in 0..200 {
            s = pt_scale_step(s, 0.0).unwrap_or(s);
        }
        assert!((s - 2.50).abs() < 1e-12);
        for _ in 0..400 {
            s = pt_scale_step(s, 1.0).unwrap_or(s);
        }
        assert!((s - 0.40).abs() < 1e-12);
        assert_eq!(pt_scale_step(1.0, f64::NAN), None);
        let g0 = (1.15f64 / 0.08).ln() / 7.0;
        // `--pt-ladder pinned` gap tuner: inside the dead band no change.
        assert_eq!(pt_gap_step(g0, g0, PT_TARGET_ACC), None);
        // Low acceptance -> narrower gap; high acceptance can only grow back to the design gap.
        assert!(pt_gap_step(g0, g0, 0.05).unwrap() < g0);
        assert_eq!(pt_gap_step(g0, g0, 0.80), None);
        assert!(pt_gap_step(0.7 * g0, g0, 0.80).unwrap() > 0.7 * g0);
        // Repeated steps never leave [PT_GAP_MIN_FRAC, 1] x design gap (no collapse / runaway).
        let mut g = g0;
        for _ in 0..400 {
            g = pt_gap_step(g, g0, 0.0).unwrap_or(g);
        }
        assert!((g - PT_GAP_MIN_FRAC * g0).abs() < 1e-12);
        for _ in 0..400 {
            g = pt_gap_step(g, g0, 1.0).unwrap_or(g);
        }
        assert!((g - g0).abs() < 1e-12);
        assert_eq!(pt_gap_step(g0, g0, f64::NAN), None);
        // The cold end is pinned and the design gaps reproduce the geometric ladder.
        let ts = pt_ladder_temps(0.08f64.ln(), &[g0; 7]);
        let geo = geometric_temp_ladder(0.08, 1.15, 8);
        for (a, b) in ts.iter().zip(&geo) {
            assert!((a - b).abs() < 1e-5);
        }
        // Checkpoint state encoding: tag + (ln_t0, gaps) per regime.
        let enc = pt_state_encode(&[0.0, 1.0, 2.0, 3.0], &vec![vec![g0; 7]; 4]);
        assert_eq!(enc.len(), 1 + 4 * 8);
        assert_eq!(enc[0], PT_STATE_TAG);
        assert_eq!(enc[1 + 8], 1.0);
    }

    #[test]
    fn cpu_soft_energy_matches_definition() {
        let p = CwcParams::new(16, 4, 3).unwrap(); // max_ov = 1 (n >= 16 required)
        let words = [0b0000_0111u32, 0b0000_1011, 0b0111_0000, 0b1001_0001];
        // pairs: ov(0,1)=2 (excess 1), ov(0,2)=0, ov(0,3)=1 (kiss), ov(1,2)=0, ov(1,3)=1 (kiss), ov(2,3)=1 (kiss)
        assert_eq!(cpu_soft_energy(p, &words, 1, 0), 1);
        assert_eq!(cpu_soft_energy(p, &words, 1, 2), 16 + 3 * 2);
        // PAWS encodes its period in the upper 16 bits: no margin, unit scale.
        assert_eq!(cpu_soft_energy(p, &words, 2, 64 << 16), 1);
    }
}
