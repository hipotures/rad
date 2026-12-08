//! Safe Rust wrapper around cuda/cwc_gpu.cu + exact hypergeometric kill_score table builder.

use crate::code::CwcParams;
use std::ffi::{CStr, c_char, c_void};

const K_BINS: usize = 16;

/// Descending probability thresholds mapping p_rej in (0, 1] -> bin 0..15 (0 = highest kill prob).
const KILL_BIN_THRESHOLDS: [f64; K_BINS - 1] = [
    0.75, 0.55, 0.40, 0.30, 0.22, 0.16, 0.11, 0.075, 0.050, 0.032, 0.020, 0.012, 0.006, 0.0025,
    0.0008,
];

fn comb16(n: usize, k: usize) -> f64 {
    if k > n {
        return 0.0;
    }
    let k = k.min(n - k);
    let mut num = 1.0f64;
    let mut den = 1.0f64;
    for i in 1..=k {
        num *= (n - k + i) as f64;
        den *= i as f64;
    }
    num / den
}

/// Exact hypergeometric rejection probability P(popc(x_lo & c_lo) > r) for a random 16-bit
/// x_lo of weight w_lo against a fixed 16-bit c_lo of weight cl.
pub fn hypergeom_kill_prob(w_lo: usize, cl: usize, r: usize) -> f64 {
    let hi = w_lo.min(cl);
    if hi <= r {
        return 0.0;
    }
    let tot = comb16(16, w_lo);
    if tot == 0.0 {
        return 0.0;
    }
    let mut bad = 0.0f64;
    for t in (r + 1)..=hi {
        bad += comb16(cl, t) * comb16(16 - cl, w_lo - t);
    }
    bad / tot
}

/// Build flattened [17][17][17] kill_bin table: 0..15 descending kill prob, 255 = drop.
pub fn build_kill_bin_table() -> Vec<u8> {
    let mut tbl = vec![255u8; 17 * 17 * 17];
    for w_lo in 0..=16 {
        for cl in 0..=16 {
            for r in 0..=16 {
                let p = hypergeom_kill_prob(w_lo, cl, r);
                let bin = if p <= 0.0 {
                    255u8
                } else {
                    let mut b = (K_BINS - 1) as u8;
                    for (idx, &thr) in KILL_BIN_THRESHOLDS.iter().enumerate() {
                        if p >= thr {
                            b = idx as u8;
                            break;
                        }
                    }
                    b
                };
                tbl[(w_lo * 17 + cl) * 17 + r] = bin;
            }
        }
    }
    tbl
}

/// Build the 128 KiB 16-bit lower-half popcount table and offsets[0..=17].
pub fn build_lo16_table() -> (Vec<u16>, [u32; 18]) {
    let mut buckets: Vec<Vec<u16>> = vec![Vec::new(); 17];
    for x in 0u32..65536u32 {
        buckets[x.count_ones() as usize].push(x as u16);
    }
    let mut words = Vec::with_capacity(65536);
    let mut offsets = [0u32; 18];
    for w in 0..=16 {
        offsets[w] = words.len() as u32;
        words.extend_from_slice(&buckets[w]);
    }
    offsets[17] = words.len() as u32;
    (words, offsets)
}

/// Build valid upper-(n-16)-bit tiles ordered by descending lower-slice size (LPT scheduling).
pub fn build_hi_tiles(p: CwcParams, lo_offsets: &[u32; 18]) -> Vec<u16> {
    let n_hi = p.n - 16;
    let max_hi = 1u32 << n_hi;
    let mut tiles: Vec<(u32, u16)> = Vec::new();
    for x_hi in 0..max_hi {
        let w_hi = x_hi.count_ones();
        if w_hi <= p.w && (p.w - w_hi) <= 16 {
            let w_lo = (p.w - w_hi) as usize;
            let lo_len = lo_offsets[w_lo + 1] - lo_offsets[w_lo];
            tiles.push((lo_len, x_hi as u16));
        }
    }
    // Largest lower-slice first to eliminate end-of-grid tail imbalance.
    tiles.sort_unstable_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    tiles.into_iter().map(|(_, t)| t).collect()
}

/// Result of a GPU exhaustive single-hole scan.
pub struct ScanResult {
    pub words: Vec<u32>,
    pub total_found: u32,
    pub overflowed: bool,
    pub kernel_ms: f32,
}

/// Compact low-conflict reservoir R_{<=K}(C) with per-word conflicting codeword indices.
pub struct Reservoir {
    pub max_k: usize,
    pub code_len: usize,
    pub words: Vec<u32>,
    pub nconf: Vec<u8>,
    /// Flat `[words.len() * max_k]`: entry `i` uses `cidx[i*max_k .. i*max_k + nconf[i]]`.
    pub cidx: Vec<u16>,
    pub total_found: u32,
    pub overflowed: bool,
    pub kernel_ms: f32,
}

impl Reservoir {
    /// Screen a hole `hole_mask` (length `code_len`, `true` for removed codewords) in microseconds,
    /// returning every reservoir word whose entire conflict set lies inside the removed hole.
    pub fn screen_hole(&self, hole_mask: &[bool]) -> Vec<u32> {
        debug_assert_eq!(hole_mask.len(), self.code_len);
        let k = self.max_k;
        let mut out = Vec::new();
        for (i, (&word, &nc)) in self.words.iter().zip(self.nconf.iter()).enumerate() {
            let nc_u = nc as usize;
            let base = i * k;
            let mut ok = true;
            for j in 0..nc_u {
                if !hole_mask[self.cidx[base + j] as usize] {
                    ok = false;
                    break;
                }
            }
            if ok {
                out.push(word);
            }
        }
        out
    }

    /// Build inverted index `codeword_idx -> list of reservoir entry indices` for even faster
    /// microsecond screening of small holes (only inspects reservoir entries touching the hole).
    pub fn build_inverted_index(&self) -> Vec<Vec<u32>> {
        let mut inv = vec![Vec::new(); self.code_len];
        let k = self.max_k;
        for (i, &nc) in self.nconf.iter().enumerate() {
            let base = i * k;
            for j in 0..(nc as usize) {
                inv[self.cidx[base + j] as usize].push(i as u32);
            }
        }
        inv
    }

    /// Ultra-fast screening using the inverted index: only visits reservoir entries that conflict
    /// with at least one word in `hole_indices` (plus any 0-conflict words).
    pub fn screen_hole_indexed(
        &self,
        hole_indices: &[usize],
        hole_mask: &[bool],
        inv: &[Vec<u32>],
        zero_conf_words: &[u32],
        seen_stamp: &mut [u32],
        stamp: u32,
    ) -> Vec<u32> {
        let k = self.max_k;
        let mut out = Vec::with_capacity(zero_conf_words.len() + 64);
        out.extend_from_slice(zero_conf_words);
        for &hi in hole_indices {
            for &ri_u32 in &inv[hi] {
                let ri = ri_u32 as usize;
                if seen_stamp[ri] == stamp {
                    continue;
                }
                seen_stamp[ri] = stamp;
                let nc = self.nconf[ri] as usize;
                let base = ri * k;
                let mut ok = true;
                for j in 0..nc {
                    if !hole_mask[self.cidx[base + j] as usize] {
                        ok = false;
                        break;
                    }
                }
                if ok {
                    out.push(self.words[ri]);
                }
            }
        }
        out
    }
}

#[cfg(feature = "gpu")]
unsafe extern "C" {
    fn cwc_last_error() -> *const c_char;
    fn cwc_gpu_create(
        n: i32,
        w: i32,
        max_ov: i32,
        kill_bin_flat: *const u8,
        lo_words: *const u16,
        lo_offsets: *const u32,
        tiles: *const u16,
        n_tiles: i32,
        scan_out_cap: u32,
        out_handle: *mut *mut c_void,
    ) -> i32;
    fn cwc_gpu_ensure_scan_cap(handle: *mut c_void, new_cap: u32) -> i32;
    fn cwc_gpu_scan(
        handle: *mut c_void,
        code: *const u32,
        code_len: i32,
        custom_tiles: *const u16,
        n_custom_tiles: i32,
        host_out_words: *mut u32,
        host_out_cap: u32,
        total_found: *mut u32,
        kernel_ms: *mut f32,
    ) -> i32;
    fn cwc_gpu_reservoir(
        handle: *mut c_void,
        code: *const u32,
        code_len: i32,
        max_k: i32,
        custom_tiles: *const u16,
        n_custom_tiles: i32,
        host_out_words: *mut u32,
        host_out_nconf: *mut u8,
        host_out_cidx: *mut u16,
        host_out_cap: u32,
        total_found: *mut u32,
        kernel_ms: *mut f32,
    ) -> i32;
    fn cwc_gpu_destroy(handle: *mut c_void);
}

#[cfg(feature = "gpu")]
fn last_err() -> String {
    unsafe { CStr::from_ptr(cwc_last_error()) }
        .to_string_lossy()
        .into_owned()
}

#[cfg(feature = "gpu")]
pub struct GpuScanner {
    h: *mut c_void,
    pub params: CwcParams,
    pub n_tiles: usize,
    pub scan_cap: u32,
    pub tiles: Vec<u16>,
    pub lo_words: Vec<u16>,
    pub lo_offsets: [u32; 18],
}

#[cfg(feature = "gpu")]
impl GpuScanner {
    pub fn new(p: CwcParams, scan_cap: u32) -> Result<Self, String> {
        let kill_bin = build_kill_bin_table();
        let (lo_words, lo_offsets) = build_lo16_table();
        let tiles = build_hi_tiles(p, &lo_offsets);
        let mut h = std::ptr::null_mut();
        let rc = unsafe {
            cwc_gpu_create(
                p.n as i32,
                p.w as i32,
                p.max_overlap() as i32,
                kill_bin.as_ptr(),
                lo_words.as_ptr(),
                lo_offsets.as_ptr(),
                tiles.as_ptr(),
                tiles.len() as i32,
                scan_cap,
                &mut h,
            )
        };
        if rc != 0 {
            return Err(last_err());
        }
        Ok(Self {
            h,
            params: p,
            n_tiles: tiles.len(),
            scan_cap,
            tiles,
            lo_words,
            lo_offsets,
        })
    }

    pub fn scan_full(&self, code: &[u32]) -> Result<ScanResult, String> {
        self.scan_tiles(code, None)
    }

    /// Ensure device scan output buffer holds at least `new_cap` words (H4 dynamic regrowth).
    pub fn ensure_scan_cap(&mut self, new_cap: u32) -> Result<(), String> {
        if new_cap <= self.scan_cap {
            return Ok(());
        }
        let rc = unsafe { cwc_gpu_ensure_scan_cap(self.h, new_cap) };
        if rc != 0 {
            return Err(last_err());
        }
        self.scan_cap = new_cap;
        Ok(())
    }

    /// Exhaustive scan with automatic dynamic cap regrowth on overflow up to `max_cap_limit` (H4).
    /// Returns `(ScanResult, regrew_times)`.
    pub fn scan_full_regrow(
        &mut self,
        code: &[u32],
        max_cap_limit: u32,
    ) -> Result<(ScanResult, u32), String> {
        let mut regrows = 0u32;
        let res = self.scan_full(code)?;
        if !res.overflowed {
            return Ok((res, 0));
        }
        let need = res.total_found;
        if need <= max_cap_limit && self.scan_cap < max_cap_limit {
            let next_cap = need
                .checked_next_power_of_two()
                .unwrap_or(max_cap_limit)
                .min(max_cap_limit)
                .max(need);
            self.ensure_scan_cap(next_cap)?;
            regrows = 1;
            let retry = self.scan_full(code)?;
            return Ok((retry, regrows));
        }
        Ok((res, regrows))
    }

    /// Build reservoir R_{<=max_k}(C) with automatic cap regrowth up to `max_cap_limit`;
    /// fails loudly if still overflowed so no truncated/tile-biased guide is ever silently used (H4).
    pub fn build_reservoir_checked(
        &self,
        code: &[u32],
        max_k: usize,
        init_cap: u32,
        max_cap_limit: u32,
    ) -> Result<Reservoir, String> {
        let res = self.build_reservoir(code, max_k, init_cap, None)?;
        if !res.overflowed {
            return Ok(res);
        }
        let need = res.total_found;
        if need <= max_cap_limit {
            let cap2 = need
                .checked_next_power_of_two()
                .unwrap_or(max_cap_limit)
                .min(max_cap_limit)
                .max(need);
            let retry = self.build_reservoir(code, max_k, cap2, None)?;
            if !retry.overflowed {
                return Ok(retry);
            }
            return Err(format!(
                "reservoir R_<={max_k} overflowed even after regrow to cap={cap2} (found={})",
                retry.total_found
            ));
        }
        Err(format!(
            "reservoir R_<={max_k} found={need} exceeds max_cap_limit={max_cap_limit}"
        ))
    }

    pub fn scan_tiles(&self, code: &[u32], custom_tiles: Option<&[u16]>) -> Result<ScanResult, String> {
        let mut buf = vec![0u32; self.scan_cap as usize];
        let mut total_found = 0u32;
        let mut kernel_ms = 0f32;
        let (tptr, tlen) = match custom_tiles {
            Some(ts) => (ts.as_ptr(), ts.len() as i32),
            None => (std::ptr::null(), 0),
        };
        let rc = unsafe {
            cwc_gpu_scan(
                self.h,
                code.as_ptr(),
                code.len() as i32,
                tptr,
                tlen,
                buf.as_mut_ptr(),
                self.scan_cap,
                &mut total_found,
                &mut kernel_ms,
            )
        };
        if rc != 0 {
            return Err(last_err());
        }
        let copied = (total_found as usize).min(self.scan_cap as usize);
        buf.truncate(copied);
        Ok(ScanResult {
            words: buf,
            total_found,
            overflowed: total_found > self.scan_cap,
            kernel_ms,
        })
    }

    pub fn build_reservoir(
        &self,
        code: &[u32],
        max_k: usize,
        res_cap: u32,
        custom_tiles: Option<&[u16]>,
    ) -> Result<Reservoir, String> {
        let mut words = vec![0u32; res_cap as usize];
        let mut nconf = vec![0u8; res_cap as usize];
        let mut cidx = vec![0u16; res_cap as usize * max_k.max(1)];
        let mut total_found = 0u32;
        let mut kernel_ms = 0f32;
        let (tptr, tlen) = match custom_tiles {
            Some(ts) => (ts.as_ptr(), ts.len() as i32),
            None => (std::ptr::null(), 0),
        };
        let rc = unsafe {
            cwc_gpu_reservoir(
                self.h,
                code.as_ptr(),
                code.len() as i32,
                max_k as i32,
                tptr,
                tlen,
                words.as_mut_ptr(),
                nconf.as_mut_ptr(),
                cidx.as_mut_ptr(),
                res_cap,
                &mut total_found,
                &mut kernel_ms,
            )
        };
        if rc != 0 {
            return Err(last_err());
        }
        let copied = (total_found as usize).min(res_cap as usize);
        words.truncate(copied);
        nconf.truncate(copied);
        cidx.truncate(copied * max_k);
        Ok(Reservoir {
            max_k,
            code_len: code.len(),
            words,
            nconf,
            cidx,
            total_found,
            overflowed: total_found > res_cap,
            kernel_ms,
        })
    }
}

#[cfg(feature = "gpu")]
impl Drop for GpuScanner {
    fn drop(&mut self) {
        unsafe { cwc_gpu_destroy(self.h) }
    }
}

/// Naive CPU brute-force reference for zero-trust parity verification on selected tiles (or all tiles).
pub fn cpu_bruteforce_tiles(
    p: CwcParams,
    code: &[u32],
    tiles: &[u16],
    lo_words: &[u16],
    lo_offsets: &[u32; 18],
) -> Vec<u32> {
    let max_ov = p.max_overlap();
    let mut out = Vec::new();
    for &x_hi_u16 in tiles {
        let x_hi = x_hi_u16 as u32;
        let w_hi = x_hi.count_ones();
        if w_hi > p.w || p.w - w_hi > 16 {
            continue;
        }
        let w_lo = (p.w - w_hi) as usize;
        let hi_s = x_hi << 16;
        for &x_lo_u16 in &lo_words[lo_offsets[w_lo] as usize..lo_offsets[w_lo + 1] as usize] {
            let x = hi_s | (x_lo_u16 as u32);
            if code.iter().all(|&c| (x & c).count_ones() <= max_ov) {
                out.push(x);
            }
        }
    }
    out.sort_unstable();
    out
}

/// Naive CPU brute-force reference for zero-trust reservoir parity verification.
pub fn cpu_bruteforce_reservoir_tiles(
    p: CwcParams,
    code: &[u32],
    max_k: usize,
    tiles: &[u16],
    lo_words: &[u16],
    lo_offsets: &[u32; 18],
) -> Vec<(u32, Vec<u16>)> {
    let max_ov = p.max_overlap();
    let mut out = Vec::new();
    for &x_hi_u16 in tiles {
        let x_hi = x_hi_u16 as u32;
        let w_hi = x_hi.count_ones();
        if w_hi > p.w || p.w - w_hi > 16 {
            continue;
        }
        let w_lo = (p.w - w_hi) as usize;
        let hi_s = x_hi << 16;
        for &x_lo_u16 in &lo_words[lo_offsets[w_lo] as usize..lo_offsets[w_lo + 1] as usize] {
            let x = hi_s | (x_lo_u16 as u32);
            let mut conf = Vec::new();
            for (j, &c) in code.iter().enumerate() {
                if (x & c).count_ones() > max_ov {
                    conf.push(j as u16);
                    if conf.len() > max_k {
                        break;
                    }
                }
            }
            if conf.len() <= max_k {
                out.push((x, conf));
            }
        }
    }
    out.sort_unstable_by_key(|e| e.0);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Exhaustive 17^3 kill-bin soundness proof (AUDIT M1 / Section 6.2):
    /// Enumerate all 65,536 16-bit x_lo values to verify `bin == 255 <=> max popc(x_lo & c_lo) <= r`.
    #[test]
    fn kill_bin_exhaustive_17_cubed_soundness() {
        let tbl = build_kill_bin_table();
        let mut by_w: Vec<Vec<u16>> = vec![Vec::new(); 17];
        for x in 0u32..65536 {
            by_w[x.count_ones() as usize].push(x as u16);
        }
        for w_lo in 0..=16usize {
            for cl in 0..=16usize {
                // Representative c_lo of exact weight cl (symmetry across bit positions)
                let c_lo: u16 = if cl == 0 { 0 } else { ((1u32 << cl) - 1) as u16 };
                let max_ov_possible = by_w[w_lo]
                    .iter()
                    .map(|&x_lo| (x_lo & c_lo).count_ones() as usize)
                    .max()
                    .unwrap_or(0);
                for r in 0..=16usize {
                    let bin = tbl[(w_lo * 17 + cl) * 17 + r];
                    let impossible_to_conflict = max_ov_possible <= r;
                    assert_eq!(
                        bin == 255,
                        impossible_to_conflict,
                        "kill_bin mismatch at w_lo={w_lo}, cl={cl}, r={r}: bin={bin}, max_ov={max_ov_possible}"
                    );
                    if !impossible_to_conflict {
                        assert!(bin < 16, "active kill_bin must be in 0..16, got {bin}");
                    }
                }
            }
        }
    }
}
