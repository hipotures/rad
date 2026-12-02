//! Fast multi-threaded Rust sigma-equivariant flip-graph over F_{p^2} = F_p(i)
//! (p in {3, 7}, p == 3 mod 4) with canonical u64/u128 vector keys (O(1) collinearity!),
//! Gaussian descent (r_Gauss = s + 3p <= 24), and exact p-adic Hensel mod-p^2 lift testing.
//!
//! Moves (all 100% sigma-equivariant and verified exact on all 512 entries of T_O mod p):
//!   0. R-R flip
//!   1. R-R -> Conjugate Pair     ((s, p) -> (s-2, p+1))
//!   2. Conjugate Pair -> R-R     ((s, p) -> (s+2, p-1), when a mode is real up to scalar)
//!   3. R-Pair flip
//!   4. Pair-Pair flip            (matches both z2 and sigma(z2))
//!   5. Intra-Pair SL2(sigma) mix
//!   6. Exact Plus moves          (R+R -> 3R and P+P -> 3P)
//!   7. Automatic reductions      (R+R->R, Pair->R, R+Pair->R, Pair+Pair->Pair)

use std::collections::{HashMap, HashSet};
use std::env;
use std::fs;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

// ---------------------------------------------------------------------------
// PRNG
// ---------------------------------------------------------------------------

struct Rng(u64);
impl Rng {
    #[inline]
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        z ^ (z >> 31)
    }
    #[inline]
    fn usize(&mut self, n: usize) -> usize {
        (self.next_u64() as usize) % n
    }
}

// ---------------------------------------------------------------------------
// Cayley-Dickson octonion tensor
// ---------------------------------------------------------------------------

fn cd_conj(x: &[i32]) -> Vec<i32> {
    if x.len() == 1 { return vec![x[0]]; }
    let h = x.len() / 2;
    let mut r = cd_conj(&x[..h]);
    for &v in &x[h..] { r.push(-v); }
    r
}

fn cd_mul(x: &[i32], y: &[i32]) -> Vec<i32> {
    if x.len() == 1 { return vec![x[0] * y[0]]; }
    let h = x.len() / 2;
    let (a, b) = (&x[..h], &x[h..]);
    let (c, d) = (&y[..h], &y[h..]);
    let ac = cd_mul(a, c);
    let dsb = cd_mul(&cd_conj(d), b);
    let da = cd_mul(d, a);
    let bcs = cd_mul(b, &cd_conj(c));
    let mut r = Vec::with_capacity(x.len());
    for i in 0..h { r.push(ac[i] - dsb[i]); }
    for i in 0..h { r.push(da[i] + bcs[i]); }
    r
}

fn build_oct_tensor() -> [[[i32; 8]; 8]; 8] {
    let mut t = [[[0i32; 8]; 8]; 8];
    for a in 0..8 {
        let mut ea = [0i32; 8];
        ea[a] = 1;
        for b in 0..8 {
            let mut eb = [0i32; 8];
            eb[b] = 1;
            let p = cd_mul(&ea, &eb);
            for c in 0..8 { t[a][b][c] = p[c]; }
        }
    }
    t
}

// ---------------------------------------------------------------------------
// Fast F_p & F_{p^2} arithmetic (p in {3, 7})
// ---------------------------------------------------------------------------

#[inline]
fn mod_p(x: i32, p: i32) -> i32 {
    let r = x % p;
    if r < 0 { r + p } else { r }
}

#[inline]
fn inv_p(a: i32, p: i32) -> i32 {
    let a = mod_p(a, p);
    if p == 3 {
        return a; // 1->1, 2->2
    }
    if p == 7 {
        return [0, 1, 4, 5, 2, 3, 6][a as usize];
    }
    for x in 1..p {
        if (a * x) % p == 1 { return x; }
    }
    unreachable!()
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
struct Fp2 {
    re: i32,
    im: i32,
}

impl Fp2 {
    const ZERO: Fp2 = Fp2 { re: 0, im: 0 };
    const ONE: Fp2 = Fp2 { re: 1, im: 0 };

    #[inline] fn new(re: i32, im: i32, p: i32) -> Self { Self { re: mod_p(re, p), im: mod_p(im, p) } }
    #[inline] fn from_real(re: i32, p: i32) -> Self { Self { re: mod_p(re, p), im: 0 } }
    #[inline] fn is_zero(self) -> bool { self.re == 0 && self.im == 0 }
    #[inline] fn conj(self, p: i32) -> Self { Self { re: self.re, im: mod_p(-self.im, p) } }
    #[inline] fn neg(self, p: i32) -> Self { Self { re: mod_p(-self.re, p), im: mod_p(-self.im, p) } }
    #[inline] fn add(self, o: Self, p: i32) -> Self { Self { re: mod_p(self.re + o.re, p), im: mod_p(self.im + o.im, p) } }
    #[inline] fn sub(self, o: Self, p: i32) -> Self { Self { re: mod_p(self.re - o.re, p), im: mod_p(self.im - o.im, p) } }
    #[inline]
    fn mul(self, o: Self, p: i32) -> Self {
        Self {
            re: mod_p(self.re * o.re - self.im * o.im, p),
            im: mod_p(self.re * o.im + self.im * o.re, p),
        }
    }
    #[inline]
    fn inv(self, p: i32) -> Self {
        let norm = mod_p(self.re * self.re + self.im * self.im, p);
        let ni = inv_p(norm, p);
        Self { re: mod_p(self.re * ni, p), im: mod_p(-self.im * ni, p) }
    }
}

type VecR = [i32; 8];
type VecC = [Fp2; 8];

#[inline] fn to_c(v: &VecR) -> VecC { std::array::from_fn(|i| Fp2 { re: v[i], im: 0 }) }
#[inline] fn conj_c(v: &VecC, p: i32) -> VecC { std::array::from_fn(|i| v[i].conj(p)) }
#[inline] fn scale_r(v: &VecR, s: i32, p: i32) -> VecR { std::array::from_fn(|i| mod_p(v[i] * s, p)) }
#[inline] fn scale_c(v: &VecC, s: Fp2, p: i32) -> VecC { std::array::from_fn(|i| v[i].mul(s, p)) }
#[inline] fn add_scaled_r(a: &VecR, b: &VecR, s: i32, p: i32) -> VecR { std::array::from_fn(|i| mod_p(a[i] + b[i] * s, p)) }
#[inline] fn add_scaled_c(a: &VecC, b: &VecC, s: Fp2, p: i32) -> VecC { std::array::from_fn(|i| a[i].add(b[i].mul(s, p), p)) }

/// Canonical u64 key for a nonzero VecR (first nonzero entry scaled to 1); returns (0, 0) if zero.
/// Also returns the leading nonzero entry `lead` such that v == lead * canonical(v).
#[inline]
fn canon_key_r(v: &VecR, p: i32) -> (u64, i32) {
    for i in 0..8 {
        if v[i] != 0 {
            let lead = v[i];
            let inv = inv_p(lead, p);
            let mut key = 0u64;
            for k in 0..8 {
                key = (key << 4) | (mod_p(v[k] * inv, p) as u64);
            }
            return (key, lead);
        }
    }
    (0, 0)
}

/// Canonical u128 key for a nonzero VecC (first nonzero entry scaled to 1+0i);
/// also returns (is_real_up_to_scalar, real_key_if_so, lead).
#[inline]
fn canon_key_c(v: &VecC, p: i32) -> (u128, u64, Fp2) {
    for i in 0..8 {
        if !v[i].is_zero() {
            let lead = v[i];
            let inv = lead.inv(p);
            let mut key = 0u128;
            let mut rkey = 0u64;
            let mut all_real = true;
            for k in 0..8 {
                let q = v[k].mul(inv, p);
                key = (key << 8) | ((q.re as u128) << 4) | (q.im as u128);
                if q.im != 0 {
                    all_real = false;
                } else {
                    rkey = (rkey << 4) | (q.re as u64);
                }
            }
            return (key, if all_real { rkey } else { 0 }, lead);
        }
    }
    (0, 0, Fp2::ZERO)
}

#[derive(Clone, Debug)]
struct RealTerm {
    m: [VecR; 3],
    key: [u64; 3],
    lead: [i32; 3],
}

#[derive(Clone, Debug)]
struct PairTerm {
    m: [VecC; 3],
    key: [u128; 3],
    ckey: [u128; 3], // canonical key of conj(m[mode])
    rkey: [u64; 3],  // nonzero iff m[mode] is scalar multiple of a real vector (equals canon_key_r!)
    lead: [Fp2; 3],
}

impl RealTerm {
    fn from_vecs(m: [VecR; 3], p: i32) -> Option<Self> {
        let mut t = Self { m, key: [0; 3], lead: [0; 3] };
        if t.refresh(p) { Some(t) } else { None }
    }
    #[inline]
    fn refresh(&mut self, p: i32) -> bool {
        for mode in 0..3 {
            let (k, l) = canon_key_r(&self.m[mode], p);
            if k == 0 { return false; }
            self.key[mode] = k;
            self.lead[mode] = l;
        }
        true
    }
}

impl PairTerm {
    fn from_vecs(m: [VecC; 3], p: i32) -> Option<Self> {
        let mut t = Self { m, key: [0; 3], ckey: [0; 3], rkey: [0; 3], lead: [Fp2::ZERO; 3] };
        if t.refresh(p) { Some(t) } else { None }
    }
    #[inline]
    fn refresh(&mut self, p: i32) -> bool {
        for mode in 0..3 {
            let (k, rk, l) = canon_key_c(&self.m[mode], p);
            if k == 0 { return false; }
            self.key[mode] = k;
            self.rkey[mode] = rk;
            self.lead[mode] = l;
            let cm = conj_c(&self.m[mode], p);
            let (ck, _, _) = canon_key_c(&cm, p);
            self.ckey[mode] = ck;
        }
        true
    }
    fn conj(&self, p: i32) -> Self {
        Self::from_vecs([conj_c(&self.m[0], p), conj_c(&self.m[1], p), conj_c(&self.m[2], p)], p).unwrap()
    }
}

#[derive(Clone, Debug)]
struct State {
    p: i32,
    reals: Vec<RealTerm>,
    pairs: Vec<PairTerm>,
}

impl State {
    #[inline] fn r_c(&self) -> usize { self.reals.len() + 2 * self.pairs.len() }
    #[inline] fn r_gauss(&self) -> usize { self.reals.len() + 3 * self.pairs.len() }

    fn verify_exact(&self, oct: &[[[i32; 8]; 8]; 8]) -> bool {
        let p = self.p;
        let mut t = [[[0i32; 8]; 8]; 8];
        for r in &self.reals {
            for a in 0..8 {
                if r.m[0][a] == 0 { continue; }
                for b in 0..8 {
                    let ab = mod_p(r.m[0][a] * r.m[1][b], p);
                    if ab == 0 { continue; }
                    for c in 0..8 {
                        if r.m[2][c] != 0 {
                            t[a][b][c] = mod_p(t[a][b][c] + ab * r.m[2][c], p);
                        }
                    }
                }
            }
        }
        for pr in &self.pairs {
            for a in 0..8 {
                let ua = pr.m[0][a];
                if ua.is_zero() { continue; }
                for b in 0..8 {
                    let vb = pr.m[1][b];
                    if vb.is_zero() { continue; }
                    let uv = ua.mul(vb, p);
                    for c in 0..8 {
                        let wc = pr.m[2][c];
                        if wc.is_zero() { continue; }
                        let z = uv.mul(wc, p);
                        t[a][b][c] = mod_p(t[a][b][c] + 2 * z.re, p);
                    }
                }
            }
        }
        for a in 0..8 {
            for b in 0..8 {
                for c in 0..8 {
                    if t[a][b][c] != mod_p(oct[a][b][c], p) { return false; }
                }
            }
        }
        true
    }

    fn hash_sig(&self) -> u64 {
        let mut items: Vec<u64> = Vec::with_capacity(self.reals.len() + self.pairs.len());
        for r in &self.reals {
            let mut h = r.key[0].wrapping_mul(0x9e3779b97f4a7c15) ^ r.key[1].rotate_left(19) ^ r.key[2].rotate_left(41);
            let prod = mod_p(r.lead[0] * r.lead[1] * r.lead[2], self.p) as u64;
            h = (h ^ prod).wrapping_mul(0xbf58476d1ce4e5b9);
            items.push(h);
        }
        for pr in &self.pairs {
            let h1 = (pr.key[0] as u64) ^ ((pr.key[0] >> 64) as u64).rotate_left(7)
                ^ (pr.key[1] as u64).rotate_left(17) ^ (pr.key[2] as u64).rotate_left(31);
            let h2 = (pr.ckey[0] as u64) ^ ((pr.ckey[0] >> 64) as u64).rotate_left(7)
                ^ (pr.ckey[1] as u64).rotate_left(17) ^ (pr.ckey[2] as u64).rotate_left(31);
            items.push(h1.min(h2) ^ h1.max(h2).rotate_left(23));
        }
        items.sort_unstable();
        let mut out = ((self.reals.len() as u64) << 32) | (self.pairs.len() as u64);
        for v in items {
            out = (out ^ v).wrapping_mul(0x9e3779b97f4a7c15);
        }
        out
    }

    /// Ultra-fast O(1)-key exact reductions across all terms.
    fn reduce_all(&mut self) {
        let p = self.p;
        loop {
            let mut changed = false;

            // 1. Pair with 2 real modes collapses to 1 RealTerm (or 0)
            'p_col: for i in 0..self.pairs.len() {
                for free_m in 0..3 {
                    let m1 = (free_m + 1) % 3;
                    let m2 = (free_m + 2) % 3;
                    if self.pairs[i].rkey[m1] != 0 && self.pairs[i].rkey[m2] != 0 {
                        let l1 = self.pairs[i].lead[m1];
                        let l2 = self.pairs[i].lead[m2];
                        let l1i = l1.inv(p);
                        let l2i = l2.inv(p);
                        let mut r1 = [0i32; 8];
                        let mut r2 = [0i32; 8];
                        for k in 0..8 {
                            r1[k] = self.pairs[i].m[m1][k].mul(l1i, p).re;
                            r2[k] = self.pairs[i].m[m2][k].mul(l2i, p).re;
                        }
                        let l12 = l1.mul(l2, p);
                        let mut rf = [0i32; 8];
                        for k in 0..8 {
                            rf[k] = mod_p(2 * self.pairs[i].m[free_m][k].mul(l12, p).re, p);
                        }
                        self.pairs.swap_remove(i);
                        let mut vecs = [[0i32; 8]; 3];
                        vecs[m1] = r1; vecs[m2] = r2; vecs[free_m] = rf;
                        if let Some(rt) = RealTerm::from_vecs(vecs, p) {
                            self.reals.push(rt);
                        }
                        changed = true;
                        break 'p_col;
                    }
                }
            }
            if changed { continue; }

            // 2. Two RealTerms collinear in 2 modes -> merge (O(1) key comparison!)
            'rr: for i in 0..self.reals.len() {
                let ki = self.reals[i].key;
                for j in (i + 1)..self.reals.len() {
                    let kj = self.reals[j].key;
                    let eq0 = ki[0] == kj[0];
                    let eq1 = ki[1] == kj[1];
                    let eq2 = ki[2] == kj[2];
                    if (eq0 as u8) + (eq1 as u8) + (eq2 as u8) >= 2 {
                        let free_m = if !eq0 { 0 } else if !eq1 { 1 } else { 2 };
                        let m1 = (free_m + 1) % 3;
                        let m2 = (free_m + 2) % 3;
                        let l1 = mod_p(self.reals[j].lead[m1] * inv_p(self.reals[i].lead[m1], p), p);
                        let l2 = mod_p(self.reals[j].lead[m2] * inv_p(self.reals[i].lead[m2], p), p);
                        let l12 = mod_p(l1 * l2, p);
                        let bj = self.reals[j].m[free_m];
                        self.reals[i].m[free_m] = add_scaled_r(&self.reals[i].m[free_m], &bj, l12, p);
                        self.reals.swap_remove(j);
                        if !self.reals[i].refresh(p) {
                            self.reals.swap_remove(i);
                        }
                        changed = true;
                        break 'rr;
                    }
                }
            }
            if changed { continue; }

            // 3. RealTerm + PairTerm collinear in 2 modes -> merge into RealTerm!
            'rp: for ri in 0..self.reals.len() {
                let kr = self.reals[ri].key;
                for pi in 0..self.pairs.len() {
                    let kp = self.pairs[pi].rkey;
                    let eq0 = kp[0] == kr[0];
                    let eq1 = kp[1] == kr[1];
                    let eq2 = kp[2] == kr[2];
                    if (eq0 as u8) + (eq1 as u8) + (eq2 as u8) >= 2 {
                        let free_m = if !eq0 { 0 } else if !eq1 { 1 } else { 2 };
                        let m1 = (free_m + 1) % 3;
                        let m2 = (free_m + 2) % 3;
                        let l1 = self.pairs[pi].lead[m1].mul(Fp2::from_real(inv_p(self.reals[ri].lead[m1], p), p), p);
                        let l2 = self.pairs[pi].lead[m2].mul(Fp2::from_real(inv_p(self.reals[ri].lead[m2], p), p), p);
                        let l12 = l1.mul(l2, p);
                        for k in 0..8 {
                            let add_v = mod_p(2 * self.pairs[pi].m[free_m][k].mul(l12, p).re, p);
                            self.reals[ri].m[free_m][k] = mod_p(self.reals[ri].m[free_m][k] + add_v, p);
                        }
                        self.pairs.swap_remove(pi);
                        if !self.reals[ri].refresh(p) {
                            self.reals.swap_remove(ri);
                        }
                        changed = true;
                        break 'rp;
                    }
                }
            }
            if changed { continue; }

            // 4. Two PairTerms collinear in 2 modes (checking both z2 and conj(z2))
            'pp: for i in 0..self.pairs.len() {
                let ki = self.pairs[i].key;
                for j in (i + 1)..self.pairs.len() {
                    for use_conj in [false, true] {
                        let kj = if use_conj { self.pairs[j].ckey } else { self.pairs[j].key };
                        let eq0 = ki[0] == kj[0];
                        let eq1 = ki[1] == kj[1];
                        let eq2 = ki[2] == kj[2];
                        if (eq0 as u8) + (eq1 as u8) + (eq2 as u8) >= 2 {
                            let pj = if use_conj { self.pairs[j].conj(p) } else { self.pairs[j].clone() };
                            let free_m = if !eq0 { 0 } else if !eq1 { 1 } else { 2 };
                            let m1 = (free_m + 1) % 3;
                            let m2 = (free_m + 2) % 3;
                            let l1 = pj.lead[m1].mul(self.pairs[i].lead[m1].inv(p), p);
                            let l2 = pj.lead[m2].mul(self.pairs[i].lead[m2].inv(p), p);
                            let l12 = l1.mul(l2, p);
                            self.pairs[i].m[free_m] = add_scaled_c(&self.pairs[i].m[free_m], &pj.m[free_m], l12, p);
                            self.pairs.swap_remove(j);
                            if !self.pairs[i].refresh(p) {
                                self.pairs.swap_remove(i);
                            }
                            changed = true;
                            break 'pp;
                        }
                    }
                }
            }
            if changed { continue; }

            break;
        }
    }

    /// Fast O(1)-key move selection and execution!
    fn random_step(&mut self, rng: &mut Rng, max_pairs: usize, moves: &mut Vec<(u8, usize, usize, usize, u8)>) -> bool {
        let p = self.p;
        moves.clear();
        let nr = self.reals.len();
        let np = self.pairs.len();
        let allow_create = np < max_pairs && (rng.usize(16) == 0);
        let allow_intra = rng.usize(4) == 0;

        for i in 0..nr {
            let ki = self.reals[i].key;
            for j in (i + 1)..nr {
                let kj = self.reals[j].key;
                if ki[0] == kj[0] { moves.push((0, i, j, 0, 0)); if allow_create { moves.push((1, i, j, 0, 0)); } }
                if ki[1] == kj[1] { moves.push((0, i, j, 1, 0)); if allow_create { moves.push((1, i, j, 1, 0)); } }
                if ki[2] == kj[2] { moves.push((0, i, j, 2, 0)); if allow_create { moves.push((1, i, j, 2, 0)); } }
            }
        }
        for pi in 0..np {
            let rk = self.pairs[pi].rkey;
            for m in 0..3 {
                if rk[m] != 0 {
                    moves.push((2, pi, 0, m, 0));
                    if allow_intra { moves.push((5, pi, 0, m, 0)); }
                }
            }
        }
        for ri in 0..nr {
            let kr = self.reals[ri].key;
            for pi in 0..np {
                let kp = self.pairs[pi].rkey;
                if kp[0] == kr[0] { moves.push((3, ri, pi, 0, 0)); }
                if kp[1] == kr[1] { moves.push((3, ri, pi, 1, 0)); }
                if kp[2] == kr[2] { moves.push((3, ri, pi, 2, 0)); }
            }
        }
        for i in 0..np {
            let ki = self.pairs[i].key;
            for j in (i + 1)..np {
                let kj = self.pairs[j].key;
                let kjc = self.pairs[j].ckey;
                if ki[0] == kj[0] { moves.push((4, i, j, 0, 0)); }
                if ki[1] == kj[1] { moves.push((4, i, j, 1, 0)); }
                if ki[2] == kj[2] { moves.push((4, i, j, 2, 0)); }
                if ki[0] == kjc[0] { moves.push((4, i, j, 0, 1)); }
                if ki[1] == kjc[1] { moves.push((4, i, j, 1, 1)); }
                if ki[2] == kjc[2] { moves.push((4, i, j, 2, 1)); }
            }
        }

        if moves.is_empty() {
            return false;
        }
        let &(kind, a, b, m, extra) = &moves[rng.usize(moves.len())];
        let (m1, m2) = if rng.usize(2) == 0 {
            ((m + 1) % 3, (m + 2) % 3)
        } else {
            ((m + 2) % 3, (m + 1) % 3)
        };

        match kind {
            0 => {
                // R-R flip: m[b] = lam * m[a]
                let lam = mod_p(self.reals[b].lead[m] * inv_p(self.reals[a].lead[m], p), p);
                let alpha = (rng.usize((p - 1) as usize) as i32) + 1;
                let va = self.reals[a].m[m1];
                let wb = self.reals[b].m[m2];
                self.reals[b].m[m1] = add_scaled_r(&self.reals[b].m[m1], &va, alpha, p);
                self.reals[a].m[m2] = add_scaled_r(&self.reals[a].m[m2], &wb, mod_p(-alpha * lam, p), p);
                let ok_b = self.reals[b].refresh(p);
                let ok_a = self.reals[a].refresh(p);
                if !ok_b { self.reals.swap_remove(b); }
                if !ok_a { self.reals.swap_remove(a); }
            }
            1 => {
                // R-R -> Pair
                let lam = mod_p(self.reals[b].lead[m] * inv_p(self.reals[a].lead[m], p), p);
                let inv2 = inv_p(2, p);
                let ua = scale_r(&self.reals[a].m[m], inv2, p);
                let va = self.reals[a].m[m1];
                let vb = self.reals[b].m[m1];
                let wa = self.reals[a].m[m2];
                let wb = scale_r(&self.reals[b].m[m2], lam, p);
                let mut vecs = [[Fp2::ZERO; 8]; 3];
                vecs[m] = to_c(&ua);
                for k in 0..8 {
                    vecs[m1][k] = Fp2::new(va[k], vb[k], p);
                    vecs[m2][k] = Fp2::new(wa[k], -wb[k], p);
                }
                self.reals.swap_remove(b);
                self.reals.swap_remove(a);
                if let Some(pt) = PairTerm::from_vecs(vecs, p) {
                    self.pairs.push(pt);
                }
            }
            2 => {
                // Pair -> R-R
                let lam = self.pairs[a].lead[m];
                let lami = lam.inv(p);
                let mut u0 = [0i32; 8];
                for k in 0..8 { u0[k] = self.pairs[a].m[m][k].mul(lami, p).re; }
                let vm = self.pairs[a].m[m1];
                let wm = scale_c(&self.pairs[a].m[m2], lam, p);
                let mut v1 = [[0i32; 8]; 3];
                let mut v2 = [[0i32; 8]; 3];
                v1[m] = u0; v2[m] = u0;
                for k in 0..8 {
                    v1[m1][k] = mod_p(2 * vm[k].re, p);
                    v1[m2][k] = wm[k].re;
                    v2[m1][k] = mod_p(-2 * vm[k].im, p);
                    v2[m2][k] = wm[k].im;
                }
                self.pairs.swap_remove(a);
                if let Some(t1) = RealTerm::from_vecs(v1, p) { self.reals.push(t1); }
                if let Some(t2) = RealTerm::from_vecs(v2, p) { self.reals.push(t2); }
            }
            3 => {
                // R-Pair flip
                let lam = self.pairs[b].lead[m].mul(Fp2::from_real(inv_p(self.reals[a].lead[m], p), p), p);
                self.pairs[b].m[m] = to_c(&self.reals[a].m[m]);
                self.pairs[b].m[m2] = scale_c(&self.pairs[b].m[m2], lam, p);
                let alpha = loop {
                    let ar = rng.usize(p as usize) as i32;
                    let ai = rng.usize(p as usize) as i32;
                    if ar != 0 || ai != 0 { break Fp2 { re: ar, im: ai }; }
                };
                let v0c = to_c(&self.reals[a].m[m1]);
                self.pairs[b].m[m1] = add_scaled_c(&self.pairs[b].m[m1], &v0c, alpha, p);
                for k in 0..8 {
                    let aw = alpha.mul(self.pairs[b].m[m2][k], p);
                    self.reals[a].m[m2][k] = mod_p(self.reals[a].m[m2][k] - 2 * aw.re, p);
                }
                if !self.pairs[b].refresh(p) { self.pairs.swap_remove(b); }
                if !self.reals[a].refresh(p) { self.reals.swap_remove(a); }
            }
            4 => {
                // Pair-Pair flip
                if extra == 1 {
                    self.pairs[b] = self.pairs[b].conj(p);
                }
                let lam = self.pairs[b].lead[m].mul(self.pairs[a].lead[m].inv(p), p);
                let alpha = loop {
                    let ar = rng.usize(p as usize) as i32;
                    let ai = rng.usize(p as usize) as i32;
                    if ar != 0 || ai != 0 { break Fp2 { re: ar, im: ai }; }
                };
                let va = self.pairs[a].m[m1];
                let wb = self.pairs[b].m[m2];
                self.pairs[b].m[m1] = add_scaled_c(&self.pairs[b].m[m1], &va, alpha, p);
                let neg_al = alpha.mul(lam, p).neg(p);
                self.pairs[a].m[m2] = add_scaled_c(&self.pairs[a].m[m2], &wb, neg_al, p);
                let ok_b = self.pairs[b].refresh(p);
                let ok_a = self.pairs[a].refresh(p);
                if !ok_b { self.pairs.swap_remove(b); }
                if !ok_a { self.pairs.swap_remove(a); }
            }
            5 => {
                // Intra-Pair SL2(sigma) mix
                let lam = self.pairs[a].lead[m];
                let lami = lam.inv(p);
                let mut u0 = [0i32; 8];
                for k in 0..8 { u0[k] = self.pairs[a].m[m][k].mul(lami, p).re; }
                self.pairs[a].m[m] = to_c(&u0);
                self.pairs[a].m[m2] = scale_c(&self.pairs[a].m[m2], lam, p);
                let (ma, mb, det) = loop {
                    let a1 = Fp2 { re: rng.usize(p as usize) as i32, im: rng.usize(p as usize) as i32 };
                    let b1 = Fp2 { re: rng.usize(p as usize) as i32, im: rng.usize(p as usize) as i32 };
                    let na = mod_p(a1.re * a1.re + a1.im * a1.im, p);
                    let nb = mod_p(b1.re * b1.re + b1.im * b1.im, p);
                    let d = mod_p(na - nb, p);
                    if d != 0 && !b1.is_zero() { break (a1, b1, d); }
                };
                let det_inv = Fp2::from_real(inv_p(det, p), p);
                let v = self.pairs[a].m[m1];
                let vc = conj_c(&v, p);
                let w = self.pairs[a].m[m2];
                let wc = conj_c(&w, p);
                let mac = ma.conj(p);
                let mbc = mb.conj(p);
                for k in 0..8 {
                    self.pairs[a].m[m1][k] = ma.mul(v[k], p).add(mb.mul(vc[k], p), p);
                    self.pairs[a].m[m2][k] = mac.mul(w[k], p).sub(mbc.mul(wc[k], p), p).mul(det_inv, p);
                }
                if !self.pairs[a].refresh(p) { self.pairs.swap_remove(a); }
            }
            _ => unreachable!(),
        }

        self.reduce_all();
        true
    }

    fn random_plus(&mut self, rng: &mut Rng) -> bool {
        let p = self.p;
        let can_rr = self.reals.len() >= 2;
        let can_pp = self.pairs.len() >= 2;
        if !can_rr && !can_pp { return false; }
        let use_pp = if can_rr && can_pp { rng.usize(4) == 0 } else { can_pp };
        let perm = rng.usize(3);
        let (m0, m1, m2) = (perm, (perm + 1) % 3, (perm + 2) % 3);

        if !use_pp {
            let i = rng.usize(self.reals.len());
            let mut j = rng.usize(self.reals.len() - 1);
            if j >= i { j += 1; }
            let u1 = self.reals[i].m[m0]; let v1 = self.reals[i].m[m1]; let w1 = self.reals[i].m[m2];
            let u2 = self.reals[j].m[m0]; let v2 = self.reals[j].m[m1]; let w2 = self.reals[j].m[m2];
            let mut a1 = [[0i32; 8]; 3]; let mut a2 = [[0i32; 8]; 3]; let mut a3 = [[0i32; 8]; 3];
            a1[m0] = u1; a1[m1] = add_scaled_r(&v1, &v2, p - 1, p); a1[m2] = w1;
            a2[m0] = add_scaled_r(&u1, &u2, 1, p); a2[m1] = v2; a2[m2] = w1;
            a3[m0] = u2; a3[m1] = v2; a3[m2] = add_scaled_r(&w2, &w1, p - 1, p);
            let (hi, lo) = if i > j { (i, j) } else { (j, i) };
            self.reals.swap_remove(hi); self.reals.swap_remove(lo);
            if let Some(t) = RealTerm::from_vecs(a1, p) { self.reals.push(t); }
            if let Some(t) = RealTerm::from_vecs(a2, p) { self.reals.push(t); }
            if let Some(t) = RealTerm::from_vecs(a3, p) { self.reals.push(t); }
        } else {
            let i = rng.usize(self.pairs.len());
            let mut j = rng.usize(self.pairs.len() - 1);
            if j >= i { j += 1; }
            let p1 = self.pairs[i].clone();
            let p2 = if rng.usize(2) == 0 { self.pairs[j].clone() } else { self.pairs[j].conj(p) };
            let neg1 = Fp2::from_real(p - 1, p);
            let mut a1 = [[Fp2::ZERO; 8]; 3]; let mut a2 = [[Fp2::ZERO; 8]; 3]; let mut a3 = [[Fp2::ZERO; 8]; 3];
            a1[m0] = p1.m[m0]; a1[m1] = add_scaled_c(&p1.m[m1], &p2.m[m1], neg1, p); a1[m2] = p1.m[m2];
            a2[m0] = add_scaled_c(&p1.m[m0], &p2.m[m0], Fp2::ONE, p); a2[m1] = p2.m[m1]; a2[m2] = p1.m[m2];
            a3[m0] = p2.m[m0]; a3[m1] = p2.m[m1]; a3[m2] = add_scaled_c(&p2.m[m2], &p1.m[m2], neg1, p);
            let (hi, lo) = if i > j { (i, j) } else { (j, i) };
            self.pairs.swap_remove(hi); self.pairs.swap_remove(lo);
            if let Some(t) = PairTerm::from_vecs(a1, p) { self.pairs.push(t); }
            if let Some(t) = PairTerm::from_vecs(a2, p) { self.pairs.push(t); }
            if let Some(t) = PairTerm::from_vecs(a3, p) { self.pairs.push(t); }
        }
        self.reduce_all();
        true
    }
}

// ---------------------------------------------------------------------------
// Exact mod p -> p^2 Hensel obstruction checker
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy)]
struct LiftCheck {
    null_real_terms: usize,
    null_pair_terms: usize,
    fixed_mod_p2_ok: bool,
    full_mod_p2_ok: bool,
    jac_rank_full: usize,
}

#[inline]
fn center_p(x: i32, p: i32) -> i32 {
    let r = mod_p(x, p);
    if r > p / 2 { r - p } else { r }
}

fn solve_linear_mod_p(a_in: &[i32], b_in: &[i32], m: usize, n: usize, p: i32) -> (bool, usize) {
    let mut a = a_in.to_vec();
    let mut b = b_in.to_vec();
    let mut row = 0usize;
    for col in 0..n {
        if row >= m { break; }
        let mut piv = None;
        for r in row..m {
            if a[r * n + col] != 0 { piv = Some(r); break; }
        }
        let Some(pr) = piv else { continue; };
        if pr != row {
            for c in col..n { a.swap(row * n + c, pr * n + c); }
            b.swap(row, pr);
        }
        let inv = inv_p(a[row * n + col], p);
        for c in col..n { a[row * n + c] = mod_p(a[row * n + c] * inv, p); }
        b[row] = mod_p(b[row] * inv, p);
        for r in (row + 1)..m {
            let f = a[r * n + col];
            if f != 0 {
                for c in col..n { a[r * n + c] = mod_p(a[r * n + c] - f * a[row * n + c], p); }
                b[r] = mod_p(b[r] - f * b[row], p);
            }
        }
        row += 1;
    }
    for r in row..m {
        if b[r] != 0 { return (false, row); }
    }
    (true, row)
}

fn check_hensel_mod_p2(st: &State, oct: &[[[i32; 8]; 8]; 8]) -> LiftCheck {
    let p = st.p;
    let mut null_real = 0usize;
    for rt in &st.reals {
        if (0..3).any(|m| mod_p(rt.m[m].iter().map(|&v| v * v).sum(), p) == 0) {
            null_real += 1;
        }
    }
    let mut null_pair = 0usize;
    for pt in &st.pairs {
        if (0..3).any(|m| {
            let mut q = Fp2::ZERO;
            for k in 0..8 { q = q.add(pt.m[m][k].mul(pt.m[m][k], p), p); }
            q.is_zero()
        }) {
            null_pair += 1;
        }
    }

    let nr = st.reals.len();
    let np = st.pairs.len();
    let reals_z: Vec<[[i32; 8]; 3]> = st.reals.iter().map(|rt| {
        std::array::from_fn(|m| std::array::from_fn(|k| center_p(rt.m[m][k], p)))
    }).collect();
    let pairs_z: Vec<[[(i32, i32); 8]; 3]> = st.pairs.iter().map(|pt| {
        std::array::from_fn(|m| std::array::from_fn(|k| (center_p(pt.m[m][k].re, p), center_p(pt.m[m][k].im, p))))
    }).collect();

    let mut rhs = vec![0i32; 512];
    for a in 0..8 {
        for b in 0..8 {
            for c in 0..8 {
                let mut sum: i64 = -(oct[a][b][c] as i64);
                for rt in &reals_z {
                    sum += (rt[0][a] as i64) * (rt[1][b] as i64) * (rt[2][c] as i64);
                }
                for pt in &pairs_z {
                    let (ur, ui) = pt[0][a]; let (vr, vi) = pt[1][b]; let (wr, wi) = pt[2][c];
                    let uvr = (ur as i64) * (vr as i64) - (ui as i64) * (vi as i64);
                    let uvi = (ur as i64) * (vi as i64) + (ui as i64) * (vr as i64);
                    sum += 2 * (uvr * (wr as i64) - uvi * (wi as i64));
                }
                debug_assert_eq!(sum % (p as i64), 0);
                rhs[a * 64 + b * 8 + c] = mod_p(-((sum / (p as i64)) as i32), p);
            }
        }
    }

    let n_full = 24 * nr + 48 * np;
    let mut j_full = vec![0i32; 512 * n_full];
    let mut active_cols = Vec::new();
    for r in 0..nr {
        let base = 24 * r;
        let rt = &reals_z[r];
        for m in 0..3 { for k in 0..8 { if rt[m][k] != 0 { active_cols.push(base + 8 * m + k); } } }
        for a in 0..8 {
            let ua = rt[0][a];
            for b in 0..8 {
                let vb = rt[1][b];
                for c in 0..8 {
                    let wc = rt[2][c];
                    let roff = (a * 64 + b * 8 + c) * n_full + base;
                    j_full[roff + a] = mod_p(j_full[roff + a] + vb * wc, p);
                    j_full[roff + 8 + b] = mod_p(j_full[roff + 8 + b] + ua * wc, p);
                    j_full[roff + 16 + c] = mod_p(j_full[roff + 16 + c] + ua * vb, p);
                }
            }
        }
    }
    for q in 0..np {
        let base = 24 * nr + 48 * q;
        let pt = &pairs_z[q];
        for m in 0..3 {
            for k in 0..8 {
                if pt[m][k].0 != 0 { active_cols.push(base + 16 * m + k); }
                if pt[m][k].1 != 0 { active_cols.push(base + 16 * m + 8 + k); }
            }
        }
        for a in 0..8 {
            let (ur, ui) = pt[0][a];
            for b in 0..8 {
                let (vr, vi) = pt[1][b];
                let uvr = ur * vr - ui * vi; let uvi = ur * vi + ui * vr;
                for c in 0..8 {
                    let (wr, wi) = pt[2][c];
                    let vwr = vr * wr - vi * wi; let vwi = vr * wi + vi * wr;
                    let uwr = ur * wr - ui * wi; let uwi = ur * wi + ui * wr;
                    let roff = (a * 64 + b * 8 + c) * n_full + base;
                    j_full[roff + a] = mod_p(j_full[roff + a] + 2 * vwr, p);
                    j_full[roff + 8 + a] = mod_p(j_full[roff + 8 + a] - 2 * vwi, p);
                    j_full[roff + 16 + b] = mod_p(j_full[roff + 16 + b] + 2 * uwr, p);
                    j_full[roff + 24 + b] = mod_p(j_full[roff + 24 + b] - 2 * uwi, p);
                    j_full[roff + 32 + c] = mod_p(j_full[roff + 32 + c] + 2 * uvr, p);
                    j_full[roff + 40 + c] = mod_p(j_full[roff + 40 + c] - 2 * uvi, p);
                }
            }
        }
    }

    let nf = active_cols.len();
    let mut j_fix = vec![0i32; 512 * nf];
    for row in 0..512 {
        for (ci, &col) in active_cols.iter().enumerate() {
            j_fix[row * nf + ci] = j_full[row * n_full + col];
        }
    }
    let (fixed_ok, _) = solve_linear_mod_p(&j_fix, &rhs, 512, nf, p);
    let (full_ok, jrk) = solve_linear_mod_p(&j_full, &rhs, 512, n_full, p);
    LiftCheck {
        null_real_terms: null_real,
        null_pair_terms: null_pair,
        fixed_mod_p2_ok: fixed_ok,
        full_mod_p2_ok: full_ok,
        jac_rank_full: jrk,
    }
}

// ---------------------------------------------------------------------------
// Seed loaders
// ---------------------------------------------------------------------------

fn parse_rat_mod_p(tok: &str, p: i32) -> i32 {
    if let Some((a, b)) = tok.split_once('/') {
        let num: i32 = a.parse().unwrap();
        let den: i32 = b.parse().unwrap();
        mod_p(num * inv_p(den, p), p)
    } else {
        mod_p(tok.parse::<i32>().unwrap(), p)
    }
}

fn load_fmm_scheme_mod_p(path: &str, p: i32) -> State {
    let txt = fs::read_to_string(path).expect("read seed");
    let mut reals = Vec::new();
    for line in txt.lines() {
        let l = line.trim();
        if l.is_empty() || l.starts_with('#') || l.starts_with("shape=") { continue; }
        let body = if let Some((_, rhs)) = l.split_once(':') { rhs.trim() } else { l };
        if body.contains('|') {
            let groups: Vec<&str> = body.split('|').collect();
            if groups.len() == 3 {
                let mut vecs = [[0i32; 8]; 3];
                let mut ok = true;
                for mode in 0..3 {
                    let toks: Vec<&str> = groups[mode].split(',').map(|s| s.trim()).filter(|s| !s.is_empty()).collect();
                    if toks.len() != 8 { ok = false; break; }
                    for k in 0..8 { vecs[mode][k] = parse_rat_mod_p(toks[k], p); }
                }
                if ok {
                    if let Some(rt) = RealTerm::from_vecs(vecs, p) { reals.push(rt); }
                }
            }
        } else {
            // Compact F3 format: "000++00+ +0--++-0 0-0+00++"
            let groups: Vec<&str> = body.split_whitespace().collect();
            if groups.len() == 3 && groups.iter().all(|g| g.len() == 8) {
                let mut vecs = [[0i32; 8]; 3];
                let mut ok = true;
                for mode in 0..3 {
                    for (k, ch) in groups[mode].chars().enumerate() {
                        vecs[mode][k] = match ch {
                            '0' => 0,
                            '+' | '1' => 1,
                            '-' | '2' => mod_p(-1, p),
                            _ => { ok = false; 0 }
                        };
                    }
                }
                if ok {
                    if let Some(rt) = RealTerm::from_vecs(vecs, p) { reals.push(rt); }
                }
            }
        }
    }
    State { p, reals, pairs: Vec::new() }
}

fn naive_64_seed(oct: &[[[i32; 8]; 8]; 8], p: i32) -> State {
    let mut reals = Vec::new();
    for a in 0..8 {
        for b in 0..8 {
            for c in 0..8 {
                if oct[a][b][c] != 0 {
                    let mut vecs = [[0i32; 8]; 3];
                    vecs[0][a] = 1; vecs[1][b] = 1; vecs[2][c] = mod_p(oct[a][b][c], p);
                    reals.push(RealTerm::from_vecs(vecs, p).unwrap());
                }
            }
        }
    }
    State { p, reals, pairs: Vec::new() }
}

fn self_test(oct: &[[[i32; 8]; 8]; 8], seed_path: &str, p: i32) {
    let mut st = load_fmm_scheme_mod_p(seed_path, p);
    assert!(st.verify_exact(oct), "Seed failed verify_exact mod {}", p);
    let lc = check_hensel_mod_p2(&st, oct);
    println!(
        "[SELF-TEST p={}] Seed rank={} verified 512/512! Hensel mod p^2: fixed={} full={} Jrk={} null={}/{}",
        p, st.reals.len(), lc.fixed_mod_p2_ok, lc.full_mod_p2_ok, lc.jac_rank_full, lc.null_real_terms, st.reals.len()
    );
    assert!(lc.fixed_mod_p2_ok && lc.full_mod_p2_ok);
    let mut rng = Rng(0xabcdef1234567890 ^ (p as u64));
    let mut mv = Vec::new();
    for step in 0..500 {
        if step % 50 == 10 { st.random_plus(&mut rng); } else { st.random_step(&mut rng, 4, &mut mv); }
        assert!(st.verify_exact(oct), "Move broke exactness at step {} (p={})", step, p);
    }
    println!("[SELF-TEST p={}] 500 fast u64/u128 moves verified 100% exact! (s={}, pairs={})", p, st.reals.len(), st.pairs.len());
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let mut prime = 3i32;
    let mut threads = 12usize;
    let mut secs = 60u64;
    let mut max_pairs = 4usize;
    let mut seed_path = "runs/20261202T1230Z-octonion-r24-pool-subscheme-and-zorn-r21/results/octonion_r25_z12_nnz291.txt".to_string();
    let mut seed_r21_path: Option<String> = None;
    let mut out_json: Option<String> = None;

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--p" => { prime = args[i+1].parse().unwrap(); i += 2; }
            "--threads" => { threads = args[i+1].parse().unwrap(); i += 2; }
            "--secs" => { secs = args[i+1].parse().unwrap(); i += 2; }
            "--max-pairs" => { max_pairs = args[i+1].parse().unwrap(); i += 2; }
            "--seed" => { seed_path = args[i+1].clone(); i += 2; }
            "--seed-r21" => { seed_r21_path = Some(args[i+1].clone()); i += 2; }
            "--out" => { out_json = Some(args[i+1].clone()); i += 2; }
            other => { eprintln!("Unknown arg: {}", other); std::process::exit(1); }
        }
    }

    let oct = build_oct_tensor();
    self_test(&oct, &seed_path, prime);

    let mut seeds = vec![
        naive_64_seed(&oct, prime),
        load_fmm_scheme_mod_p(&seed_path, prime),
    ];
    if let Some(ref p21) = seed_r21_path {
        let s21 = load_fmm_scheme_mod_p(p21, prime);
        if s21.verify_exact(&oct) {
            println!("[SEED] Loaded verified rank-{} F_{} seed from {}", s21.reals.len(), prime, p21);
            seeds.push(s21);
        } else {
            eprintln!("[WARN] Optional seed {} did not verify mod {}, skipping.", p21, prime);
        }
    }

    println!(
        "=== Fast Sigma-Equivariant F_{}^2 = F_{}(i) Flip-Graph: {} threads, {} s, max_pairs={}, {} seeds ===",
        prime, prime, threads, secs, max_pairs, seeds.len()
    );

    let total_steps = Arc::new(AtomicU64::new(0));
    let total_hits = Arc::new(AtomicUsize::new(0));
    let global_best_c = Arc::new(AtomicUsize::new(999));
    let global_best_g = Arc::new(AtomicUsize::new(999));
    let seen_hashes: Arc<Mutex<HashSet<u64>>> = Arc::new(Mutex::new(HashSet::new()));
    let sp_counts: Arc<Mutex<HashMap<(usize, usize), [usize; 4]>>> = Arc::new(Mutex::new(HashMap::new()));
    let liftable_saved: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    // Shared elite pool of low-r_G states so all threads explore around discovered low-rank basins!
    let elite_pool: Arc<Mutex<Vec<State>>> = Arc::new(Mutex::new(seeds.clone()));

    let deadline = Instant::now() + Duration::from_secs(secs);
    let mut handles = Vec::new();

    for tid in 0..threads {
        let seeds_c = seeds.clone();
        let ts = Arc::clone(&total_steps);
        let th = Arc::clone(&total_hits);
        let gbc = Arc::clone(&global_best_c);
        let gbg = Arc::clone(&global_best_g);
        let sh = Arc::clone(&seen_hashes);
        let sc = Arc::clone(&sp_counts);
        let ls = Arc::clone(&liftable_saved);
        let ep = Arc::clone(&elite_pool);

        handles.push(thread::spawn(move || {
            let mut rng = Rng(0x9e3779b97f4a7c15u64 ^ ((tid as u64 + 1).wrapping_mul(0xbf58476d1ce4e5b9)) ^ ((prime as u64) << 40));
            let mut st = seeds_c[tid % seeds_c.len()].clone();
            let mut mv = Vec::with_capacity(256);
            let mut local_steps = 0u64;
            let mut no_improve = 0usize;
            let mut best_c = st.r_c();
            let mut best_g = st.r_gauss();
            gbc.fetch_min(best_c, Ordering::Relaxed);
            gbg.fetch_min(best_g, Ordering::Relaxed);

            while Instant::now() < deadline {
                let r_c = st.r_c();
                if no_improve > 30000 || r_c > best_c + 6 {
                    // Restart from elite pool or base seeds
                    let pool = ep.lock().unwrap();
                    st = pool[rng.usize(pool.len())].clone();
                    drop(pool);
                    // Do 1-3 Plus moves on low-rank restarts to jump across basins!
                    if st.r_c() <= 25 {
                        let n_plus = 1 + rng.usize(3);
                        for _ in 0..n_plus { st.random_plus(&mut rng); }
                    }
                    no_improve = 0;
                    best_c = st.r_c();
                    best_g = st.r_gauss();
                } else if r_c <= 27 && no_improve > 1200 && rng.usize(16) == 0 {
                    st.random_plus(&mut rng);
                } else if !st.random_step(&mut rng, max_pairs, &mut mv) {
                    st.random_plus(&mut rng);
                }

                local_steps += 1;
                if local_steps % 8192 == 0 {
                    ts.fetch_add(8192, Ordering::Relaxed);
                }

                let new_c = st.r_c();
                let new_g = st.r_gauss();
                if new_c < best_c {
                    best_c = new_c;
                    no_improve = 0;
                    gbc.fetch_min(new_c, Ordering::Relaxed);
                }
                if new_g < best_g {
                    best_g = new_g;
                    no_improve = 0;
                    gbg.fetch_min(new_g, Ordering::Relaxed);
                } else {
                    no_improve += 1;
                }

                if new_g <= 24 {
                    th.fetch_add(1, Ordering::Relaxed);
                    let h = st.hash_sig();
                    let is_new = {
                        let mut guard = sh.lock().unwrap();
                        if guard.len() < 4000 {
                            guard.insert(h)
                        } else {
                            false
                        }
                    };
                    if is_new {
                        {
                            let mut pool = ep.lock().unwrap();
                            if pool.len() < 64 {
                                pool.push(st.clone());
                            }
                        }
                        let lc = check_hensel_mod_p2(&st, &oct);
                        let key = (st.reals.len(), st.pairs.len());
                        let non_all_null = (lc.null_real_terms + lc.null_pair_terms) < (st.reals.len() + st.pairs.len());
                        {
                            let mut map = sc.lock().unwrap();
                            let e = map.entry(key).or_insert([0; 4]);
                            e[0] += 1;
                            if lc.fixed_mod_p2_ok { e[1] += 1; }
                            if lc.full_mod_p2_ok { e[2] += 1; }
                            if non_all_null { e[3] += 1; }
                        }
                        if lc.fixed_mod_p2_ok || lc.full_mod_p2_ok {
                            let mut saved = ls.lock().unwrap();
                            if saved.len() < 40 {
                                println!(
                                    "  >>> LIFTABLE MOD p^2! (s={}, p={}, r_C={}, r_G={}) fixed={} full={} Jrk={} null=({}/{}, {}/{}) hash={:016x}",
                                    key.0, key.1, new_c, new_g,
                                    lc.fixed_mod_p2_ok, lc.full_mod_p2_ok, lc.jac_rank_full,
                                    lc.null_real_terms, key.0, lc.null_pair_terms, key.1, h
                                );
                                let reals_s: Vec<String> = st.reals.iter().map(|rt| format!("{:?}", rt.m)).collect();
                                let pairs_s: Vec<String> = st.pairs.iter().map(|pt| {
                                    let v: Vec<Vec<[i32;2]>> = (0..3).map(|m| (0..8).map(|k| [pt.m[m][k].re, pt.m[m][k].im]).collect()).collect();
                                    format!("{:?}", v)
                                }).collect();
                                saved.push(format!(
                                    "{{\"p\":{},\"s\":{},\"pairs_cnt\":{},\"r_c\":{},\"r_gauss\":{},\"fixed_p2_ok\":{},\"full_p2_ok\":{},\"jac_rank\":{},\"null_real\":{},\"null_pair\":{},\"reals\":[{}],\"pairs\":[{}]}}",
                                    prime, key.0, key.1, new_c, new_g,
                                    lc.fixed_mod_p2_ok, lc.full_mod_p2_ok, lc.jac_rank_full,
                                    lc.null_real_terms, lc.null_pair_terms,
                                    reals_s.join(","), pairs_s.join(",")
                                ));
                            }
                        }
                    }
                }
            }
            ts.fetch_add(local_steps % 8192, Ordering::Relaxed);
        }));
    }

    for h in handles { h.join().unwrap(); }

    let steps = total_steps.load(Ordering::Relaxed);
    let hits = total_hits.load(Ordering::Relaxed);
    let map = sp_counts.lock().unwrap().clone();
    println!(
        "\n=== F_{}^2 Summary ({} s): total_steps={}, best_r_C={}, best_r_G={}, total_rG<=24_hits={}, unique_tested={} ===",
        prime, secs, steps,
        global_best_c.load(Ordering::Relaxed),
        global_best_g.load(Ordering::Relaxed),
        hits, seen_hashes.lock().unwrap().len()
    );
    println!("{:<12} {:>5} {:>6} {:>8} {:>10} {:>10} {:>12}", "(s, p)", "r_C", "r_G", "unique", "fixed_p2", "full_p2", "non_all_null");
    let mut keys: Vec<_> = map.keys().copied().collect();
    keys.sort_by_key(|&(s, p_cnt)| (s + 3 * p_cnt, p_cnt, s));
    for (s, p_cnt) in keys {
        let e = map[&(s, p_cnt)];
        println!(
            "({:>2}, {:>2})      {:>5} {:>6} {:>8} {:>10} {:>10} {:>12}",
            s, p_cnt, s + 2 * p_cnt, s + 3 * p_cnt, e[0], e[1], e[2], e[3]
        );
    }

    if let Some(path) = out_json {
        let saved = liftable_saved.lock().unwrap();
        fs::write(&path, format!("[\n{}\n]\n", saved.join(",\n"))).expect("write f9 json");
        println!("Wrote {} liftable records to {}", saved.len(), path);
    }
}
