// CUDA Mode B: Soft-Penalty Single Bit-Swap Tabu / Annealed Gibbs Parallel Islands Engine
// for binary constant-weight codes A(n, d, w) with 16 <= n <= 32.
//
// Architecture:
//   - 1 CUDA block (256 threads) = 1 independent island (entire M-word code in shared memory).
//   - Every move evaluates the COMPLETE exact 1-bit-swap neighborhood of a chosen word u:
//     all w * (n - w) <= 255 bit-swaps evaluated in parallel (1 thread per swap), using ONLY
//     active neighbors with overlap >= min_act_ov (100% mathematically exact since a single
//     bit-swap changes pairwise overlap by at most +/- 1).
//   - Incremental updates of total strict conflict energy E, per-word conflict energy conf_e[j],
//     per-word conflict degree conf_deg[j], and total conflicting word count num_conf_words are
//     maintained across all 256 threads and zero-trust verified against full O(M^2) CPU recompute.

#include <cmath>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <cuda_runtime.h>

namespace {

// Block size of the single-step verification kernel; the main kernel is instantiated for 128 and
// 256 threads (B5) and selected per handle with cwc_modeb_set_block_threads.
constexpr int kBBlock = 256;
constexpr int kTabuRingSize = 64;
constexpr int kTabuRingMask = kTabuRingSize - 1;

thread_local char g_modeb_err[512];

#define CK_B(x)                                                                          \
  do {                                                                                   \
    cudaError_t e_ = (x);                                                                \
    if (e_ != cudaSuccess) {                                                             \
      snprintf(g_modeb_err, sizeof g_modeb_err, "%s:%d %s: %s", __FILE__, __LINE__, #x, \
               cudaGetErrorString(e_));                                                  \
      return 1;                                                                          \
    }                                                                                    \
  } while (0)

__device__ __forceinline__ uint64_t xorshift64s(uint64_t& s) {
  uint64_t x = s;
  x ^= x >> 12;
  x ^= x << 25;
  x ^= x >> 27;
  s = x;
  return x * 0x2545F4914F6CDD1DULL;
}

__device__ __forceinline__ uint32_t mix32(uint32_t x) {
  x ^= x >> 16;
  x *= 0x7FEB352Du;
  x ^= x >> 15;
  x *= 0x846CA68Bu;
  x ^= x >> 16;
  return x;
}

__device__ __forceinline__ float u01_open(uint32_t r) {
  // Strictly in [2^-24, 1 - 2^-24]: (r>>9)+0.5f is exact in IEEE-754 float32 (never rounds to 1.0f).
  return (static_cast<float>(r >> 9) + 0.5f) * 0x1p-23f;
}

// Per-island persistent configuration & status passed between host and GPU.
struct ModeBIslandMeta {
  uint64_t rng_state;
  uint32_t step;
  uint32_t cur_strict_e;
  uint32_t cur_conf_words;
  uint32_t best_strict_e;
  uint32_t best_conf_words;
  uint32_t stall;
  uint32_t reheat_left;
  uint32_t ring_pos;
  // Per-island hyperparameters (diversity across parallel islands!)
  float temp_base;       // 0.0 => pure Tabu; >0 => Gibbs/Boltzmann Tabu
  float temp_reheat;     // elevated temperature during reheat bursts
  uint32_t tabu_len;     // move-ring tabu length (1..63)
  uint32_t word_tenure;  // short word-level tabu tenure
  uint32_t stall_limit;  // steps without best improvement before reheat
  uint32_t reheat_steps; // duration of reheat burst
  uint32_t core_pct;     // probability (0..100) of nudging a non-conflicting/kissing core word
  uint32_t strict_pow;   // 1 or 2
  uint32_t margin_w;     // 0 = pure conflict penalty; >0 = soft kissing-margin penalty (strict scaled x16)
  uint32_t initialized;  // 0 => compute initial energy from d_codes; 1 => resume
  // M-1: exact total of the energy the move kernel actually samples (unweighted soft penalty:
  // strict x16 + margin_w per kissing pair when the margin is on; equal to strict otherwise).
  // Parallel Tempering exchanges must use this, not cur_strict_e.
  uint32_t cur_soft_e;
  uint32_t pad0;
};
static_assert(sizeof(ModeBIslandMeta) == 88, "ModeBIslandMeta FFI size must equal 88 bytes");

// Block sum of 4 int32 values simultaneously (WARPS = blockDim.x / 32).
template <int WARPS>
__device__ __forceinline__ void block_sum4(
    int32_t v0, int32_t v1, int32_t v2, int32_t v3,
    int32_t* smem_buf,  // [4 * WARPS]
    int32_t& o0, int32_t& o1, int32_t& o2, int32_t& o3) {
  const int lane = threadIdx.x & 31;
  const int warp = threadIdx.x >> 5;
  for (int off = 16; off > 0; off >>= 1) {
    v0 += __shfl_down_sync(0xFFFFFFFFu, v0, off);
    v1 += __shfl_down_sync(0xFFFFFFFFu, v1, off);
    v2 += __shfl_down_sync(0xFFFFFFFFu, v2, off);
    v3 += __shfl_down_sync(0xFFFFFFFFu, v3, off);
  }
  if (lane == 0) {
    smem_buf[0 * WARPS + warp] = v0;
    smem_buf[1 * WARPS + warp] = v1;
    smem_buf[2 * WARPS + warp] = v2;
    smem_buf[3 * WARPS + warp] = v3;
  }
  __syncthreads();
  if (threadIdx.x == 0) {
    int32_t s0 = 0, s1 = 0, s2 = 0, s3 = 0;
    for (int w = 0; w < WARPS; ++w) {
      s0 += smem_buf[0 * WARPS + w];
      s1 += smem_buf[1 * WARPS + w];
      s2 += smem_buf[2 * WARPS + w];
      s3 += smem_buf[3 * WARPS + w];
    }
    o0 = s0;
    o1 = s1;
    o2 = s2;
    o3 = s3;
  }
}

// Block argmax of (uint32_t key, int32_t idx); ties -> lowest idx (block-size independent).
template <int WARPS>
__device__ __forceinline__ void block_argmax_u32(
    uint32_t val, int32_t idx,
    uint32_t* smem_val, int32_t* smem_idx,
    uint32_t& out_val, int32_t& out_idx) {
  const int lane = threadIdx.x & 31;
  const int warp = threadIdx.x >> 5;
  for (int off = 16; off > 0; off >>= 1) {
    uint32_t ov = __shfl_down_sync(0xFFFFFFFFu, val, off);
    int32_t oi = __shfl_down_sync(0xFFFFFFFFu, idx, off);
    if (ov > val || (ov == val && oi < idx)) {
      val = ov;
      idx = oi;
    }
  }
  if (lane == 0) {
    smem_val[warp] = val;
    smem_idx[warp] = idx;
  }
  __syncthreads();
  if (threadIdx.x == 0) {
    uint32_t bv = smem_val[0];
    int32_t bi = smem_idx[0];
    for (int w = 1; w < WARPS; ++w) {
      if (smem_val[w] > bv || (smem_val[w] == bv && smem_idx[w] < bi)) {
        bv = smem_val[w];
        bi = smem_idx[w];
      }
    }
    out_val = bv;
    out_idx = bi;
  }
}

// Block argmin of (float key, int32_t idx); ties -> lowest idx (block-size independent).
template <int WARPS>
__device__ __forceinline__ void block_argmin_f32(
    float val, int32_t idx,
    float* smem_val, int32_t* smem_idx,
    float& out_val, int32_t& out_idx) {
  const int lane = threadIdx.x & 31;
  const int warp = threadIdx.x >> 5;
  for (int off = 16; off > 0; off >>= 1) {
    float ov = __shfl_down_sync(0xFFFFFFFFu, val, off);
    int32_t oi = __shfl_down_sync(0xFFFFFFFFu, idx, off);
    if (ov < val || (ov == val && oi < idx)) {
      val = ov;
      idx = oi;
    }
  }
  if (lane == 0) {
    smem_val[warp] = val;
    smem_idx[warp] = idx;
  }
  __syncthreads();
  if (threadIdx.x == 0) {
    float bv = smem_val[0];
    int32_t bi = smem_idx[0];
    for (int w = 1; w < WARPS; ++w) {
      if (smem_val[w] < bv || (smem_val[w] == bv && smem_idx[w] < bi)) {
        bv = smem_val[w];
        bi = smem_idx[w];
      }
    }
    out_val = bv;
    out_idx = bi;
  }
}

// Step-B scoring (B1 + B2, shared by cwc_mode_b_kernel AND cwc_mode_b_eval_step_b_kernel so that
// Step-B parity verifies the exact production math).
//
// B1 (hoist): for a swap (b1 -> b0) of word u the delta over the active set A is
//     sum_{k in A} pen(popc(x_cand & w_k)) - sum_{k in A} pen(o_k).
// The second sum does not depend on the swap, so Step A accumulates it once per step
// (integer atomics: order-independent, bit-exact) and Step B only evaluates the first sum.
// Neighbors outside A have o_k < min_act_ov and a single bit-swap changes o_k by at most 1,
// so their penalty is 0 before and after the swap (unchanged exactness argument).
// B2 (ALU): the penalty is computed arithmetically; it is identical to the s_pen_strict /
// s_pen_soft tables built in the kernel prologue (which remain in use for Step A / Step C).
__device__ __forceinline__ int pen_strict_alu(int o, int max_ov, bool pow2) {
  const int ex = max(o - max_ov, 0);
  return pow2 ? ex * ex : ex;
}

__device__ __forceinline__ int pen_soft_from_strict(int pst, int o, int max_ov, int pscale,
                                                    int pmargin) {
  return pst * pscale + ((o == max_ov) ? pmargin : 0);
}

// Unweighted (non-PAWS) new-overlap penalty sums for candidate word xc over the active set.
__device__ __forceinline__ void eval_swap_new_sums(
    uint32_t xc, int w, int max_ov, bool pow2, int pscale, int pmargin, int n_act,
    const uint32_t* __restrict__ s_act_word,
    int32_t& out_soft, int32_t& out_strict, bool& out_is_dup) {
  int32_t ss = 0;
  int32_t st = 0;
  bool dup = false;
#pragma unroll 4
  for (int k = 0; k < n_act; ++k) {
    const int no = __popc(xc & s_act_word[k]);
    dup |= (no == w);
    const int pst = pen_strict_alu(no, max_ov, pow2);
    ss += pen_soft_from_strict(pst, no, max_ov, pscale, pmargin);
    st += pst;
  }
  out_soft = ss;
  out_strict = st;
  out_is_dup = dup;
}

// Phase-4 PAWS variant: soft penalties scaled by per-neighbor weights s_act_wt[k] in [1..8];
// the strict sum stays unweighted (exact).
__device__ __forceinline__ void eval_swap_new_sums_paws(
    uint32_t xc, int w, int max_ov, bool pow2, int pscale, int pmargin, int n_act,
    const uint32_t* __restrict__ s_act_word,
    const uint8_t* __restrict__ s_act_wt,
    int32_t& out_soft, int32_t& out_strict, bool& out_is_dup) {
  int32_t ss = 0;
  int32_t st = 0;
  bool dup = false;
  for (int k = 0; k < n_act; ++k) {
    const int no = __popc(xc & s_act_word[k]);
    dup |= (no == w);
    const int pst = pen_strict_alu(no, max_ov, pow2);
    ss += static_cast<int>(s_act_wt[k]) * pen_soft_from_strict(pst, no, max_ov, pscale, pmargin);
    st += pst;
  }
  out_soft = ss;
  out_strict = st;
  out_is_dup = dup;
}

// Main Mode B kernel: each block runs `n_steps` bit-swap steps on its island in shared memory.
// Dynamic shared memory layout (4-byte aligned):
//   uint32_t s_code[M]
//   uint32_t s_conf_e[M]
//   uint32_t s_act_word[M]
//   uint32_t s_word_tabu[M]
//   uint16_t s_conf_deg[M]  (padded to 4-byte boundary)
//   uint8_t  reserved[M]    (former s_act_ov; unused since the B1 Step-B hoist, kept so the
//                            host-side shared-memory sizing and offsets stay unchanged)
//   uint8_t  s_word_wt[M]
//   uint8_t  s_act_wt[M]
template <int BT>
__global__ void __launch_bounds__(BT)
cwc_mode_b_kernel(int n, int w, int max_ov, int m, int n_steps,
                  uint32_t* __restrict__ d_codes,
                  uint32_t* __restrict__ d_best_codes,
                  uint32_t* __restrict__ d_conf_e,
                  uint16_t* __restrict__ d_conf_deg,
                  uint32_t* __restrict__ d_tabu_rings,
                  uint32_t* __restrict__ d_word_tabus,
                  ModeBIslandMeta* __restrict__ d_meta,
                  uint32_t* __restrict__ d_any_zero,
                  uint8_t* __restrict__ d_word_wt) {
  extern __shared__ unsigned char smem[];
  const int m_pad2 = (m + 1) & ~1;  // even so uint16_t[m_pad2] is 4-byte aligned
  uint32_t* s_code = reinterpret_cast<uint32_t*>(smem);
  uint32_t* s_conf_e = s_code + m;
  uint32_t* s_act_word = s_conf_e + m;
  uint32_t* s_word_tabu = s_act_word + m;
  uint16_t* s_conf_deg = reinterpret_cast<uint16_t*>(s_word_tabu + m);
  uint8_t* s_word_wt = reinterpret_cast<uint8_t*>(s_conf_deg + m_pad2) + m;  // + reserved[M]
  uint8_t* s_act_wt = s_word_wt + m;

  __shared__ int32_t s_pen_strict[34];
  __shared__ int32_t s_pen_soft[34];
  __shared__ int32_t s_swap_dsoft[256];
  __shared__ int32_t s_swap_dstrict[256];
  __shared__ uint32_t s_tabu_ring[kTabuRingSize];
  __shared__ uint8_t s_ones[32];
  __shared__ uint8_t s_zeros[32];
  __shared__ int32_t s_red4[4 * (BT / 32)];
  __shared__ uint32_t s_red_u[BT / 32];
  __shared__ float s_red_f[BT / 32];
  __shared__ int32_t s_red_i[BT / 32];

  __shared__ ModeBIslandMeta s_meta;
  __shared__ int32_t s_u;
  __shared__ uint32_t s_x_u;
  __shared__ uint32_t s_x_new;
  __shared__ uint32_t s_n_act;
  __shared__ uint32_t s_step_seed;
  __shared__ float s_cur_temp;
  __shared__ int32_t s_save_best;
  __shared__ int32_t s_stop_now;
  __shared__ int32_t s_accept_move;
  __shared__ int32_t s_accept_dsoft;
  __shared__ int32_t s_old_soft;    // B1: sum_k wt_k * pen_soft(o_k) over the active set
  __shared__ int32_t s_old_strict;  // B1: sum_k pen_strict(o_k) over the active set
  __shared__ uint32_t s_forbid_add;
  __shared__ uint32_t s_forbid_drop;

  const int tid = threadIdx.x;
  const int isl = blockIdx.x;
  const size_t base_m = static_cast<size_t>(isl) * static_cast<size_t>(m);

  if (tid == 0) {
    s_meta = d_meta[isl];
    s_stop_now = 0;
  }
  __syncthreads();

  // Build exact penalty lookup tables in shared memory (o in 0..33).
  // Lower 16 bits of margin_w = soft kissing-margin weight; upper 16 bits = PAWS breakout period (0=off).
  const uint32_t eff_margin_w = s_meta.margin_w & 0xFFFFu;
  const uint32_t paws_period = (s_meta.margin_w >> 16) & 0xFFFFu;
  if (tid < 34) {
    int o = tid;
    int ex = o - max_ov;
    int ps = (ex > 0) ? ((s_meta.strict_pow == 2u) ? (ex * ex) : ex) : 0;
    int scale = (eff_margin_w > 0u) ? 16 : 1;
    int psoft = ps * scale;
    if (o == max_ov) psoft += static_cast<int>(eff_margin_w);
    s_pen_strict[o] = ps;
    s_pen_soft[o] = psoft;
  }

  // Load island state into shared memory.
  // initialized == 0: fresh island (zero tabus, build conf_e/deg and init best_codes)
  // initialized == 1: normal continuation (load all state from global memory)
  // initialized == 2: restored from checkpoint (preserve tabus & best_codes, rebuild conf_e/deg)
  for (int j = tid; j < m; j += BT) {
    s_code[j] = d_codes[base_m + j];
    s_word_tabu[j] = (s_meta.initialized != 0u) ? d_word_tabus[base_m + j] : 0u;
    // L-5: PAWS weights persist across launches (reset only for fresh/injected/restored islands).
    s_word_wt[j] = (s_meta.initialized != 0u) ? d_word_wt[base_m + j] : static_cast<uint8_t>(1u);
    if (s_meta.initialized == 1u) {
      s_conf_e[j] = d_conf_e[base_m + j];
      s_conf_deg[j] = d_conf_deg[base_m + j];
    }
  }
  if (tid < kTabuRingSize) {
    s_tabu_ring[tid] = (s_meta.initialized != 0u)
                           ? d_tabu_rings[static_cast<size_t>(isl) * kTabuRingSize + tid]
                           : 0xFFFFFFFFu;
  }
  __syncthreads();

  // Initial (or checkpoint-resume) full O(M^2) energy & conflict degree build.
  if (s_meta.initialized != 1u) {
    const bool is_fresh = (s_meta.initialized == 0u);
    int32_t loc_e_sum = 0;
    int32_t loc_cw = 0;
    int32_t loc_soft = 0;
    for (int i = tid; i < m; i += BT) {
      const uint32_t xi = s_code[i];
      int32_t ei = 0;
      int32_t di = 0;
      for (int j = 0; j < m; ++j) {
        if (j == i) continue;
        const int ov = __popc(xi & s_code[j]);
        loc_soft += s_pen_soft[ov];
        if (ov > max_ov) {
          ei += s_pen_strict[ov];
          di += 1;
        }
      }
      s_conf_e[i] = static_cast<uint32_t>(ei);
      s_conf_deg[i] = static_cast<uint16_t>(di);
      loc_e_sum += ei;
      if (di > 0) loc_cw += 1;
    }
    int32_t tot_e2 = 0, tot_cw = 0, tot_soft2 = 0, d3 = 0;
    block_sum4<BT / 32>(loc_e_sum, loc_cw, loc_soft, 0, s_red4, tot_e2, tot_cw, tot_soft2, d3);
    if (tid == 0) {
      s_meta.cur_strict_e = static_cast<uint32_t>(tot_e2 / 2);
      s_meta.cur_soft_e = static_cast<uint32_t>(tot_soft2 / 2);
      s_meta.cur_conf_words = static_cast<uint32_t>(tot_cw);
      if (is_fresh) {
        s_meta.best_strict_e = s_meta.cur_strict_e;
        s_meta.best_conf_words = s_meta.cur_conf_words;
      }
      s_meta.initialized = 1u;
      if (s_meta.cur_strict_e == 0u) {
        atomicAdd(d_any_zero, 1u);
        s_stop_now = 1;
      }
    }
    // Save initial code as best snapshot only for fresh islands (preserve d_best_codes on resume).
    if (is_fresh) {
      for (int j = tid; j < m; j += BT) {
        d_best_codes[base_m + j] = s_code[j];
      }
    }
    __syncthreads();
  }

  // L-5: launch-start step counter in a register. s_meta.step is advanced by tid 0 in Step 0 with
  // no barrier before the PAWS test, so the PAWS test must use step0 + it (block-uniform), never
  // a shared-memory read (warps would disagree and diverge at the PAWS __syncthreads()).
  const uint32_t step0 = s_meta.step;
  __syncthreads();
  const int n_zeros = n - w;
  const int n_swaps = w * n_zeros;
  const int min_act_ov = (eff_margin_w > 0u) ? (max_ov > 0 ? max_ov - 1 : 0) : max_ov;

  for (int it = 0; it < n_steps; ++it) {
    if (s_stop_now) break;

    // Phase-4 PAWS / Breakout dynamic conflict weighting (zero global memory, shared-mem only):
    // When stalled, amplify weights of persistently conflicting words (up to 8x) and decay periodically.
    // L-5: period keyed on the persistent island step counter, not the per-launch loop index.
    const uint32_t g_step = step0 + static_cast<uint32_t>(it);  // == s_meta.step before Step 0
    if (paws_period > 0u && g_step > 0u && (g_step % paws_period) == 0u &&
        s_meta.stall >= paws_period) {
      const bool do_decay = ((g_step % (paws_period * 4u)) == 0u);
      for (int j = tid; j < m; j += BT) {
        uint8_t wt = s_word_wt[j];
        if (s_conf_deg[j] > 0u) {
          if (wt < 8u) wt = static_cast<uint8_t>(wt + 1u);
        } else if (do_decay && wt > 1u) {
          wt = static_cast<uint8_t>(wt - 1u);
        }
        s_word_wt[j] = wt;
      }
      __syncthreads();
    }

    // ------------------------------------------------------------------
    // Step 0: Advance RNG & determine move mode (conflict vs core nudge)
    // ------------------------------------------------------------------
    if (tid == 0) {
      s_meta.step += 1u;
      const uint64_t r64 = xorshift64s(s_meta.rng_state);
      s_step_seed = static_cast<uint32_t>(r64 ^ (r64 >> 32));
      if (s_meta.reheat_left > 0u) {
        // Smooth linear cooling ramp from temp_reheat down to temp_base over reheat_steps.
        const float frac =
            static_cast<float>(s_meta.reheat_left) /
            static_cast<float>(s_meta.reheat_steps > 0u ? s_meta.reheat_steps : 1u);
        s_cur_temp = s_meta.temp_base + (s_meta.temp_reheat - s_meta.temp_base) * frac;
        s_meta.reheat_left -= 1u;
      } else {
        s_cur_temp = s_meta.temp_base;
      }
      s_n_act = 0u;
      s_save_best = 0;
      s_old_soft = 0;
      s_old_strict = 0;
      s_forbid_add = 0u;
      s_forbid_drop = 0u;
    }
    __syncthreads();

    const uint32_t step = s_meta.step;
    const uint32_t sseed = s_step_seed;
    // During the hot first 25% of a reheat cycle, aggressively move core words (85%) to melt lattice locks.
    const bool hot_melt =
        (s_meta.reheat_left > 0u) && (s_meta.reheat_left * 4u > s_meta.reheat_steps * 3u);
    const uint32_t eff_core_pct = hot_melt ? 85u : s_meta.core_pct;
    const bool do_core_move =
        (s_meta.cur_conf_words == 0u) || ((sseed % 100u) < eff_core_pct);

    // Select word u across the block via parallel randomized argmax (lowest index wins ties).
    uint32_t my_key = 0u;
    int32_t my_idx = -1;
    for (int j = tid; j < m; j += BT) {
      const uint32_t r = mix32(sseed ^ (static_cast<uint32_t>(j) * 0x9E3779B9u));
      const bool non_tabu = (s_word_tabu[j] <= step);
      uint32_t key = 0u;
      if (do_core_move) {
        // Any word (slight preference for non-tabu) to melt the rigid core.
        key = (non_tabu ? 0x80000000u : 0x10000000u) | (r & 0x0FFFFFFFu);
      } else {
        const uint16_t deg = s_conf_deg[j];
        if (deg > 0u) {
          // Bias toward higher-conflict non-tabu words while allowing every conflicting word.
          const uint32_t ce = s_conf_e[j];
          const uint32_t boost = (ce < 64u ? ce : 63u) << 18;
          key = (non_tabu ? 0x80000000u : 0x20000000u) + boost + (r & 0x000FFFFFu);
        }
      }
      if (key > my_key) {
        my_key = key;
        my_idx = j;
      }
    }
    uint32_t win_key = 0u;
    int32_t win_u = 0;
    block_argmax_u32<BT / 32>(my_key, my_idx, s_red_u, s_red_i, win_key, win_u);

    if (tid == 0) {
      if (win_u < 0 || win_u >= m) win_u = static_cast<int32_t>(sseed % static_cast<uint32_t>(m));
      s_u = win_u;
      s_x_u = s_code[win_u];
    }
    __syncthreads();

    // L6: Warp-parallel bit split (replaces 32-iteration thread-0 serial loop, ~7.5% stall samples).
    if (tid < 32) {
      const uint32_t xu = s_x_u;
      const bool in_n = (tid < n);
      const bool is_one = in_n && (((xu >> tid) & 1u) != 0u);
      const uint32_t ones_mask = __ballot_sync(0xFFFFFFFFu, is_one);
      const uint32_t zeros_mask = __ballot_sync(0xFFFFFFFFu, in_n && !is_one);
      const uint32_t lower = (1u << tid) - 1u;
      if (in_n) {
        if (is_one) {
          s_ones[__popc(ones_mask & lower)] = static_cast<uint8_t>(tid);
        } else {
          s_zeros[__popc(zeros_mask & lower)] = static_cast<uint8_t>(tid);
        }
      }
    }
    __syncthreads();

    const int u = s_u;
    const uint32_t x_u = s_x_u;

    // ------------------------------------------------------------------
    // Step A: Collect exact active neighbors of x_u (ov >= min_act_ov), accumulate the
    //         swap-independent old penalty sums (B1) AND build 32-bit bitmask tabu masks (P3).
    // ------------------------------------------------------------------
    for (int j = tid; j < m; j += BT) {
      if (j == u) continue;
      const uint32_t xj = s_code[j];
      const int ov = __popc(x_u & xj);
      if (ov >= min_act_ov) {
        const uint32_t pos = atomicAdd(&s_n_act, 1u);
        s_act_word[pos] = xj;
        int wtj = 1;
        if (paws_period > 0u) {
          s_act_wt[pos] = s_word_wt[j];
          wtj = static_cast<int>(s_word_wt[j]);
        }
        atomicAdd(&s_old_soft, wtj * s_pen_soft[ov]);
        atomicAdd(&s_old_strict, s_pen_strict[ov]);
      }
    }
    const uint32_t tlen = (s_meta.tabu_len < kTabuRingSize) ? s_meta.tabu_len : kTabuRingSize;
    if (static_cast<uint32_t>(tid) < tlen) {
      const uint32_t entry = s_tabu_ring[(s_meta.ring_pos - 1u - static_cast<uint32_t>(tid)) & kTabuRingMask];
      if ((entry & 0xFFFF0000u) == (static_cast<uint32_t>(u) << 16)) {
        const uint32_t prev_b1 = (entry >> 8) & 0xFFu;
        const uint32_t prev_b0 = entry & 0xFFu;
        atomicOr(&s_forbid_add, 1u << prev_b1);
        atomicOr(&s_forbid_drop, 1u << prev_b0);
      }
    }
    __syncthreads();

    // ------------------------------------------------------------------
    // Step B: Exact evaluation of ALL w * (n - w) <= 255 single bit-swaps
    //         with exact duplicate-word ban (H1) and O(1) bitmask tabu (P3).
    // ------------------------------------------------------------------
    const int n_act = static_cast<int>(s_n_act);
    const uint32_t forbid_add = s_forbid_add;
    const uint32_t forbid_drop = s_forbid_drop;
    float my_score = 1e35f;
    int32_t my_sw = tid;
    // B5: BT = 256 evaluates one swap per thread (single pass); BT = 128 strides over the
    // w * (n - w) <= 255 swaps in 2 passes. Strict '<' below keeps the lowest swap index on ties
    // within a thread and the block argmin prefers the lowest index across threads, so the
    // selected swap is identical for every block size.
#pragma unroll 1
    for (int pass = 0; pass < (255 + BT) / BT; ++pass) {
      const int sw = tid + pass * BT;
      if (sw >= n_swaps) break;
      const int b1 = static_cast<int>(s_ones[sw / n_zeros]);
      const int b0 = static_cast<int>(s_zeros[sw % n_zeros]);
      const uint32_t xc = x_u ^ (1u << b1) ^ (1u << b0);
      const bool pow2 = (s_meta.strict_pow == 2u);
      const int pscale = (eff_margin_w > 0u) ? 16 : 1;
      const int pmargin = static_cast<int>(eff_margin_w);
      int32_t new_soft = 0;
      int32_t new_strict = 0;
      bool is_dup = false;
      if (paws_period > 0u) {
        eval_swap_new_sums_paws(xc, w, max_ov, pow2, pscale, pmargin, n_act, s_act_word,
                                s_act_wt, new_soft, new_strict, is_dup);
      } else {
        eval_swap_new_sums(xc, w, max_ov, pow2, pscale, pmargin, n_act, s_act_word,
                           new_soft, new_strict, is_dup);
      }
      const int32_t delta_soft = new_soft - s_old_soft;
      const int32_t delta_strict = new_strict - s_old_strict;

      s_swap_dsoft[sw] = delta_soft;
      s_swap_dstrict[sw] = delta_strict;

      if (!is_dup) {
        // O(1) bitmask tabu lookup (exact equivalent of linear tabu-ring scan).
        bool is_tabu = ((((forbid_add >> b0) | (forbid_drop >> b1)) & 1u) != 0u);
        // Aspiration criterion: always allow a strict new personal best (never overrides is_dup!).
        const int32_t cand_strict_e = static_cast<int32_t>(s_meta.cur_strict_e) + delta_strict;
        if (cand_strict_e < static_cast<int32_t>(s_meta.best_strict_e)) {
          is_tabu = false;
        }

        const uint32_t rt = mix32(sseed ^ (static_cast<uint32_t>(sw) * 0x85EBCA6Bu) ^ 0xA5A55A5Au);
        const float u01 = u01_open(rt);
        const float temp = s_cur_temp;
        float sc = static_cast<float>(delta_soft);
        if (temp > 0.0f) {
          sc += (0.5f * temp) * __logf(-__logf(u01));
        } else {
          sc += 1e-3f * u01;
        }
        if (is_tabu) {
          sc += 1e15f;
        }
        if (sc < my_score) {
          my_score = sc;
          my_sw = sw;
        }
      }
    }

    float best_sc = 0.0f;
    int32_t best_tid = 0;
    block_argmin_f32<BT / 32>(my_score, my_sw, s_red_f, s_red_i, best_sc, best_tid);

    if (tid == 0) {
      s_accept_move = 0;
      if (best_tid >= 0 && best_tid < n_swaps && best_sc < 1e14f) {
        const int32_t dsoft = s_swap_dsoft[best_tid];
        const int32_t dstrict = s_swap_dstrict[best_tid];
        const bool is_aspir =
            (static_cast<int32_t>(s_meta.cur_strict_e) + dstrict) <
            static_cast<int32_t>(s_meta.best_strict_e);
        bool accept = false;
        if (is_aspir || dsoft <= 0) {
          accept = true;
        } else {
          // Metropolis acceptance for uphill moves (prevents artificial heating when a sampled
          // word u is already in a local minimum!).
          const float eff_t = (s_cur_temp > 0.0f) ? s_cur_temp : 0.0f;
          if (eff_t > 0.0f) {
            const float u_acc = u01_open(mix32(sseed ^ 0x517CC1B7u));
            accept = (u_acc < __expf(-static_cast<float>(dsoft) / eff_t));
          }
        }
        if (accept) {
          s_accept_move = 1;
          // PAWS islands have no margin, so their unweighted soft delta equals the strict delta.
          s_accept_dsoft = (paws_period > 0u) ? dstrict : dsoft;
          const int b1 = static_cast<int>(s_ones[best_tid / n_zeros]);
          const int b0 = static_cast<int>(s_zeros[best_tid % n_zeros]);
          s_x_new = x_u ^ (1u << b1) ^ (1u << b0);
          s_tabu_ring[s_meta.ring_pos & kTabuRingMask] =
              (static_cast<uint32_t>(u) << 16) | (static_cast<uint32_t>(b1) << 8) |
              static_cast<uint32_t>(b0);
          s_meta.ring_pos += 1u;
          s_word_tabu[u] = step + s_meta.word_tenure;
        }
      }
      // L4: Advance stall on ANY non-accepted step (Metropolis reject OR all swaps dup/tabu)
      // so stalled islands can always trigger reheating.
      if (!s_accept_move) {
        s_meta.stall += 1u;
        if (s_meta.stall_limit > 0u && s_meta.stall >= s_meta.stall_limit) {
          s_meta.stall = 0u;
          s_meta.reheat_left = s_meta.reheat_steps;
        }
      }
    }
    __syncthreads();

    if (!s_accept_move) {
      continue;
    }

    // ------------------------------------------------------------------
    // Step C: Exact incremental update of s_conf_e, s_conf_deg, E, num_conf_words
    // ------------------------------------------------------------------
    const uint32_t x_new = s_x_new;
    int32_t loc_ds = 0;
    int32_t loc_ue = 0;
    int32_t loc_udeg = 0;
    int32_t loc_dcw = 0;

    for (int j = tid; j < m; j += BT) {
      if (j == u) continue;
      const uint32_t xj = s_code[j];
      const int o_old = __popc(x_u & xj);
      const int o_new = __popc(x_new & xj);
      const int ds = s_pen_strict[o_new] - s_pen_strict[o_old];
      const int old_c = (o_old > max_ov) ? 1 : 0;
      const int new_c = (o_new > max_ov) ? 1 : 0;
      if (ds != 0) {
        s_conf_e[j] = static_cast<uint32_t>(static_cast<int32_t>(s_conf_e[j]) + ds);
        loc_ds += ds;
      }
      if (new_c != old_c) {
        const int old_d = static_cast<int>(s_conf_deg[j]);
        const int new_d = old_d + (new_c - old_c);
        s_conf_deg[j] = static_cast<uint16_t>(new_d);
        loc_dcw += ((new_d > 0) ? 1 : 0) - ((old_d > 0) ? 1 : 0);
      }
      if (new_c) {
        loc_ue += s_pen_strict[o_new];
        loc_udeg += 1;
      }
    }

    int32_t tot_ds = 0, tot_ue = 0, tot_udeg = 0, tot_dcw = 0;
    block_sum4<BT / 32>(loc_ds, loc_ue, loc_udeg, loc_dcw, s_red4, tot_ds, tot_ue, tot_udeg, tot_dcw);

    if (tid == 0) {
      const int old_udeg = static_cast<int>(s_conf_deg[u]);
      s_code[u] = x_new;
      s_conf_e[u] = static_cast<uint32_t>(tot_ue);
      s_conf_deg[u] = static_cast<uint16_t>(tot_udeg);
      s_meta.cur_strict_e = static_cast<uint32_t>(static_cast<int32_t>(s_meta.cur_strict_e) + tot_ds);
      s_meta.cur_soft_e = static_cast<uint32_t>(static_cast<int32_t>(s_meta.cur_soft_e) + s_accept_dsoft);
      const int new_cw = static_cast<int32_t>(s_meta.cur_conf_words) + tot_dcw +
                         ((tot_udeg > 0) ? 1 : 0) - ((old_udeg > 0) ? 1 : 0);
      s_meta.cur_conf_words = static_cast<uint32_t>(new_cw);

      if (s_meta.cur_strict_e < s_meta.best_strict_e ||
          (s_meta.cur_strict_e == s_meta.best_strict_e &&
           s_meta.cur_conf_words < s_meta.best_conf_words)) {
        s_meta.best_strict_e = s_meta.cur_strict_e;
        s_meta.best_conf_words = s_meta.cur_conf_words;
        s_meta.stall = 0u;
        s_save_best = 1;
        if (s_meta.cur_strict_e == 0u) {
          atomicAdd(d_any_zero, 1u);
          s_stop_now = 1;
        }
      } else {
        s_meta.stall += 1u;
        if (s_meta.stall_limit > 0u && s_meta.stall >= s_meta.stall_limit) {
          s_meta.stall = 0u;
          s_meta.reheat_left = s_meta.reheat_steps;
        }
      }
    }
    __syncthreads();

    if (s_save_best) {
      for (int j = tid; j < m; j += BT) {
        d_best_codes[base_m + j] = s_code[j];
      }
    }
    __syncthreads();
  }

  // Write back persistent island state to global memory.
  for (int j = tid; j < m; j += BT) {
    d_codes[base_m + j] = s_code[j];
    d_conf_e[base_m + j] = s_conf_e[j];
    d_conf_deg[base_m + j] = s_conf_deg[j];
    d_word_tabus[base_m + j] = s_word_tabu[j];
    d_word_wt[base_m + j] = s_word_wt[j];
  }
  if (tid < kTabuRingSize) {
    d_tabu_rings[static_cast<size_t>(isl) * kTabuRingSize + tid] = s_tabu_ring[tid];
  }
  if (tid == 0) {
    d_meta[isl] = s_meta;
  }
}

// Single-step verification kernel for M1 zero-trust parity of Step B's exact per-swap
// delta_soft, delta_strict, duplicate-ban flag, and O(1) bitmask tabu lookup.
__global__ void __launch_bounds__(kBBlock)
cwc_mode_b_eval_step_b_kernel(int n, int w, int max_ov, int m, int u,
                              uint32_t strict_pow, uint32_t margin_w,
                              const uint32_t* __restrict__ d_code,
                              const uint32_t* __restrict__ d_tabu_ring,
                              uint32_t ring_pos, uint32_t tabu_len,
                              int32_t* __restrict__ out_dsoft,
                              int32_t* __restrict__ out_dstrict,
                              uint8_t* __restrict__ out_is_dup,
                              uint8_t* __restrict__ out_is_tabu) {
  extern __shared__ unsigned char smem[];
  uint32_t* s_act_word = reinterpret_cast<uint32_t*>(smem);

  __shared__ int32_t s_pen_strict[34];
  __shared__ int32_t s_pen_soft[34];
  __shared__ uint8_t s_ones[32];
  __shared__ uint8_t s_zeros[32];
  __shared__ uint32_t s_n_act;
  __shared__ uint32_t s_forbid_add;
  __shared__ uint32_t s_forbid_drop;
  __shared__ uint32_t s_x_u;
  __shared__ int32_t s_old_soft;
  __shared__ int32_t s_old_strict;

  const int tid = threadIdx.x;
  if (tid < 34) {
    int o = tid;
    int ex = o - max_ov;
    int ps = (ex > 0) ? ((strict_pow == 2u) ? (ex * ex) : ex) : 0;
    int scale = (margin_w > 0u) ? 16 : 1;
    int psoft = ps * scale;
    if (o == max_ov) psoft += static_cast<int>(margin_w);
    s_pen_strict[o] = ps;
    s_pen_soft[o] = psoft;
  }
  if (tid == 0) {
    s_n_act = 0u;
    s_forbid_add = 0u;
    s_forbid_drop = 0u;
    s_old_soft = 0;
    s_old_strict = 0;
    const uint32_t xu = d_code[u];
    s_x_u = xu;
    int io = 0, iz = 0;
    for (int bit = 0; bit < n; ++bit) {
      if ((xu >> bit) & 1u) {
        s_ones[io++] = static_cast<uint8_t>(bit);
      } else {
        s_zeros[iz++] = static_cast<uint8_t>(bit);
      }
    }
  }
  __syncthreads();

  const uint32_t x_u = s_x_u;
  const int min_act_ov = (margin_w > 0u) ? (max_ov > 0 ? max_ov - 1 : 0) : max_ov;
  for (int j = tid; j < m; j += kBBlock) {
    if (j == u) continue;
    const uint32_t xj = d_code[j];
    const int ov = __popc(x_u & xj);
    if (ov >= min_act_ov) {
      const uint32_t pos = atomicAdd(&s_n_act, 1u);
      s_act_word[pos] = xj;
      atomicAdd(&s_old_soft, s_pen_soft[ov]);
      atomicAdd(&s_old_strict, s_pen_strict[ov]);
    }
  }
  const uint32_t tlen = (tabu_len < kTabuRingSize) ? tabu_len : kTabuRingSize;
  if (static_cast<uint32_t>(tid) < tlen) {
    const uint32_t entry = d_tabu_ring[(ring_pos - 1u - static_cast<uint32_t>(tid)) & kTabuRingMask];
    if ((entry & 0xFFFF0000u) == (static_cast<uint32_t>(u) << 16)) {
      atomicOr(&s_forbid_add, 1u << ((entry >> 8) & 0xFFu));
      atomicOr(&s_forbid_drop, 1u << (entry & 0xFFu));
    }
  }
  __syncthreads();

  const int n_zeros = n - w;
  const int n_swaps = w * n_zeros;
  const int n_act = static_cast<int>(s_n_act);
  if (tid < n_swaps) {
    const int b1 = static_cast<int>(s_ones[tid / n_zeros]);
    const int b0 = static_cast<int>(s_zeros[tid % n_zeros]);
    const uint32_t xc = x_u ^ (1u << b1) ^ (1u << b0);
    const int pscale = (margin_w > 0u) ? 16 : 1;
    int32_t ns = 0, nstr = 0;
    bool dup = false;
    // M1: Invoke the EXACT shared production Step-B scoring helper (hoisted old sums, B1+B2).
    eval_swap_new_sums(xc, w, max_ov, strict_pow == 2u, pscale, static_cast<int>(margin_w), n_act,
                       s_act_word, ns, nstr, dup);
    out_dsoft[tid] = ns - s_old_soft;
    out_dstrict[tid] = nstr - s_old_strict;
    out_is_dup[tid] = dup ? 1u : 0u;
    out_is_tabu[tid] = ((((s_forbid_add >> b0) | (s_forbid_drop >> b1)) & 1u) != 0u) ? 1u : 0u;
  }
}

struct ModeBGpuHandle {
  int n, w, max_ov, m, n_islands;
  uint32_t* d_codes;
  uint32_t* d_best_codes;
  uint32_t* d_conf_e;
  uint16_t* d_conf_deg;
  uint32_t* d_tabu_rings;
  uint32_t* d_word_tabus;
  ModeBIslandMeta* d_meta;
  uint32_t* d_any_zero;
  uint8_t* d_word_wt;
  // N7: Dedicated non-blocking stream + pinned host staging for async Mode B overlap.
  cudaStream_t stream;
  cudaEvent_t ev_start, ev_stop, ev_done;
  ModeBIslandMeta* h_meta_pinned;
  uint32_t* h_any_zero_pinned;
  bool step_inflight;
  int block_threads;  // B5: 128 or 256 (default 256)
};

}  // namespace

extern "C" {

const char* cwc_modeb_last_error() { return g_modeb_err; }

int cwc_modeb_create(int n, int w, int max_ov, int m, int n_islands,
                     const uint32_t* init_codes,
                     const ModeBIslandMeta* init_meta,
                     void** out_handle) {
  cudaSetDeviceFlags(cudaDeviceScheduleBlockingSync);
  cudaGetLastError();

  ModeBGpuHandle* h = new ModeBGpuHandle{};
  h->n = n;
  h->w = w;
  h->max_ov = max_ov;
  h->block_threads = 256;
  h->m = m;
  h->n_islands = n_islands;
  h->step_inflight = false;

  const size_t tot_m = static_cast<size_t>(n_islands) * static_cast<size_t>(m);
  CK_B(cudaMalloc(&h->d_codes, tot_m * sizeof(uint32_t)));
  CK_B(cudaMalloc(&h->d_best_codes, tot_m * sizeof(uint32_t)));
  CK_B(cudaMalloc(&h->d_conf_e, tot_m * sizeof(uint32_t)));
  CK_B(cudaMalloc(&h->d_conf_deg, tot_m * sizeof(uint16_t)));
  CK_B(cudaMalloc(&h->d_word_tabus, tot_m * sizeof(uint32_t)));
  CK_B(cudaMalloc(&h->d_tabu_rings, static_cast<size_t>(n_islands) * kTabuRingSize * sizeof(uint32_t)));
  CK_B(cudaMalloc(&h->d_meta, static_cast<size_t>(n_islands) * sizeof(ModeBIslandMeta)));
  CK_B(cudaMalloc(&h->d_any_zero, sizeof(uint32_t)));
  CK_B(cudaMalloc(&h->d_word_wt, tot_m * sizeof(uint8_t)));
  CK_B(cudaMemset(h->d_word_wt, 1, tot_m * sizeof(uint8_t)));
  CK_B(cudaMallocHost(&h->h_meta_pinned, static_cast<size_t>(n_islands) * sizeof(ModeBIslandMeta)));
  CK_B(cudaMallocHost(&h->h_any_zero_pinned, sizeof(uint32_t)));

  CK_B(cudaStreamCreateWithFlags(&h->stream, cudaStreamNonBlocking));
  CK_B(cudaEventCreate(&h->ev_start));
  CK_B(cudaEventCreate(&h->ev_stop));
  CK_B(cudaEventCreateWithFlags(&h->ev_done, cudaEventBlockingSync));

  CK_B(cudaMemcpyAsync(h->d_codes, init_codes, tot_m * sizeof(uint32_t), cudaMemcpyHostToDevice, h->stream));
  CK_B(cudaMemcpyAsync(h->d_best_codes, init_codes, tot_m * sizeof(uint32_t), cudaMemcpyHostToDevice, h->stream));
  CK_B(cudaMemcpyAsync(h->d_meta, init_meta, static_cast<size_t>(n_islands) * sizeof(ModeBIslandMeta),
                       cudaMemcpyHostToDevice, h->stream));
  CK_B(cudaMemsetAsync(h->d_any_zero, 0, sizeof(uint32_t), h->stream));
  CK_B(cudaStreamSynchronize(h->stream));
  *out_handle = h;
  return 0;
}

int cwc_modeb_step_async(void* handle, int n_steps) {
  ModeBGpuHandle* h = static_cast<ModeBGpuHandle*>(handle);
  if (h->step_inflight) {
    snprintf(g_modeb_err, sizeof(g_modeb_err), "cwc_modeb_step_async called while step already in flight");
    return 1;
  }
  const int m = h->m;
  const int m_pad2 = (m + 1) & ~1;
  const size_t smem_bytes =
      static_cast<size_t>(m) * (sizeof(uint32_t) * 4 + sizeof(uint8_t) * 3) +
      static_cast<size_t>(m_pad2) * sizeof(uint16_t) + 64;
  const bool b128 = (h->block_threads == 128);
  if (smem_bytes > 48u * 1024u) {
    if (b128) {
      CK_B(cudaFuncSetAttribute(cwc_mode_b_kernel<128>, cudaFuncAttributeMaxDynamicSharedMemorySize,
                                static_cast<int>(smem_bytes)));
    } else {
      CK_B(cudaFuncSetAttribute(cwc_mode_b_kernel<256>, cudaFuncAttributeMaxDynamicSharedMemorySize,
                                static_cast<int>(smem_bytes)));
    }
  }

  CK_B(cudaMemsetAsync(h->d_any_zero, 0, sizeof(uint32_t), h->stream));
  CK_B(cudaEventRecord(h->ev_start, h->stream));
  if (b128) {
    cwc_mode_b_kernel<128><<<h->n_islands, 128, smem_bytes, h->stream>>>(
        h->n, h->w, h->max_ov, m, n_steps,
        h->d_codes, h->d_best_codes, h->d_conf_e, h->d_conf_deg,
        h->d_tabu_rings, h->d_word_tabus, h->d_meta, h->d_any_zero, h->d_word_wt);
  } else {
    cwc_mode_b_kernel<256><<<h->n_islands, 256, smem_bytes, h->stream>>>(
        h->n, h->w, h->max_ov, m, n_steps,
        h->d_codes, h->d_best_codes, h->d_conf_e, h->d_conf_deg,
        h->d_tabu_rings, h->d_word_tabus, h->d_meta, h->d_any_zero, h->d_word_wt);
  }
  CK_B(cudaGetLastError());
  CK_B(cudaEventRecord(h->ev_stop, h->stream));
  CK_B(cudaMemcpyAsync(h->h_meta_pinned, h->d_meta,
                       static_cast<size_t>(h->n_islands) * sizeof(ModeBIslandMeta),
                       cudaMemcpyDeviceToHost, h->stream));
  CK_B(cudaMemcpyAsync(h->h_any_zero_pinned, h->d_any_zero, sizeof(uint32_t),
                       cudaMemcpyDeviceToHost, h->stream));
  CK_B(cudaEventRecord(h->ev_done, h->stream));
  h->step_inflight = true;
  return 0;
}

int cwc_modeb_step_wait(void* handle,
                        ModeBIslandMeta* host_meta_out,
                        uint32_t* any_zero_out,
                        float* kernel_ms_out) {
  ModeBGpuHandle* h = static_cast<ModeBGpuHandle*>(handle);
  if (!h->step_inflight) {
    snprintf(g_modeb_err, sizeof(g_modeb_err), "cwc_modeb_step_wait called with no step in flight");
    return 1;
  }
  CK_B(cudaEventSynchronize(h->ev_done));
  CK_B(cudaEventElapsedTime(kernel_ms_out, h->ev_start, h->ev_stop));
  memcpy(host_meta_out, h->h_meta_pinned,
         static_cast<size_t>(h->n_islands) * sizeof(ModeBIslandMeta));
  *any_zero_out = *h->h_any_zero_pinned;
  h->step_inflight = false;
  return 0;
}

int cwc_modeb_step(void* handle, int n_steps,
                   ModeBIslandMeta* host_meta_out,
                   uint32_t* any_zero_out,
                   float* kernel_ms_out) {
  if (cwc_modeb_step_async(handle, n_steps) != 0) return 1;
  return cwc_modeb_step_wait(handle, host_meta_out, any_zero_out, kernel_ms_out);
}

int cwc_modeb_get_island(void* handle, int island_idx, int best_flag,
                         uint32_t* host_code_out,
                         uint32_t* host_conf_e_out,
                         uint16_t* host_conf_deg_out) {
  ModeBGpuHandle* h = static_cast<ModeBGpuHandle*>(handle);
  const size_t off = static_cast<size_t>(island_idx) * static_cast<size_t>(h->m);
  const uint32_t* src = best_flag ? h->d_best_codes : h->d_codes;
  CK_B(cudaMemcpyAsync(host_code_out, src + off, static_cast<size_t>(h->m) * sizeof(uint32_t),
                       cudaMemcpyDeviceToHost, h->stream));
  if (host_conf_e_out != nullptr) {
    CK_B(cudaMemcpyAsync(host_conf_e_out, h->d_conf_e + off,
                         static_cast<size_t>(h->m) * sizeof(uint32_t), cudaMemcpyDeviceToHost, h->stream));
  }
  if (host_conf_deg_out != nullptr) {
    CK_B(cudaMemcpyAsync(host_conf_deg_out, h->d_conf_deg + off,
                         static_cast<size_t>(h->m) * sizeof(uint16_t), cudaMemcpyDeviceToHost, h->stream));
  }
  CK_B(cudaStreamSynchronize(h->stream));
  return 0;
}

int cwc_modeb_set_island(void* handle, int island_idx,
                         const uint32_t* host_code,
                         const ModeBIslandMeta* host_meta) {
  ModeBGpuHandle* h = static_cast<ModeBGpuHandle*>(handle);
  const size_t off = static_cast<size_t>(island_idx) * static_cast<size_t>(h->m);
  CK_B(cudaMemcpyAsync(h->d_codes + off, host_code, static_cast<size_t>(h->m) * sizeof(uint32_t),
                       cudaMemcpyHostToDevice, h->stream));
  CK_B(cudaMemcpyAsync(h->d_best_codes + off, host_code, static_cast<size_t>(h->m) * sizeof(uint32_t),
                       cudaMemcpyHostToDevice, h->stream));
  CK_B(cudaMemcpyAsync(h->d_meta + island_idx, host_meta, sizeof(ModeBIslandMeta),
                       cudaMemcpyHostToDevice, h->stream));
  CK_B(cudaStreamSynchronize(h->stream));
  return 0;
}

// Phase 3 Parallel Tempering: update ONLY lightweight ModeBIslandMeta array on device
// (swapped temperatures) with ZERO codeword memory copies.
int cwc_modeb_update_meta(void* handle, const ModeBIslandMeta* host_meta) {
  ModeBGpuHandle* h = static_cast<ModeBGpuHandle*>(handle);
  CK_B(cudaMemcpyAsync(h->d_meta, host_meta,
                       static_cast<size_t>(h->n_islands) * sizeof(ModeBIslandMeta),
                       cudaMemcpyHostToDevice, h->stream));
  CK_B(cudaStreamSynchronize(h->stream));
  return 0;
}

int cwc_modeb_dump_state(void* handle,
                         uint32_t* host_codes_out,
                         uint32_t* host_best_codes_out,
                         uint32_t* host_tabu_rings_out,
                         uint32_t* host_word_tabus_out,
                         ModeBIslandMeta* host_meta_out) {
  ModeBGpuHandle* h = static_cast<ModeBGpuHandle*>(handle);
  const size_t tot_m = static_cast<size_t>(h->n_islands) * static_cast<size_t>(h->m);
  CK_B(cudaMemcpyAsync(host_codes_out, h->d_codes, tot_m * sizeof(uint32_t),
                       cudaMemcpyDeviceToHost, h->stream));
  CK_B(cudaMemcpyAsync(host_best_codes_out, h->d_best_codes, tot_m * sizeof(uint32_t),
                       cudaMemcpyDeviceToHost, h->stream));
  CK_B(cudaMemcpyAsync(host_tabu_rings_out, h->d_tabu_rings,
                       static_cast<size_t>(h->n_islands) * kTabuRingSize * sizeof(uint32_t),
                       cudaMemcpyDeviceToHost, h->stream));
  CK_B(cudaMemcpyAsync(host_word_tabus_out, h->d_word_tabus, tot_m * sizeof(uint32_t),
                       cudaMemcpyDeviceToHost, h->stream));
  CK_B(cudaMemcpyAsync(host_meta_out, h->d_meta,
                       static_cast<size_t>(h->n_islands) * sizeof(ModeBIslandMeta),
                       cudaMemcpyDeviceToHost, h->stream));
  CK_B(cudaStreamSynchronize(h->stream));
  return 0;
}

int cwc_modeb_restore_state(void* handle,
                            const uint32_t* host_codes,
                            const uint32_t* host_best_codes,
                            const uint32_t* host_tabu_rings,
                            const uint32_t* host_word_tabus,
                            const ModeBIslandMeta* host_meta) {
  ModeBGpuHandle* h = static_cast<ModeBGpuHandle*>(handle);
  const size_t tot_m = static_cast<size_t>(h->n_islands) * static_cast<size_t>(h->m);
  CK_B(cudaMemcpyAsync(h->d_codes, host_codes, tot_m * sizeof(uint32_t),
                       cudaMemcpyHostToDevice, h->stream));
  CK_B(cudaMemcpyAsync(h->d_best_codes, host_best_codes, tot_m * sizeof(uint32_t),
                       cudaMemcpyHostToDevice, h->stream));
  CK_B(cudaMemcpyAsync(h->d_tabu_rings, host_tabu_rings,
                       static_cast<size_t>(h->n_islands) * kTabuRingSize * sizeof(uint32_t),
                       cudaMemcpyHostToDevice, h->stream));
  CK_B(cudaMemcpyAsync(h->d_word_tabus, host_word_tabus, tot_m * sizeof(uint32_t),
                       cudaMemcpyHostToDevice, h->stream));
  CK_B(cudaMemcpyAsync(h->d_meta, host_meta,
                       static_cast<size_t>(h->n_islands) * sizeof(ModeBIslandMeta),
                       cudaMemcpyHostToDevice, h->stream));
  CK_B(cudaStreamSynchronize(h->stream));
  return 0;
}

// L-5 / checkpoint v3: PAWS per-word weights (uint8, n_islands * m) for bit-exact dump/restore.
int cwc_modeb_get_word_wt(void* handle, uint8_t* host_out) {
  ModeBGpuHandle* h = static_cast<ModeBGpuHandle*>(handle);
  const size_t tot_m = static_cast<size_t>(h->n_islands) * static_cast<size_t>(h->m);
  CK_B(cudaMemcpyAsync(host_out, h->d_word_wt, tot_m, cudaMemcpyDeviceToHost, h->stream));
  CK_B(cudaStreamSynchronize(h->stream));
  return 0;
}

// B5: select the main-kernel block size (128 or 256 threads). Both instantiations produce
// bit-identical island trajectories (verified by `cwc parity-mode-b`).
int cwc_modeb_set_block_threads(void* handle, int block_threads) {
  ModeBGpuHandle* h = static_cast<ModeBGpuHandle*>(handle);
  if (block_threads != 128 && block_threads != 256) {
    snprintf(g_modeb_err, sizeof(g_modeb_err), "block_threads=%d (must be 128 or 256)", block_threads);
    return 1;
  }
  if (h->step_inflight) {
    snprintf(g_modeb_err, sizeof(g_modeb_err), "cwc_modeb_set_block_threads called while a step is in flight");
    return 1;
  }
  h->block_threads = block_threads;
  return 0;
}

int cwc_modeb_set_word_wt(void* handle, const uint8_t* host_in) {
  ModeBGpuHandle* h = static_cast<ModeBGpuHandle*>(handle);
  const size_t tot_m = static_cast<size_t>(h->n_islands) * static_cast<size_t>(h->m);
  CK_B(cudaMemcpyAsync(h->d_word_wt, host_in, tot_m, cudaMemcpyHostToDevice, h->stream));
  CK_B(cudaStreamSynchronize(h->stream));
  return 0;
}

int cwc_modeb_eval_step_b(int n, int w, int max_ov, int m, int u,
                          uint32_t strict_pow, uint32_t margin_w,
                          const uint32_t* host_code,
                          const uint32_t* host_tabu_ring,
                          uint32_t ring_pos, uint32_t tabu_len,
                          int32_t* host_dsoft,
                          int32_t* host_dstrict,
                          uint8_t* host_is_dup,
                          uint8_t* host_is_tabu) {
  const int n_swaps = w * (n - w);
  uint32_t *d_code = nullptr, *d_ring = nullptr;
  int32_t *d_ds = nullptr, *d_dstr = nullptr;
  uint8_t *d_dup = nullptr, *d_tabu = nullptr;
  CK_B(cudaMalloc(&d_code, static_cast<size_t>(m) * sizeof(uint32_t)));
  CK_B(cudaMalloc(&d_ring, kTabuRingSize * sizeof(uint32_t)));
  CK_B(cudaMalloc(&d_ds, static_cast<size_t>(n_swaps) * sizeof(int32_t)));
  CK_B(cudaMalloc(&d_dstr, static_cast<size_t>(n_swaps) * sizeof(int32_t)));
  CK_B(cudaMalloc(&d_dup, static_cast<size_t>(n_swaps) * sizeof(uint8_t)));
  CK_B(cudaMalloc(&d_tabu, static_cast<size_t>(n_swaps) * sizeof(uint8_t)));

  CK_B(cudaMemcpy(d_code, host_code, static_cast<size_t>(m) * sizeof(uint32_t), cudaMemcpyHostToDevice));
  CK_B(cudaMemcpy(d_ring, host_tabu_ring, kTabuRingSize * sizeof(uint32_t), cudaMemcpyHostToDevice));

  const size_t smem_bytes = static_cast<size_t>(m) * sizeof(uint32_t) + 64;
  cwc_mode_b_eval_step_b_kernel<<<1, kBBlock, smem_bytes>>>(
      n, w, max_ov, m, u, strict_pow, margin_w, d_code, d_ring, ring_pos, tabu_len,
      d_ds, d_dstr, d_dup, d_tabu);
  CK_B(cudaGetLastError());
  CK_B(cudaDeviceSynchronize());

  CK_B(cudaMemcpy(host_dsoft, d_ds, static_cast<size_t>(n_swaps) * sizeof(int32_t), cudaMemcpyDeviceToHost));
  CK_B(cudaMemcpy(host_dstrict, d_dstr, static_cast<size_t>(n_swaps) * sizeof(int32_t), cudaMemcpyDeviceToHost));
  CK_B(cudaMemcpy(host_is_dup, d_dup, static_cast<size_t>(n_swaps) * sizeof(uint8_t), cudaMemcpyDeviceToHost));
  CK_B(cudaMemcpy(host_is_tabu, d_tabu, static_cast<size_t>(n_swaps) * sizeof(uint8_t), cudaMemcpyDeviceToHost));

  cudaFree(d_code);
  cudaFree(d_ring);
  cudaFree(d_ds);
  cudaFree(d_dstr);
  cudaFree(d_dup);
  cudaFree(d_tabu);
  return 0;
}

void cwc_modeb_destroy(void* handle) {
  ModeBGpuHandle* h = static_cast<ModeBGpuHandle*>(handle);
  if (!h) return;
  if (h->stream) {
    cudaStreamSynchronize(h->stream);
  }
  if (h->d_codes) cudaFree(h->d_codes);
  if (h->d_best_codes) cudaFree(h->d_best_codes);
  if (h->d_conf_e) cudaFree(h->d_conf_e);
  if (h->d_conf_deg) cudaFree(h->d_conf_deg);
  if (h->d_tabu_rings) cudaFree(h->d_tabu_rings);
  if (h->d_word_tabus) cudaFree(h->d_word_tabus);
  if (h->d_meta) cudaFree(h->d_meta);
  if (h->d_any_zero) cudaFree(h->d_any_zero);
  if (h->d_word_wt) cudaFree(h->d_word_wt);
  if (h->h_meta_pinned) cudaFreeHost(h->h_meta_pinned);
  if (h->h_any_zero_pinned) cudaFreeHost(h->h_any_zero_pinned);
  if (h->ev_start) cudaEventDestroy(h->ev_start);
  if (h->ev_stop) cudaEventDestroy(h->ev_stop);
  if (h->ev_done) cudaEventDestroy(h->ev_done);
  if (h->stream) cudaStreamDestroy(h->stream);
  delete h;
}

}  // extern "C"
