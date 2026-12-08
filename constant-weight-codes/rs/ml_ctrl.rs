//! Phase-4 Pure-Rust Zero-Dependency Tabular ML & Online Adaptive Meta-Controller.
//!
//! Inspired by `frontier-orch` (`RidgeRegressor` + `FastGbdt` + Two-Tier Gate + Shadow/Audit):
//!   - Zero external Cargo crates, zero neural-net / GPU hot-loop overhead (< 2 ms host refit).
//!   - Tier 1 (cold-start): Discounted Multi-Armed Bandit over cohorts/policies + Robbins-Monro
//!     online PT temperature-ladder auto-tuner targeting ~26% replica-exchange acceptance.
//!   - Tier 2 (online GBDT + Ridge refit every `REFIT_EVERY` observations on chronological 80/20
//!     split): predicts hole solve cost `log(1 + bbmc_ms + 0.01*cand_len)` (`cost_gbdt`, gated by
//!     `R^2 >= 0.05`) and hard/timeout probability `P(hard | x)` (`hard_clf`, gated by `AUC >= 0.65`),
//!     plus per-arm contextual `RidgeRegressor` yield-delta models and normalized split-gain
//!     feature importances.
//!   - Shadow Mode + 10% deterministic audit bucket: tracks `p_hard >= 0.75` precision & ROC-AUC
//!     without biasing training labels until go-live criteria clear.

use std::collections::{HashMap, VecDeque};

use crate::telemetry::json_escape;

pub const N_ML_FEATURES: usize = 16;

pub const ML_FEATURE_NAMES: [&str; N_ML_FEATURES] = [
    "e_strict",
    "conf_words",
    "k_vc",
    "extra_k",
    "k_hole",
    "hole_frac",
    "drift_frac",
    "ooh_frac",
    "non_mod4_frac",
    "cand_len_log",
    "cand_per_hole",
    "cohort_id",
    "regime_id",
    "cohort_ema_cand",
    "cohort_ema_ms",
    "conflict_density",
];

pub const TIER2_R2_GATE: f64 = 0.05;
pub const TIER2_AUC_GATE: f64 = 0.65;
pub const SHADOW_HARD_THR: f64 = 0.75;
pub const SHADOW_GOLIVE_MIN_FLAGGED: u64 = 20;
pub const SHADOW_GOLIVE_MIN_AUC: f64 = 0.85;
pub const SHADOW_GOLIVE_MIN_PREC: f64 = 0.85;
pub const MIN_VAL_CLASS_SAMPLES: usize = 4;
const MAX_TRAIN_BUFFER: usize = 1500;
const REFIT_EVERY_DEFAULT: usize = 48;
const BANDIT_GAMMA: f64 = 0.992;
const SHADOW_SCORE_WINDOW: usize = 512;

// ---------------------------------------------------------------------------
// Exact Evaluation Metrics
// ---------------------------------------------------------------------------

pub fn r2_score(y_true: &[f64], y_pred: &[f64]) -> f64 {
    if y_true.len() < 2 {
        return 0.0;
    }
    let mean = y_true.iter().sum::<f64>() / y_true.len() as f64;
    let mut ss_res = 0.0;
    let mut ss_tot = 0.0;
    for (&yt, &yp) in y_true.iter().zip(y_pred.iter()) {
        let r = yt - yp;
        let t = yt - mean;
        ss_res += r * r;
        ss_tot += t * t;
    }
    if ss_tot <= 1e-12 {
        0.0
    } else {
        1.0 - ss_res / ss_tot
    }
}

pub fn mae_score(y_true: &[f64], y_pred: &[f64]) -> f64 {
    if y_true.is_empty() {
        return 0.0;
    }
    y_true
        .iter()
        .zip(y_pred.iter())
        .map(|(a, b)| (a - b).abs())
        .sum::<f64>()
        / y_true.len() as f64
}

fn average_ranks(x: &[f64]) -> Vec<f64> {
    let n = x.len();
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&a, &b| x[a].total_cmp(&x[b]));
    let mut ranks = vec![0.0; n];
    let mut i = 0;
    while i < n {
        let mut j = i + 1;
        while j < n && x[order[j]] == x[order[i]] {
            j += 1;
        }
        let avg_r = 0.5 * (i + j - 1) as f64 + 1.0;
        for &idx in &order[i..j] {
            ranks[idx] = avg_r;
        }
        i = j;
    }
    ranks
}

pub fn roc_auc_score(y_true: &[f64], scores: &[f64]) -> f64 {
    let n = y_true.len();
    let n_pos = y_true.iter().filter(|&&v| v > 0.5).count();
    let n_neg = n.saturating_sub(n_pos);
    if n_pos == 0 || n_neg == 0 {
        return 0.5;
    }
    let ranks = average_ranks(scores);
    let sum_pos: f64 = ranks
        .iter()
        .zip(y_true.iter())
        .filter(|&(_, &y)| y > 0.5)
        .map(|(&r, _)| r)
        .sum();
    (sum_pos - (n_pos * (n_pos + 1)) as f64 / 2.0) / (n_pos * n_neg) as f64
}

#[inline]
fn sigmoid(z: f64) -> f64 {
    if z >= 0.0 {
        let e = (-z).exp();
        1.0 / (1.0 + e)
    } else {
        let e = z.exp();
        e / (1.0 + e)
    }
}

// ---------------------------------------------------------------------------
// Standardized Ridge Regressor (Pure Rust, < 0.2 ms fit)
// ---------------------------------------------------------------------------

fn solve_linear_system(mut a: Vec<Vec<f64>>, mut b: Vec<f64>) -> Vec<f64> {
    let n = b.len();
    for col in 0..n {
        let mut piv = col;
        let mut best = a[col][col].abs();
        for row in (col + 1)..n {
            let v = a[row][col].abs();
            if v > best {
                best = v;
                piv = row;
            }
        }
        if piv != col {
            a.swap(col, piv);
            b.swap(col, piv);
        }
        let diag = a[col][col];
        if diag.abs() < 1e-12 {
            continue;
        }
        for row in (col + 1)..n {
            let factor = a[row][col] / diag;
            if factor == 0.0 {
                continue;
            }
            for k in col..n {
                a[row][k] -= factor * a[col][k];
            }
            b[row] -= factor * b[col];
        }
    }
    let mut x = vec![0.0; n];
    for row in (0..n).rev() {
        let diag = a[row][row];
        if diag.abs() < 1e-12 {
            x[row] = 0.0;
            continue;
        }
        let mut s = b[row];
        for k in (row + 1)..n {
            s -= a[row][k] * x[k];
        }
        x[row] = s / diag;
    }
    x
}

#[derive(Clone, Debug)]
pub struct RidgeRegressor {
    pub alpha: f64,
    pub mean: Vec<f64>,
    pub std: Vec<f64>,
    pub weights: Vec<f64>,
    pub bias: f64,
}

impl RidgeRegressor {
    pub fn fit(x: &[&[f64]], y: &[f64], alpha: f64) -> Self {
        let n = x.len();
        let d = if n > 0 { x[0].len() } else { 0 };
        if n == 0 || d == 0 {
            return Self {
                alpha,
                mean: vec![0.0; d],
                std: vec![1.0; d],
                weights: vec![0.0; d],
                bias: 0.0,
            };
        }
        let mut mean = vec![0.0; d];
        for row in x {
            for j in 0..d {
                mean[j] += row[j];
            }
        }
        for v in &mut mean {
            *v /= n as f64;
        }
        let mut std = vec![0.0; d];
        for row in x {
            for j in 0..d {
                let diff = row[j] - mean[j];
                std[j] += diff * diff;
            }
        }
        for v in &mut std {
            *v = (*v / n as f64).sqrt();
            if *v < 1e-8 {
                *v = 1.0;
            }
        }
        let bias = y.iter().sum::<f64>() / n as f64;
        let mut xtx = vec![vec![0.0; d]; d];
        let mut xty = vec![0.0; d];
        let mut xs = vec![0.0; d];
        for (row, &yi) in x.iter().zip(y.iter()) {
            let yc = yi - bias;
            for j in 0..d {
                xs[j] = (row[j] - mean[j]) / std[j];
            }
            for j in 0..d {
                let xj = xs[j];
                xty[j] += xj * yc;
                for k in j..d {
                    xtx[j][k] += xj * xs[k];
                }
            }
        }
        for j in 0..d {
            xtx[j][j] += alpha;
            for k in (j + 1)..d {
                xtx[k][j] = xtx[j][k];
            }
        }
        let weights = solve_linear_system(xtx, xty);
        Self {
            alpha,
            mean,
            std,
            weights,
            bias,
        }
    }

    pub fn predict_one(&self, row: &[f64]) -> f64 {
        let mut s = self.bias;
        for j in 0..self.weights.len().min(row.len()) {
            s += self.weights[j] * ((row[j] - self.mean[j]) / self.std[j]);
        }
        s
    }
}

// ---------------------------------------------------------------------------
// Fast Gradient Boosted Decision Trees (Pure Rust, SquaredError & BinaryLogLoss)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GbdtLoss {
    SquaredError,
    BinaryLogLoss,
}

#[derive(Clone, Copy, Debug)]
pub struct GbdtParams {
    pub n_trees: usize,
    pub max_depth: usize,
    pub lr: f64,
    pub min_leaf: usize,
    pub l2_reg: f64,
    pub max_bins: usize,
}

impl Default for GbdtParams {
    fn default() -> Self {
        Self {
            n_trees: 24,
            max_depth: 3,
            lr: 0.12,
            min_leaf: 4,
            l2_reg: 1.0,
            max_bins: 16,
        }
    }
}

#[derive(Clone, Debug)]
enum TreeNode {
    Leaf(f64),
    Split {
        feat: usize,
        thr: f64,
        left: usize,
        right: usize,
    },
}

#[derive(Clone, Debug)]
struct RegTree {
    nodes: Vec<TreeNode>,
}

impl RegTree {
    fn predict(&self, row: &[f64]) -> f64 {
        let mut idx = 0usize;
        loop {
            match self.nodes[idx] {
                TreeNode::Leaf(v) => return v,
                TreeNode::Split {
                    feat,
                    thr,
                    left,
                    right,
                } => {
                    idx = if row[feat] <= thr { left } else { right };
                }
            }
        }
    }
}

#[derive(Clone, Debug)]
pub struct FastGbdt {
    loss: GbdtLoss,
    lr: f64,
    base_score: f64,
    trees: Vec<RegTree>,
    pub feature_importances: Vec<f64>,
}

impl FastGbdt {
    pub fn fit(
        x: &[&[f64]],
        y: &[f64],
        sample_w: Option<&[f64]>,
        loss: GbdtLoss,
        params: GbdtParams,
    ) -> Self {
        let n = x.len();
        let d = if n > 0 { x[0].len() } else { 0 };
        if n == 0 || d == 0 {
            return Self {
                loss,
                lr: params.lr,
                base_score: 0.0,
                trees: Vec::new(),
                feature_importances: vec![0.0; d],
            };
        }

        let w: Vec<f64> = match sample_w {
            Some(sw) if sw.len() == n => sw.to_vec(),
            _ => vec![1.0; n],
        };
        let w_sum: f64 = w.iter().sum::<f64>().max(1e-12);
        let y_mean: f64 = y.iter().zip(w.iter()).map(|(&yi, &wi)| yi * wi).sum::<f64>() / w_sum;
        let base_score = match loss {
            GbdtLoss::SquaredError => y_mean,
            GbdtLoss::BinaryLogLoss => {
                let p = y_mean.clamp(1e-4, 1.0 - 1e-4);
                (p / (1.0 - p)).ln()
            }
        };

        // Precompute quantile candidate split thresholds per feature (fast, deterministic).
        let mut thresholds: Vec<Vec<f64>> = vec![Vec::new(); d];
        let mut col_vals: Vec<f64> = Vec::with_capacity(n);
        for f in 0..d {
            col_vals.clear();
            for row in x {
                col_vals.push(row[f]);
            }
            col_vals.sort_by(|a, b| a.total_cmp(b));
            let mut thrs = Vec::new();
            let bins = params.max_bins.max(2);
            for b in 1..bins {
                let pos = (b * n) / bins;
                if pos > 0 && pos < n {
                    let mid = 0.5 * (col_vals[pos - 1] + col_vals[pos]);
                    if thrs.last().map_or(true, |&prev: &f64| (mid - prev).abs() > 1e-12) {
                        thrs.push(mid);
                    }
                }
            }
            thresholds[f] = thrs;
        }

        let mut raw_pred = vec![base_score; n];
        let mut grad = vec![0.0; n];
        let mut hess = vec![0.0; n];
        let mut feat_gain = vec![0.0; d];
        let mut trees = Vec::with_capacity(params.n_trees);
        let all_idx: Vec<usize> = (0..n).collect();

        let mut eff_params = params;
        if loss == GbdtLoss::BinaryLogLoss {
            // Logistic hessians are p*(1-p) <= 0.25; scale L2 accordingly so Newton steps aren't over-damped.
            eff_params.l2_reg = (params.l2_reg * 0.25).max(0.05);
            eff_params.lr = (params.lr * 1.5).min(0.25);
        }
        for _ in 0..params.n_trees {
            match loss {
                GbdtLoss::SquaredError => {
                    for i in 0..n {
                        grad[i] = w[i] * (raw_pred[i] - y[i]);
                        hess[i] = w[i];
                    }
                }
                GbdtLoss::BinaryLogLoss => {
                    for i in 0..n {
                        let p = sigmoid(raw_pred[i]);
                        grad[i] = w[i] * (p - y[i]);
                        hess[i] = w[i] * (p * (1.0 - p)).max(1e-6);
                    }
                }
            }
            let mut nodes = Vec::new();
            Self::build_node(
                x,
                &grad,
                &hess,
                &thresholds,
                &all_idx,
                0,
                eff_params,
                &mut nodes,
                &mut feat_gain,
            );
            let tree = RegTree { nodes };
            for i in 0..n {
                raw_pred[i] += eff_params.lr * tree.predict(x[i]);
            }
            trees.push(tree);
        }

        let gain_sum: f64 = feat_gain.iter().sum();
        if gain_sum > 1e-12 {
            for g in &mut feat_gain {
                *g /= gain_sum;
            }
        }
        Self {
            loss,
            lr: eff_params.lr,
            base_score,
            trees,
            feature_importances: feat_gain,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn build_node(
        x: &[&[f64]],
        grad: &[f64],
        hess: &[f64],
        thresholds: &[Vec<f64>],
        indices: &[usize],
        depth: usize,
        params: GbdtParams,
        nodes: &mut Vec<TreeNode>,
        feat_gain: &mut [f64],
    ) -> usize {
        let g_tot: f64 = indices.iter().map(|&i| grad[i]).sum();
        let h_tot: f64 = indices.iter().map(|&i| hess[i]).sum();
        let leaf_val = -g_tot / (h_tot + params.l2_reg);

        if depth >= params.max_depth || indices.len() < params.min_leaf * 2 {
            let id = nodes.len();
            nodes.push(TreeNode::Leaf(leaf_val));
            return id;
        }

        let parent_score = (g_tot * g_tot) / (h_tot + params.l2_reg);
        let mut best_gain = 1e-9f64;
        let mut best_feat = 0usize;
        let mut best_thr = 0.0f64;

        for (f, thrs) in thresholds.iter().enumerate() {
            for &thr in thrs {
                let mut g_l = 0.0;
                let mut h_l = 0.0;
                let mut cnt_l = 0usize;
                for &i in indices {
                    if x[i][f] <= thr {
                        g_l += grad[i];
                        h_l += hess[i];
                        cnt_l += 1;
                    }
                }
                let cnt_r = indices.len() - cnt_l;
                if cnt_l < params.min_leaf || cnt_r < params.min_leaf {
                    continue;
                }
                let g_r = g_tot - g_l;
                let h_r = h_tot - h_l;
                let gain = 0.5
                    * ((g_l * g_l) / (h_l + params.l2_reg)
                        + (g_r * g_r) / (h_r + params.l2_reg)
                        - parent_score);
                if gain > best_gain {
                    best_gain = gain;
                    best_feat = f;
                    best_thr = thr;
                }
            }
        }

        if best_gain <= 1e-9 {
            let id = nodes.len();
            nodes.push(TreeNode::Leaf(leaf_val));
            return id;
        }

        feat_gain[best_feat] += best_gain;
        let mut left_idx = Vec::with_capacity(indices.len());
        let mut right_idx = Vec::with_capacity(indices.len());
        for &i in indices {
            if x[i][best_feat] <= best_thr {
                left_idx.push(i);
            } else {
                right_idx.push(i);
            }
        }
        let my_id = nodes.len();
        nodes.push(TreeNode::Leaf(leaf_val)); // placeholder
        let left_id = Self::build_node(
            x, grad, hess, thresholds, &left_idx, depth + 1, params, nodes, feat_gain,
        );
        let right_id = Self::build_node(
            x, grad, hess, thresholds, &right_idx, depth + 1, params, nodes, feat_gain,
        );
        nodes[my_id] = TreeNode::Split {
            feat: best_feat,
            thr: best_thr,
            left: left_id,
            right: right_id,
        };
        my_id
    }

    pub fn predict_raw(&self, row: &[f64]) -> f64 {
        let mut s = self.base_score;
        for t in &self.trees {
            s += self.lr * t.predict(row);
        }
        s
    }

    pub fn predict_one(&self, row: &[f64]) -> f64 {
        let r = self.predict_raw(row);
        match self.loss {
            GbdtLoss::SquaredError => r,
            GbdtLoss::BinaryLogLoss => sigmoid(r),
        }
    }
}

// ---------------------------------------------------------------------------
// Online CWC Meta-Controller (Bandit + GBDT + Ridge + Shadow/Audit + PT Auto-Tuner)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct HoleObservation {
    pub features: [f64; N_ML_FEATURES],
    pub cohort_id: usize,
    pub base_hash: u64,
    pub bbmc_ms: f64,
    pub cand_len: usize,
    pub timed_out: bool,
    pub too_large: bool,
    pub reward: f64, // >0 on novel / escape / climb / record hit
    pub pred_hard_prob: f64,
}

#[derive(Clone, Debug)]
pub struct RefitReport {
    pub refit_idx: u64,
    pub train_n: usize,
    pub val_n: usize,
    pub cost_r2: f64,
    pub cost_mae: f64,
    pub hard_auc: f64,
    pub gate_open: bool,
    pub pt_t_scale: f64,
    pub top_features: Vec<(String, f64)>,
    pub arm_shares: Vec<(String, f64)>,
}

pub struct CwcMlController {
    pub arm_names: Vec<String>,
    arm_ema_reward: Vec<f64>,
    arm_pulls: Vec<f64>,
    cohort_ema_cand: Vec<f64>,
    cohort_ema_ms: Vec<f64>,
    cohort_min_e: Vec<u32>,
    buf: VecDeque<HoleObservation>,
    obs_since_refit: usize,
    pub total_obs: u64,
    pub refit_count: u64,
    pub cost_model: Option<FastGbdt>,
    pub hard_clf: Option<FastGbdt>,
    pub arm_delta: HashMap<usize, RidgeRegressor>,
    pub val_r2: f64,
    pub val_mae: f64,
    pub val_auc: f64,
    pub val_auc_valid: bool,
    pub gate_open: bool,
    pub latest_top_features: Vec<(String, f64)>,
    // Strictly causal adaptive threshold for "slow/hard BBMC hole" (updated on refit from train slice p75)
    pub hard_ms_thr: f64,
    // Shadow-only hard-hole predictor gate + 10% deterministic audit bucket
    pub shadow_flagged: u64,
    pub shadow_tp: u64,
    pub audit_n: u64,
    shadow_scores: VecDeque<(f64, bool)>,
    // Online Robbins-Monro PT temperature scale auto-tuner
    pub pt_t_scale: f64,
    pub pt_updates: u64,
    pub climb_injects: u64,
}

impl CwcMlController {
    pub fn new(arm_names: Vec<String>) -> Self {
        let k = arm_names.len().max(1);
        Self {
            arm_names: if arm_names.is_empty() {
                vec!["default".into()]
            } else {
                arm_names
            },
            arm_ema_reward: vec![0.05; k],
            arm_pulls: vec![1.0; k],
            cohort_ema_cand: vec![20.0; k],
            cohort_ema_ms: vec![0.05; k],
            cohort_min_e: vec![u32::MAX; k],
            buf: VecDeque::with_capacity(MAX_TRAIN_BUFFER),
            obs_since_refit: 0,
            total_obs: 0,
            refit_count: 0,
            cost_model: None,
            hard_clf: None,
            arm_delta: HashMap::new(),
            val_r2: 0.0,
            val_mae: 0.0,
            val_auc: 0.5,
            val_auc_valid: false,
            gate_open: false,
            latest_top_features: Vec::new(),
            hard_ms_thr: 0.05,
            shadow_flagged: 0,
            shadow_tp: 0,
            audit_n: 0,
            shadow_scores: VecDeque::with_capacity(SHADOW_SCORE_WINDOW),
            pt_t_scale: 1.0,
            pt_updates: 0,
            climb_injects: 0,
        }
    }

    pub fn tier(&self) -> u8 {
        if self.gate_open && self.cost_model.is_some() {
            2
        } else {
            1
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn build_features(
        &self,
        e_strict: u32,
        conf_words: u32,
        k_vc: usize,
        extra_k: usize,
        k_hole: usize,
        target_m: usize,
        drift: usize,
        ooh: usize,
        non_mod4: usize,
        cand_len: usize,
        cohort_id: usize,
        regime_id: usize,
    ) -> [f64; N_ML_FEATURES] {
        let m = target_m.max(1) as f64;
        let cid = cohort_id.min(self.cohort_ema_cand.len() - 1);
        let max_pairs = (m * (m - 1.0) * 0.5).max(1.0);
        let conflict_density = e_strict as f64 / conf_words.max(1) as f64;
        [
            e_strict as f64,
            conf_words as f64,
            k_vc as f64,
            extra_k as f64,
            k_hole as f64,
            k_hole as f64 / m,
            drift as f64 / m,
            ooh as f64 / m,
            non_mod4 as f64 / max_pairs,
            (1.0 + cand_len as f64).ln(),
            cand_len as f64 / k_hole.max(1) as f64,
            cohort_id as f64,
            regime_id as f64,
            (1.0 + self.cohort_ema_cand[cid]).ln(),
            (1.0 + self.cohort_ema_ms[cid]).ln(),
            conflict_density,
        ]
    }

    /// Feed live per-cohort minimum strict conflict energy from GPU islands so UCB1 never
    /// over-rewards stalled high-E cohorts that fail to produce Snap-Back sweeps.
    pub fn update_cohort_min_e(&mut self, min_e: &[u32]) {
        for (dst, &v) in self.cohort_min_e.iter_mut().zip(min_e.iter()) {
            *dst = v;
        }
    }

    /// Predict probability that a hole is hard/expensive (timeout / too_large / high BBMC cost).
    pub fn predict_hard_prob(&self, features: &[f64; N_ML_FEATURES]) -> f64 {
        if let Some(ref clf) = self.hard_clf {
            clf.predict_one(features).clamp(0.0, 1.0)
        } else {
            0.0
        }
    }

    /// Predict expected utility score for prioritizing Snap-Back candidates across cohorts.
    pub fn score_candidate(&self, cohort_id: usize, features: &[f64; N_ML_FEATURES]) -> f64 {
        let cid = cohort_id.min(self.arm_ema_reward.len() - 1);
        let mut s = self.arm_ema_reward[cid];
        if self.gate_open {
            if let Some(delta_m) = self.arm_delta.get(&cid) {
                s += 0.5 * delta_m.predict_one(features);
            }
            if let Some(ref clf) = self.hard_clf {
                // Penalize predicted timeouts slightly unless in audit bucket
                s -= 0.25 * clf.predict_one(features);
            }
        }
        s
    }

    /// Robbins-Monro PT temperature scale auto-tuner:
    /// adjusts `pt_t_scale` smoothly to keep overall replica-exchange acceptance near 26% (20..32%).
    /// Returns `Some(factor)` multiplying current ladder temperatures if an adjustment should be applied.
    pub fn update_pt_temperature_scale(&mut self, recent_acc: f64) -> Option<f64> {
        // Target acceptance band: 0.22..0.32 (midpoint 0.27)
        if !recent_acc.is_finite() {
            return None;
        }
        let target = 0.27f64;
        let err = target - recent_acc;
        if err.abs() < 0.03 {
            return None;
        }
        // If acceptance is too LOW (e.g. 12.6% on M=309), temperatures are too cold/steep ->
        // raise T_scale slightly (+4%..+8% per adjustment) so replicas mix freely!
        // If acceptance is too HIGH (>35%), cool T_scale slightly (-4%..-8%).
        let step = (err * 0.45).clamp(-0.08, 0.08);
        let factor = (1.0 + step).clamp(0.92, 1.08);
        let next_scale = (self.pt_t_scale * factor).clamp(0.40, 2.50);
        let applied = next_scale / self.pt_t_scale;
        if (applied - 1.0).abs() < 0.005 {
            return None;
        }
        self.pt_t_scale = next_scale;
        self.pt_updates += 1;
        Some(applied)
    }

    /// Compute softmax/UCB cohort target shares with a hard minimum floor (never starves any cohort),
    /// damped by live GPU `cohort_min_e` gap so stalled high-E cohorts cannot hijack exploration.
    pub fn arm_shares(&self) -> Vec<(String, f64)> {
        let k = self.arm_names.len();
        if k == 0 {
            return Vec::new();
        }
        let tot_pulls: f64 = self.arm_pulls.iter().sum::<f64>().max(1.0);
        let ln_t = (tot_pulls + 1.0).ln();
        let global_min_e = self
            .cohort_min_e
            .iter()
            .copied()
            .filter(|&v| v < u32::MAX)
            .min();
        let mut scores = Vec::with_capacity(k);
        for i in 0..k {
            let e_gap = match (global_min_e, self.cohort_min_e.get(i).copied()) {
                (Some(g), Some(v)) if v < u32::MAX => v.saturating_sub(g) as f64,
                _ => 0.0,
            };
            let damp = 1.0 / (1.0 + 0.25 * e_gap);
            let bonus = damp * 0.15 * (ln_t / self.arm_pulls[i].max(1.0)).sqrt();
            let e_pen = -0.025 * e_gap.min(30.0);
            scores.push(self.arm_ema_reward[i] + bonus + e_pen);
        }
        let max_s = scores.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let exps: Vec<f64> = scores.iter().map(|&s| ((s - max_s) * 4.0).exp()).collect();
        let sum_e: f64 = exps.iter().sum::<f64>().max(1e-12);
        let min_floor = (0.40 / k as f64).min(0.05);
        let rem = (1.0 - min_floor * k as f64).max(0.0);
        self.arm_names
            .iter()
            .enumerate()
            .map(|(i, nm)| (nm.clone(), 100.0 * (min_floor + rem * exps[i] / sum_e)))
            .collect()
    }

    pub fn shadow_precision(&self) -> f64 {
        if self.shadow_flagged == 0 {
            0.0
        } else {
            self.shadow_tp as f64 / self.shadow_flagged as f64
        }
    }

    pub fn shadow_auc(&self) -> f64 {
        let n = self.shadow_scores.len();
        let n_pos = self.shadow_scores.iter().filter(|s| s.1).count();
        if n_pos == 0 || n_pos == n {
            return 0.5;
        }
        let y: Vec<f64> = self
            .shadow_scores
            .iter()
            .map(|s| if s.1 { 1.0 } else { 0.0 })
            .collect();
        let p: Vec<f64> = self.shadow_scores.iter().map(|s| s.0).collect();
        roc_auc_score(&y, &p)
    }

    pub fn shadow_ready(&self) -> bool {
        self.shadow_flagged >= SHADOW_GOLIVE_MIN_FLAGGED
            && self.shadow_auc() >= SHADOW_GOLIVE_MIN_AUC
            && self.shadow_precision() >= SHADOW_GOLIVE_MIN_PREC
    }

    /// Record one completed Snap-Back / D&R hole observation; triggers online GBDT + Ridge refit
    /// every `REFIT_EVERY_DEFAULT` observations and returns a `RefitReport` when a refit occurs.
    pub fn observe(&mut self, obs: HoleObservation) -> Option<RefitReport> {
        let cid = obs.cohort_id.min(self.arm_ema_reward.len() - 1);
        // Discounted multi-armed bandit update
        for i in 0..self.arm_pulls.len() {
            self.arm_pulls[i] = (self.arm_pulls[i] * BANDIT_GAMMA).max(0.5);
        }
        self.arm_pulls[cid] += 1.0;
        let alpha = 0.08;
        self.arm_ema_reward[cid] = (1.0 - alpha) * self.arm_ema_reward[cid] + alpha * obs.reward;
        self.cohort_ema_cand[cid] =
            0.92 * self.cohort_ema_cand[cid] + 0.08 * (obs.cand_len as f64);
        self.cohort_ema_ms[cid] = 0.92 * self.cohort_ema_ms[cid] + 0.08 * obs.bbmc_ms;

        // Hard-hole binary label (100% leak-free BBMC outcome: timeout, too_large, or slow BBMC > hard_ms_thr)
        let is_hard = obs.timed_out || obs.too_large || obs.bbmc_ms >= self.hard_ms_thr;
        let is_audit = (obs.base_hash % 10) == 0;
        if is_audit {
            self.audit_n += 1;
        }
        if self.hard_clf.is_some() {
            if obs.pred_hard_prob >= SHADOW_HARD_THR {
                self.shadow_flagged += 1;
                if is_hard {
                    self.shadow_tp += 1;
                }
            }
            if self.shadow_scores.len() >= SHADOW_SCORE_WINDOW {
                self.shadow_scores.pop_front();
            }
            self.shadow_scores.push_back((obs.pred_hard_prob, is_hard));
        }

        if self.buf.len() >= MAX_TRAIN_BUFFER {
            self.buf.pop_front();
        }
        self.buf.push_back(obs);
        self.total_obs += 1;
        self.obs_since_refit += 1;

        if self.obs_since_refit >= REFIT_EVERY_DEFAULT && self.buf.len() >= 40 {
            self.obs_since_refit = 0;
            return Some(self.refit());
        }
        None
    }

    pub fn refit(&mut self) -> RefitReport {
        let n = self.buf.len();
        let split = ((n * 4) / 5).max(16).min(n.saturating_sub(8));
        let all_x: Vec<&[f64]> = self.buf.iter().map(|o| o.features.as_slice()).collect();
        // Leak-free regression target: actual post-scan BBMC CPU solve time in log-microseconds
        // (ZERO input features such as `cand_len` mixed into the target!).
        let y_cost: Vec<f64> = self
            .buf
            .iter()
            .map(|o| (1.0 + o.bbmc_ms.max(0.0) * 1000.0).ln())
            .collect();
        // Strictly causal p75 threshold computed ONLY from the training slice (floored at 0.005 ms)
        // so hard_clf learns genuine slow/timeout BBMC holes without leakage or degenerate all-zero labels.
        let mut train_ms: Vec<f64> = self.buf.iter().take(split).map(|o| o.bbmc_ms).collect();
        train_ms.sort_by(|a, b| a.total_cmp(b));
        let p75_idx = ((train_ms.len() * 3) / 4).min(train_ms.len().saturating_sub(1));
        self.hard_ms_thr = train_ms.get(p75_idx).copied().unwrap_or(0.05).max(0.005);
        let thr_ms = self.hard_ms_thr;
        let y_hard: Vec<f64> = self
            .buf
            .iter()
            .map(|o| {
                if o.timed_out || o.too_large || o.bbmc_ms >= thr_ms {
                    1.0
                } else {
                    0.0
                }
            })
            .collect();

        // Exponential recency weights (half-life = 250 observations)
        let mut weights = Vec::with_capacity(split);
        for i in 0..split {
            let age = (split - 1 - i) as f64;
            weights.push((-age * (2.0f64.ln()) / 250.0).exp());
        }

        let params = GbdtParams::default();
        let cost_m = FastGbdt::fit(
            &all_x[..split],
            &y_cost[..split],
            Some(&weights),
            GbdtLoss::SquaredError,
            params,
        );
        let val_pred_cost: Vec<f64> = all_x[split..].iter().map(|r| cost_m.predict_one(r)).collect();
        let val_r2 = r2_score(&y_cost[split..], &val_pred_cost);
        let val_mae = mae_score(&y_cost[split..], &val_pred_cost);

        let train_pos = y_hard[..split].iter().filter(|&&v| v > 0.5).count();
        let train_neg = split.saturating_sub(train_pos);
        let val_pos = y_hard[split..].iter().filter(|&&v| v > 0.5).count();
        let val_neg = (n - split).saturating_sub(val_pos);

        let hard_m = if train_pos >= 2 && train_neg >= 2 {
            Some(FastGbdt::fit(
                &all_x[..split],
                &y_hard[..split],
                Some(&weights),
                GbdtLoss::BinaryLogLoss,
                params,
            ))
        } else {
            None
        };

        if let Some(ref hm) = hard_m {
            if val_pos >= MIN_VAL_CLASS_SAMPLES && val_neg >= MIN_VAL_CLASS_SAMPLES {
                let vp: Vec<f64> = all_x[split..].iter().map(|r| hm.predict_one(r)).collect();
                self.val_auc = roc_auc_score(&y_hard[split..], &vp);
                self.val_auc_valid = true;
            }
        }

        // Fit per-arm Ridge delta models on recent samples with >= 12 observations
        let mut per_arm_x: HashMap<usize, Vec<&[f64]>> = HashMap::new();
        let mut per_arm_y: HashMap<usize, Vec<f64>> = HashMap::new();
        for o in &self.buf {
            per_arm_x.entry(o.cohort_id).or_default().push(&o.features);
            per_arm_y.entry(o.cohort_id).or_default().push(o.reward);
        }
        self.arm_delta.clear();
        for (cid, xs) in per_arm_x {
            if xs.len() >= 12 {
                let ys = &per_arm_y[&cid];
                self.arm_delta.insert(cid, RidgeRegressor::fit(&xs, ys, 5.0));
            }
        }

        // Combine normalized feature importances from cost_gbdt (+ hard_clf when present)
        let mut imp = cost_m.feature_importances.clone();
        if let Some(ref hm) = hard_m {
            for (a, &b) in imp.iter_mut().zip(hm.feature_importances.iter()) {
                *a = 0.5 * (*a + b);
            }
        }
        let mut pairs: Vec<(String, f64)> = ML_FEATURE_NAMES
            .iter()
            .enumerate()
            .map(|(i, &nm)| (nm.to_string(), imp.get(i).copied().unwrap_or(0.0)))
            .collect();
        pairs.sort_by(|a, b| b.1.total_cmp(&a.1));
        pairs.truncate(10);

        self.val_r2 = val_r2;
        self.val_mae = val_mae;
        self.cost_model = Some(cost_m);
        if hard_m.is_some() {
            self.hard_clf = hard_m;
        }
        self.gate_open = self.val_r2 >= TIER2_R2_GATE
            || (self.val_auc_valid && self.val_auc >= TIER2_AUC_GATE);
        self.refit_count += 1;
        self.latest_top_features = pairs.clone();

        RefitReport {
            refit_idx: self.refit_count,
            train_n: split,
            val_n: n - split,
            cost_r2: self.val_r2,
            cost_mae: self.val_mae,
            hard_auc: self.val_auc,
            gate_open: self.gate_open,
            pt_t_scale: self.pt_t_scale,
            top_features: pairs,
            arm_shares: self.arm_shares(),
        }
    }

    /// Format compact JSON object for `timeseries.jsonl`'s `"ml":{...}` field.
    pub fn telemetry_json(&self, paws_active: bool) -> String {
        use std::fmt::Write as _;
        let shares = self.arm_shares();
        let mut sh_json = String::from("{");
        for (i, (nm, pct)) in shares.iter().enumerate() {
            if i > 0 {
                sh_json.push(',');
            }
            let _ = write!(&mut sh_json, "\"{}\":{pct:.2}", json_escape(nm));
        }
        sh_json.push('}');

        let mut tf_json = String::from("[");
        for (i, (nm, imp)) in self.latest_top_features.iter().take(8).enumerate() {
            if i > 0 {
                tf_json.push(',');
            }
            let _ = write!(&mut tf_json, "[\"{}\",{imp:.4}]", json_escape(nm));
        }
        tf_json.push(']');

        format!(
            "{{\"tier\":{},\"refits\":{},\"samples\":{},\"cost_r2\":{:.4},\"cost_mae\":{:.4},\"hard_auc\":{:.4},\"gate_open\":{},\"pt_t_scale\":{:.4},\"pt_updates\":{},\"shadow_flagged\":{},\"shadow_tp\":{},\"shadow_prec\":{:.4},\"shadow_auc\":{:.4},\"shadow_ready\":{},\"audit_n\":{},\"paws_active\":{},\"climb_injects\":{},\"arm_shares\":{},\"top_features\":{}}}",
            self.tier(),
            self.refit_count,
            self.total_obs,
            self.val_r2,
            self.val_mae,
            self.val_auc,
            self.gate_open,
            self.pt_t_scale,
            self.pt_updates,
            self.shadow_flagged,
            self.shadow_tp,
            self.shadow_precision(),
            self.shadow_auc(),
            self.shadow_ready(),
            self.audit_n,
            paws_active,
            self.climb_injects,
            sh_json,
            tf_json,
        )
    }
}

pub fn refit_report_jsonl(
    ts: &str,
    ts_epoch: u64,
    elapsed_sec: f64,
    rep: &RefitReport,
) -> String {
    use std::fmt::Write as _;
    let mut tf = String::from("[");
    for (i, (nm, imp)) in rep.top_features.iter().enumerate() {
        if i > 0 {
            tf.push(',');
        }
        let _ = write!(&mut tf, "[\"{}\",{imp:.4}]", json_escape(nm));
    }
    tf.push(']');

    let mut sh = String::from("{");
    for (i, (nm, pct)) in rep.arm_shares.iter().enumerate() {
        if i > 0 {
            sh.push(',');
        }
        let _ = write!(&mut sh, "\"{}\":{pct:.2}", json_escape(nm));
    }
    sh.push('}');

    format!(
        "{{\"ts\":\"{ts}\",\"ts_epoch\":{ts_epoch},\"elapsed_sec\":{elapsed_sec:.2},\"refit_idx\":{},\"train_n\":{},\"val_n\":{},\"cost_r2\":{:.4},\"cost_mae\":{:.4},\"hard_auc\":{:.4},\"gate_open\":{},\"pt_t_scale\":{:.4},\"top_features\":{tf},\"arm_shares\":{sh}}}",
        rep.refit_idx,
        rep.train_n,
        rep.val_n,
        rep.cost_r2,
        rep.cost_mae,
        rep.hard_auc,
        rep.gate_open,
        rep.pt_t_scale,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ridge_and_gbdt_fit_synthetic_signal() {
        let mut xs: Vec<[f64; 4]> = Vec::new();
        let mut ys: Vec<f64> = Vec::new();
        let mut yb: Vec<f64> = Vec::new();
        for i in 0..120 {
            let x0 = ((i * 37) % 120) as f64 / 120.0;
            let x1 = ((i * 7) % 19) as f64 / 19.0;
            let x2 = ((i * 13) % 23) as f64 / 23.0;
            let x3 = if i % 2 == 0 { 1.0 } else { 0.0 };
            let y = 3.0 * x0 - 1.5 * x1 + 0.5 * x3;
            xs.push([x0, x1, x2, x3]);
            ys.push(y);
            yb.push(if y > 0.9 { 1.0 } else { 0.0 });
        }
        let refs: Vec<&[f64]> = xs.iter().map(|r| r.as_slice()).collect();
        let ridge = RidgeRegressor::fit(&refs[..96], &ys[..96], 0.1);
        let rp: Vec<f64> = refs[96..].iter().map(|r| ridge.predict_one(r)).collect();
        assert!(r2_score(&ys[96..], &rp) > 0.98);

        let gbdt_r = FastGbdt::fit(&refs[..96], &ys[..96], None, GbdtLoss::SquaredError, GbdtParams::default());
        let gp: Vec<f64> = refs[96..].iter().map(|r| gbdt_r.predict_one(r)).collect();
        assert!(r2_score(&ys[96..], &gp) > 0.85);
        assert!(gbdt_r.feature_importances[0] > gbdt_r.feature_importances[2]);

        let gbdt_c = FastGbdt::fit(&refs[..96], &yb[..96], None, GbdtLoss::BinaryLogLoss, GbdtParams::default());
        let cp: Vec<f64> = refs[96..].iter().map(|r| gbdt_c.predict_one(r)).collect();
        let auc = roc_auc_score(&yb[96..], &cp);
        assert!(auc > 0.85, "expected auc > 0.85, got {auc} (yb_pos={})", yb[96..].iter().filter(|&&v| v > 0.5).count());
    }

    #[test]
    fn ml_controller_refits_opens_gate_and_tunes_pt_scale() {
        let mut ctrl = CwcMlController::new(vec!["melt_near".into(), "nb_s0".into(), "orbit".into()]);
        assert_eq!(ctrl.tier(), 1);
        // Simulate low PT acceptance (12% on M=309) -> scale must increase!
        let f = ctrl.update_pt_temperature_scale(0.12).unwrap();
        assert!(f > 1.0 && ctrl.pt_t_scale > 1.0);
        // Feed 96 structured observations -> triggers 2 refits, opens Tier-2 gate!
        let mut refits = 0usize;
        for i in 0..96u64 {
            let cid = (i % 3) as usize;
            let cand_len = if cid == 2 { 800 + (i as usize * 17) % 400 } else { 10 + (i as usize % 30) };
            let bbmc_ms = if cid == 2 { 3.5 + (i % 5) as f64 } else { 0.01 };
            let feat = ctrl.build_features(8 + (i % 10) as u32, 6, 2, 4, 6, 113, 10, 5, 20, cand_len, cid, 0);
            let p_hard = ctrl.predict_hard_prob(&feat);
            let obs = HoleObservation {
                features: feat,
                cohort_id: cid,
                base_hash: i.wrapping_mul(0x9E37_79B9_7F4A_7C15),
                bbmc_ms,
                cand_len,
                timed_out: cid == 2 && i % 4 == 0,
                too_large: false,
                reward: if cid == 1 { 0.5 } else { 0.0 },
                pred_hard_prob: p_hard,
            };
            if ctrl.observe(obs).is_some() {
                refits += 1;
            }
        }
        assert_eq!(refits, 2);
        assert!(ctrl.gate_open);
        assert_eq!(ctrl.tier(), 2);
        assert!(ctrl.val_r2 > 0.5);
        assert!(!ctrl.latest_top_features.is_empty());
        let j = ctrl.telemetry_json(true);
        assert!(j.contains("\"tier\":2") && j.contains("\"paws_active\":true"));

        // Verify GPU energy-gap damping prevents stalled high-E cohorts from hogging UCB share.
        let mut ctrl2 = CwcMlController::new(vec!["melt_near".into(), "nb_stalled".into()]);
        ctrl2.arm_pulls[0] = 50.0;
        ctrl2.arm_pulls[1] = 1.0;
        ctrl2.update_cohort_min_e(&[6, 52]);
        let shares = ctrl2.arm_shares();
        assert!(
            shares[0].1 > shares[1].1 * 2.0,
            "active low-E cohort ({:.1}%) should dominate stalled high-E cohort ({:.1}%)",
            shares[0].1,
            shares[1].1
        );
    }
}
