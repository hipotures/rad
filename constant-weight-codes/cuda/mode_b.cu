// CUDA Mode B: Soft-Penalty Single Bit-Swap Tabu / Annealed Gibbs Parallel Islands Engine
// for binary constant-weight codes A(n, d, w) with 16 <= n <= 32.
//
// Architecture (Phase E Bit-Transposed 2nd-Difference Kernel):
//   - 1 CUDA block (128 or 256 threads) = 1 independent island (entire M-word code in shared memory).
//   - Every move evaluates the COMPLETE exact 1-bit-swap neighborhood of a chosen word u:
//     all w * (n - w) <= 255 bit-swaps evaluated in parallel using the exact second-difference
//     decomposition:
//         Delta(b1 -> b0) = F[b1] + G[b0] - H(b1, b0),
//     where H(b1, b0) = sum_k bit_{b1}(w_k) * bit_{b0}(w_k) * C(ov_k) and C(o) = p(o-1)-2p(o)+p(o+1)
//     is piecewise-constant per overlap bucket (B0: ov==max_ov, Bm1: ov==max_ov-1, B_gt0: ov>max_ov,
//     B1: ov==max_ov+1, and 3-bit bit-sliced PAWS weights (wt-1) in 0..7).
//   - Packing each bucket into 32-word transposed bitplanes via 5-stage warp XOR transpose turns
//     Step B's O(M) scalar loop into O(ceil(|B0|/32) + n_extra) `__popc` instructions per swap
//     (2-8 popcounts instead of 140-250!), with O(1) duplicate ban (`s_dup_mask[b1] >> b0`) and
//     100%-exact scalar fallback if an adversarial step ever exceeds the 22-chunk bitplane pool.
//   - 100% bit-exact parity with CPU reference and across 128T / 256T instantiations across all
//     4 regimes (strict_pow=1/2, margin_w>=0, PAWS).

#include <cmath>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <cuda_runtime.h>

namespace {

// Block size of the single-step verification kernel; the main kernel is instantiated for 128 and
// 256 threads and selected per handle with cwc_modeb_set_block_threads.
constexpr int kBBlock = 256;
constexpr int kTabuRingSize = 64;
constexpr int kTabuRingMask = kTabuRingSize - 1;
constexpr int kPlaneCap = 22;
constexpr int kMaxChunkSteps = 60000;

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

// 5-stage in-warp 32x32 bit-matrix transpose: lane i holds 32-bit word i; returns bit-column i
// (bit k of output on lane b equals bit b of input on lane k). ~20 warp ops vs 192 for 32 ballots.
__device__ __forceinline__ uint32_t warp_transpose32_xor(uint32_t x, int lane) {
#define TSTAGE(s, mask)                                                      \
  do {                                                                       \
    const uint32_t p = __shfl_xor_sync(0xFFFFFFFFu, x, s);                   \
    const bool hi = (lane & (s)) != 0;                                       \
    const uint32_t keep = hi ? (x & ~(mask)) : (x & (mask));                 \
    const uint32_t take = hi ? ((p & ~(mask)) >> (s)) : ((p & (mask)) << (s)); \
    x = keep | take;                                                         \
  } while (0)
  TSTAGE(16, 0x0000FFFFu);
  TSTAGE(8,  0x00FF00FFu);
  TSTAGE(4,  0x0F0F0F0Fu);
  TSTAGE(2,  0x33333333u);
  TSTAGE(1,  0x55555555u);
#undef TSTAGE
  return x;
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
  uint32_t margin_w;     // low 16b: kissing-margin weight; high 16b: PAWS period
  uint32_t initialized;  // 0 => fresh init; 1 => resume; 2 => recompute E/deg keeping best/tabu/wt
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

// Exact scalar fallback for H(b1, b0) when an adversarial step overflows kPlaneCap bitplanes.
__device__ __forceinline__ void modeb_eval_extra_overflow(
    int b1, int b0, int m, int max_ov, uint32_t x_u,
    int n0, int nm1, int n_conf, int n_paws,
    bool has_margin, bool has_paws, bool pow2,
    int pscale, int pmargin, int c0_wsoft,
    const uint32_t* s_code, const uint16_t* s_idx0, const uint16_t* s_idx_c,
    const uint8_t* s_word_wt,
    int32_t& h_str, int32_t& h_soft) {
  int32_t h0 = 0;
  for (int r = 0; r < n0; ++r) {
    const uint32_t pw = s_code[s_idx0[r]];
    if (((pw >> b1) & (pw >> b0)) & 1u) h0 += 1;
  }
  h_str = h0;
  h_soft = c0_wsoft * h0;
  if (has_margin) {
    for (int r = 0; r < nm1; ++r) {
      const uint32_t pw = s_code[s_idx0[m - 1 - r]];
      if (((pw >> b1) & (pw >> b0)) & 1u) h_soft += pmargin;
    }
  }
  for (int k = 0; k < n_conf; ++k) {
    const int j = static_cast<int>(s_idx_c[k]);
    const uint32_t pw = s_code[j];
    if (((pw >> b1) & (pw >> b0)) & 1u) {
      if (pow2) {
        h_str += 2;
        h_soft += 2 * pscale * (has_paws ? static_cast<int>(s_word_wt[j]) : 1);
      }
      if (has_margin && __popc(x_u & pw) == max_ov + 1) {
        h_soft += pmargin;
      }
    }
  }
  if (has_paws) {
    for (int r = 0; r < n_paws; ++r) {
      const int j = static_cast<int>(s_idx_c[m - 1 - r]);
      const uint32_t pw = s_code[j];
      if (((pw >> b1) & (pw >> b0)) & 1u) {
        h_soft += static_cast<int>(s_word_wt[j] - 1u);
      }
    }
  }
}

static size_t modeb_smem_bytes(int m) {
  const int m_pad2 = (m + 1) & ~1;
  const int p_pad2 = (kPlaneCap + 1) & ~1;
  // Layout (4-byte aligned):
  //   uint32_t s_code[m]
  //   uint32_t s_conf_e[m]
  //   uint32_t s_plane[kPlaneCap * 32]
  //   uint16_t s_conf_deg[m_pad2]
  //   uint16_t s_word_tabu_rel[m_pad2]
  //   uint16_t s_idx0[m_pad2]      (B0 from 0 upward, Bm1 from m-1 downward)
  //   uint16_t s_idx_c[m_pad2]     (B_gt0 from 0 upward, PAWS ov==max_ov from m-1 downward)
  //   int16_t  s_ex_wstr[p_pad2]
  //   int16_t  s_ex_wsoft[p_pad2]
  //   uint8_t  s_word_wt[m]
  return static_cast<size_t>(m) * (sizeof(uint32_t) * 2 + sizeof(uint8_t)) +
         static_cast<size_t>(kPlaneCap) * 32u * sizeof(uint32_t) +
         static_cast<size_t>(m_pad2) * 4u * sizeof(uint16_t) +
         static_cast<size_t>(p_pad2) * 2u * sizeof(int16_t) + 64u;
}

// Persistent Mode B multi-step kernel (instantiated for BT = 128 and BT = 256; bit-identical!).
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
  static_assert(BT == 128 || BT == 256, "BT must be 128 or 256");
  constexpr int kWarps = BT / 32;
  extern __shared__ unsigned char smem[];
  const int m_pad2 = (m + 1) & ~1;
  const int p_pad2 = (kPlaneCap + 1) & ~1;
  uint32_t* s_code = reinterpret_cast<uint32_t*>(smem);
  uint32_t* s_conf_e = s_code + m;
  uint32_t* s_plane = s_conf_e + m;
  uint16_t* s_conf_deg = reinterpret_cast<uint16_t*>(s_plane + kPlaneCap * 32);
  uint16_t* s_word_tabu_rel = s_conf_deg + m_pad2;
  uint16_t* s_idx0 = s_word_tabu_rel + m_pad2;
  uint16_t* s_idx_c = s_idx0 + m_pad2;
  int16_t* s_ex_wstr = reinterpret_cast<int16_t*>(s_idx_c + m_pad2);
  int16_t* s_ex_wsoft = s_ex_wstr + p_pad2;
  uint8_t* s_word_wt = reinterpret_cast<uint8_t*>(s_ex_wsoft + p_pad2);

  __shared__ int32_t s_pen_strict[34];
  __shared__ int32_t s_pen_soft[34];
  __shared__ uint32_t s_tabu_ring[kTabuRingSize];
  __shared__ uint8_t s_ones[32];
  __shared__ uint8_t s_zeros[32];
  __shared__ uint8_t s_sw_i1[256];
  __shared__ uint8_t s_sw_i0[256];
  __shared__ uint32_t s_dup_mask[32];
  __shared__ int32_t s_fg_str[32];
  __shared__ int32_t s_fg_soft[32];
  __shared__ int32_t s_red4[4 * kWarps];
  __shared__ uint32_t s_red_u[kWarps];
  __shared__ float s_red_f[kWarps];
  __shared__ int32_t s_red_i[kWarps];
  __shared__ int32_t s_red_dsoft[kWarps];
  __shared__ int32_t s_red_dstrict[kWarps];

  __shared__ ModeBIslandMeta s_meta;
  __shared__ int32_t s_u;
  __shared__ uint32_t s_x_u;
  __shared__ uint32_t s_x_new;
  __shared__ uint32_t s_n0;
  __shared__ uint32_t s_nm1;
  __shared__ uint32_t s_n_conf;
  __shared__ uint32_t s_n1;
  __shared__ uint32_t s_n_paws;
  __shared__ uint32_t s_n_extra;
  __shared__ uint32_t s_ex_ovf;
  __shared__ uint32_t s_step_seed;
  __shared__ float s_cur_temp;
  __shared__ int32_t s_save_best;
  __shared__ int32_t s_stop_now;
  __shared__ int32_t s_accept_move;
  __shared__ int32_t s_accept_dsoft;
  __shared__ uint32_t s_forbid_add;
  __shared__ uint32_t s_forbid_drop;

  const int tid = threadIdx.x;
  const int lane = tid & 31;
  const int warp = tid >> 5;
  const int isl = blockIdx.x;
  const size_t base_m = static_cast<size_t>(isl) * static_cast<size_t>(m);
  const uint32_t lower_mask = (1u << lane) - 1u;

  const int n_zeros = n - w;
  const int n_swaps = w * n_zeros;

  for (int sw = tid; sw < n_swaps; sw += BT) {
    s_sw_i1[sw] = static_cast<uint8_t>(sw / n_zeros);
    s_sw_i0[sw] = static_cast<uint8_t>(sw % n_zeros);
  }

  if (tid == 0) {
    s_meta = d_meta[isl];
    s_stop_now = 0;
  }
  __syncthreads();

  const uint32_t step0 = s_meta.step;
  const uint32_t eff_margin_w = s_meta.margin_w & 0xFFFFu;
  const uint32_t paws_period = (s_meta.margin_w >> 16) & 0xFFFFu;
  const bool has_margin = (eff_margin_w > 0u);
  const bool has_paws = (paws_period > 0u);
  const bool pow2 = (s_meta.strict_pow == 2u);
  const int pscale = has_margin ? 16 : 1;
  const int pmargin = static_cast<int>(eff_margin_w);
  const int c0_wsoft = pscale - 2 * pmargin;

  if (tid < 34) {
    int o = tid;
    int ex = o - max_ov;
    int ps = (ex > 0) ? (pow2 ? (ex * ex) : ex) : 0;
    int psoft = ps * pscale;
    if (o == max_ov) psoft += pmargin;
    s_pen_strict[o] = ps;
    s_pen_soft[o] = psoft;
  }

  // Host chunks launches into <= kMaxChunkSteps (60000) steps so rel_tabu fits in uint16_t.
  for (int j = tid; j < m; j += BT) {
    s_code[j] = d_codes[base_m + j];
    uint32_t wt = (s_meta.initialized != 0u) ? d_word_tabus[base_m + j] : 0u;
    if (s_meta.initialized == 0u) d_word_tabus[base_m + j] = 0u;
    uint32_t rel = (wt > step0) ? (wt - step0) : 0u;
    s_word_tabu_rel[j] = static_cast<uint16_t>((rel < 65535u) ? rel : 65535u);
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

  // Compute initial per-word conf_e / conf_deg when initialized == 0 (fresh) or 2 (recompute).
  if (s_meta.initialized != 1u) {
    const bool is_fresh = (s_meta.initialized == 0u);
    int32_t loc_e_sum = 0, loc_cw = 0, loc_soft = 0;
    for (int i = tid; i < m; i += BT) {
      const uint32_t xi = s_code[i];
      int32_t ei = 0, di = 0;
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
    block_sum4<kWarps>(loc_e_sum, loc_cw, loc_soft, 0, s_red4, tot_e2, tot_cw, tot_soft2, d3);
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
    if (is_fresh) {
      for (int j = tid; j < m; j += BT) {
        d_best_codes[base_m + j] = s_code[j];
      }
    }
    __syncthreads();
  }

  // Prepare iteration 0 header state before entering main loop (eliminates 1 barrier/step).
  if (!s_stop_now && n_steps > 0) {
    if (tid == 0) {
      s_meta.step += 1u;
      const uint64_t r64 = xorshift64s(s_meta.rng_state);
      s_step_seed = static_cast<uint32_t>(r64 ^ (r64 >> 32));
      if (s_meta.reheat_left > 0u) {
        const float frac =
            static_cast<float>(s_meta.reheat_left) /
            static_cast<float>(s_meta.reheat_steps > 0u ? s_meta.reheat_steps : 1u);
        s_cur_temp = s_meta.temp_base + (s_meta.temp_reheat - s_meta.temp_base) * frac;
        s_meta.reheat_left -= 1u;
      } else {
        s_cur_temp = s_meta.temp_base;
      }
      s_n0 = 0u; s_nm1 = 0u; s_n_conf = 0u; s_n1 = 0u; s_n_paws = 0u; s_n_extra = 0u; s_ex_ovf = 0u;
      s_save_best = 0; s_forbid_add = 0u; s_forbid_drop = 0u;
    }
    if (tid < 32) {
      s_dup_mask[tid] = 0u;
      s_fg_str[tid] = 0;
      s_fg_soft[tid] = 0;
    }
  }
  __syncthreads();

  for (int it = 0; it < n_steps; ++it) {
    if (s_stop_now) break;

    const uint32_t g_step = step0 + static_cast<uint32_t>(it);
    if (has_paws && g_step > 0u && (g_step % paws_period) == 0u &&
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

    // Step 0: Select word u (hoisted do_core_move branch; skips ~95% of words when !do_core_move).
    const uint32_t step = s_meta.step;
    const uint32_t rel_step = step - step0;
    const uint32_t sseed = s_step_seed;
    const bool hot_melt =
        (s_meta.reheat_left > 0u) && (s_meta.reheat_left * 4u > s_meta.reheat_steps * 3u);
    const uint32_t eff_core_pct = hot_melt ? 85u : s_meta.core_pct;
    const bool do_core_move =
        (s_meta.cur_conf_words == 0u) || ((sseed % 100u) < eff_core_pct);

    uint32_t my_key = 0u;
    int32_t my_idx = -1;
    if (do_core_move) {
      for (int j = tid; j < m; j += BT) {
        const uint32_t r = mix32(sseed ^ (static_cast<uint32_t>(j) * 0x9E3779B9u));
        const bool non_tabu = (static_cast<uint32_t>(s_word_tabu_rel[j]) <= rel_step);
        const uint32_t key = (non_tabu ? 0x80000000u : 0x10000000u) | (r & 0x0FFFFFFFu);
        if (key > my_key) { my_key = key; my_idx = j; }
      }
    } else {
      for (int j = tid; j < m; j += BT) {
        if (s_conf_deg[j] > 0u) {
          const uint32_t r = mix32(sseed ^ (static_cast<uint32_t>(j) * 0x9E3779B9u));
          const bool non_tabu = (static_cast<uint32_t>(s_word_tabu_rel[j]) <= rel_step);
          const uint32_t ce = s_conf_e[j];
          const uint32_t boost = (ce < 64u ? ce : 63u) << 18;
          const uint32_t key = (non_tabu ? 0x80000000u : 0x20000000u) + boost + (r & 0x000FFFFFu);
          if (key > my_key) { my_key = key; my_idx = j; }
        }
      }
    }
    for (int off = 16; off > 0; off >>= 1) {
      uint32_t ov = __shfl_down_sync(0xFFFFFFFFu, my_key, off);
      int32_t oi = __shfl_down_sync(0xFFFFFFFFu, my_idx, off);
      if (ov > my_key || (ov == my_key && oi < my_idx)) { my_key = ov; my_idx = oi; }
    }
    if (lane == 0) { s_red_u[warp] = my_key; s_red_i[warp] = my_idx; }
    __syncthreads();

    if (warp == 0) {
      uint32_t bv = (lane < kWarps) ? s_red_u[lane] : 0u;
      int32_t bi = (lane < kWarps) ? s_red_i[lane] : -1;
      for (int off = kWarps >> 1; off > 0; off >>= 1) {
        uint32_t ov = __shfl_down_sync(0xFFFFFFFFu, bv, off);
        int32_t oi = __shfl_down_sync(0xFFFFFFFFu, bi, off);
        if (ov > bv || (ov == bv && oi < bi)) { bv = ov; bi = oi; }
      }
      int32_t win_u = __shfl_sync(0xFFFFFFFFu, bi, 0);
      if (win_u < 0 || win_u >= m) win_u = static_cast<int32_t>(sseed % static_cast<uint32_t>(m));
      const uint32_t xu = s_code[win_u];
      if (lane == 0) {
        s_u = win_u;
        s_x_u = xu;
      }
      const bool in_n = (lane < n);
      const bool is_one = in_n && (((xu >> lane) & 1u) != 0u);
      const uint32_t ones_mask = __ballot_sync(0xFFFFFFFFu, is_one);
      const uint32_t zeros_mask = __ballot_sync(0xFFFFFFFFu, in_n && !is_one);
      if (in_n) {
        if (is_one) {
          s_ones[__popc(ones_mask & lower_mask)] = static_cast<uint8_t>(lane);
        } else {
          s_zeros[__popc(zeros_mask & lower_mask)] = static_cast<uint8_t>(lane);
        }
      }
    }
    __syncthreads();

    const int u = s_u;
    const uint32_t x_u = s_x_u;

    // ------------------------------------------------------------------
    // Step A1: Warp-aggregated compaction of uint16_t indices into B0, Bm1, B_gt0, PAWS-B0
    // ------------------------------------------------------------------
    const int m_round = (m + BT - 1) & ~(BT - 1);
    for (int j = tid; j < m_round; j += BT) {
      const bool valid = (j < m && j != u);
      const uint32_t xj = valid ? s_code[j] : 0u;
      // Sentinel -2 guarantees invalid lanes never match max_ov-1 even when max_ov == 0.
      const int ov = valid ? __popc(x_u & xj) : -2;

      if (ov == w - 1) {
        const int b1d = __ffs(x_u & ~xj) - 1;
        const int b0d = __ffs(xj & ~x_u) - 1;
        atomicOr(&s_dup_mask[b1d], 1u << b0d);
      }

      const bool is_b0 = (ov == max_ov);
      const uint32_t m0 = __ballot_sync(0xFFFFFFFFu, is_b0);
      if (m0 != 0u) {
        int base = 0;
        if (lane == 0) base = static_cast<int>(atomicAdd(&s_n0, static_cast<uint32_t>(__popc(m0))));
        base = __shfl_sync(0xFFFFFFFFu, base, 0);
        if (is_b0) s_idx0[base + __popc(m0 & lower_mask)] = static_cast<uint16_t>(j);
      }

      if (has_margin) {
        const bool is_m1 = (ov == max_ov - 1);
        const uint32_t mm1 = __ballot_sync(0xFFFFFFFFu, is_m1);
        if (mm1 != 0u) {
          int base = 0;
          if (lane == 0) base = static_cast<int>(atomicAdd(&s_nm1, static_cast<uint32_t>(__popc(mm1))));
          base = __shfl_sync(0xFFFFFFFFu, base, 0);
          if (is_m1) s_idx0[m - 1 - (base + __popc(mm1 & lower_mask))] = static_cast<uint16_t>(j);
        }
      }

      if (has_paws) {
        const bool is_p0 = is_b0 && (s_word_wt[j] > 1u);
        const uint32_t mp0 = __ballot_sync(0xFFFFFFFFu, is_p0);
        if (mp0 != 0u) {
          int base = 0;
          if (lane == 0) base = static_cast<int>(atomicAdd(&s_n_paws, static_cast<uint32_t>(__popc(mp0))));
          base = __shfl_sync(0xFFFFFFFFu, base, 0);
          if (is_p0) {
            s_idx_c[m - 1 - (base + __popc(mp0 & lower_mask))] = static_cast<uint16_t>(j);
          }
        }
      }

      const bool is_gt = (ov > max_ov);
      const uint32_t mg = __ballot_sync(0xFFFFFFFFu, is_gt);
      if (mg != 0u) {
        int base = 0;
        if (lane == 0) base = static_cast<int>(atomicAdd(&s_n_conf, static_cast<uint32_t>(__popc(mg))));
        base = __shfl_sync(0xFFFFFFFFu, base, 0);
        if (is_gt) {
          const int pos = base + __popc(mg & lower_mask);
          s_idx_c[pos] = static_cast<uint16_t>(j);
          if (has_margin && ov == max_ov + 1) atomicAdd(&s_n1, 1u);
        }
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
    // Step A2: Fused 5-stage XOR bitplane transpose into s_plane + 1st-difference F/G tables
    // ------------------------------------------------------------------
    const int n0 = static_cast<int>(s_n0);
    const int nm1 = static_cast<int>(s_nm1);
    const int n_conf = static_cast<int>(s_n_conf);
    const int n_paws = static_cast<int>(s_n_paws);
    const int c0 = (n0 + 31) >> 5;
    const int cm1 = has_margin ? ((nm1 + 31) >> 5) : 0;
    const int cc = pow2 ? ((n_conf + 31) >> 5) : 0;
    const int c1 = (has_margin && s_n1 > 0u) ? ((n_conf + 31) >> 5) : 0;
    const int cp = (has_paws && n_paws > 0) ? ((n_paws + 31) >> 5) : 0;
    const int tot_chunks = c0 + cm1 + cc + c1 + cp;
    const int ex_cap = (kPlaneCap > c0) ? (kPlaneCap - c0) : 0;
    if (c0 > kPlaneCap && tid == 0) {
      s_ex_ovf = 1u;
    }
    const bool lane_in_n = (lane < n);
    const bool lane_is_one = lane_in_n && (((x_u >> lane) & 1u) != 0u);

    auto emit_extra = [&](uint32_t word_masked, int16_t wstr, int16_t wsoft) -> uint32_t {
      const uint32_t col = warp_transpose32_xor(word_masked, lane);
      int slot = 0;
      if (lane == 0) {
        slot = static_cast<int>(atomicAdd(&s_n_extra, 1u));
        if (slot < ex_cap) {
          s_ex_wstr[slot] = wstr;
          s_ex_wsoft[slot] = wsoft;
        } else {
          s_ex_ovf = 1u;
        }
      }
      slot = __shfl_sync(0xFFFFFFFFu, slot, 0);
      if (slot < ex_cap) {
        s_plane[(c0 + slot) * 32 + lane] = col;
      }
      return col;
    };

    int32_t loc_fg_str = 0;
    int32_t loc_fg_soft = 0;

    for (int task = warp; task <= tot_chunks; task += kWarps) {
      if (task < c0) {
        const int idx = task * 32 + lane;
        const uint32_t word = (idx < n0) ? s_code[s_idx0[idx]] : 0u;
        const uint32_t col = warp_transpose32_xor(word, lane);
        if (task < kPlaneCap) {
          s_plane[task * 32 + lane] = col;
        }
        if (lane_in_n) {
          const int32_t cnt = __popc(col);
          if (lane_is_one) {
            if (has_margin) loc_fg_soft -= pmargin * cnt;
          } else {
            loc_fg_str += cnt;
            loc_fg_soft += (pscale - pmargin) * cnt;
          }
        }
      } else if (task < c0 + cm1) {
        const int idx = (task - c0) * 32 + lane;
        const uint32_t word = (idx < nm1) ? s_code[s_idx0[m - 1 - idx]] : 0u;
        const uint32_t col = emit_extra(word, 0, static_cast<int16_t>(pmargin));
        if (lane_in_n && !lane_is_one) {
          loc_fg_soft += pmargin * __popc(col);
        }
      } else if (task < c0 + cm1 + cc) {
        const int idx = (task - c0 - cm1) * 32 + lane;
        const bool ok = (idx < n_conf);
        const int j = ok ? static_cast<int>(s_idx_c[idx]) : 0;
        const uint32_t word = ok ? s_code[j] : 0u;
        emit_extra(word, 2, static_cast<int16_t>(2 * pscale));
        if (has_paws) {
          const int ew = ok ? static_cast<int>(s_word_wt[j] - 1u) : 0;
          for (int bit = 0; bit < 3; ++bit) {
            if (__ballot_sync(0xFFFFFFFFu, (ew >> bit) & 1) != 0u) {
              emit_extra(((ew >> bit) & 1) ? word : 0u, 0, static_cast<int16_t>(2 << bit));
            }
          }
        }
      } else if (task < c0 + cm1 + cc + c1) {
        const int idx = (task - c0 - cm1 - cc) * 32 + lane;
        const uint32_t raw_w = (idx < n_conf) ? s_code[s_idx_c[idx]] : 0u;
        const uint32_t word = (idx < n_conf && __popc(x_u & raw_w) == max_ov + 1) ? raw_w : 0u;
        emit_extra(word, 0, static_cast<int16_t>(pmargin));
      } else if (task < tot_chunks) {
        const int idx = (task - c0 - cm1 - cc - c1) * 32 + lane;
        const bool ok = (idx < n_paws);
        const int j = ok ? static_cast<int>(s_idx_c[m - 1 - idx]) : 0;
        const uint32_t word = ok ? s_code[j] : 0u;
        const int ew = ok ? static_cast<int>(s_word_wt[j] - 1u) : 0;
        for (int bit = 0; bit < 3; ++bit) {
          if (__ballot_sync(0xFFFFFFFFu, (ew >> bit) & 1) != 0u) {
            const uint32_t col = emit_extra(((ew >> bit) & 1) ? word : 0u, 0, static_cast<int16_t>(1 << bit));
            if (lane_in_n && !lane_is_one) {
              loc_fg_soft += (1 << bit) * __popc(col);
            }
          }
        }
      } else if (lane_in_n) {
        for (int k = 0; k < n_conf; ++k) {
          const int j = static_cast<int>(s_idx_c[k]);
          const uint32_t xj = s_code[j];
          if ((xj >> lane) & 1u) {
            const int ov = __popc(x_u & xj);
            const int ds = lane_is_one ? (s_pen_strict[ov - 1] - s_pen_strict[ov])
                                       : (s_pen_strict[ov + 1] - s_pen_strict[ov]);
            const int dsf = lane_is_one ? (s_pen_soft[ov - 1] - s_pen_soft[ov])
                                        : (s_pen_soft[ov + 1] - s_pen_soft[ov]);
            loc_fg_str += ds;
            loc_fg_soft += (has_paws ? static_cast<int>(s_word_wt[j]) : 1) * dsf;
          }
        }
      }
    }

    if (lane_in_n) {
      if (loc_fg_str != 0) atomicAdd(&s_fg_str[lane], loc_fg_str);
      if (loc_fg_soft != 0) atomicAdd(&s_fg_soft[lane], loc_fg_soft);
    }
    __syncthreads();

    // ------------------------------------------------------------------
    // Step B: Unified Bit-Transposed 2nd-Difference Swap Evaluation
    // ------------------------------------------------------------------
    const int n_extra = static_cast<int>(s_n_extra);
    const bool ex_ovf = (s_ex_ovf != 0u);
    const uint32_t forbid_add = s_forbid_add;
    const uint32_t forbid_drop = s_forbid_drop;
    float my_score = 1e35f;
    int32_t my_sw = tid;
    int32_t my_dsoft = 0;
    int32_t my_dstrict = 0;
#pragma unroll 1
    for (int pass = 0; pass < (255 + BT) / BT; ++pass) {
      const int sw = tid + pass * BT;
      if (sw >= n_swaps) break;
      const int b1 = static_cast<int>(s_ones[s_sw_i1[sw]]);
      const int b0 = static_cast<int>(s_zeros[s_sw_i0[sw]]);

      const bool is_dup = ((s_dup_mask[b1] >> b0) & 1u) != 0u;
      if (!is_dup) {
        int32_t h_str = 0;
        int32_t h_soft = 0;
        if (!ex_ovf) {
          const uint32_t* p1 = s_plane + b1;
          const uint32_t* p0 = s_plane + b0;
          int32_t h0 = 0;
          for (int c = 0; c < c0; ++c) {
            h0 += __popc(p1[c * 32] & p0[c * 32]);
          }
          h_str = h0;
          h_soft = c0_wsoft * h0;
          for (int e = 0; e < n_extra; ++e) {
            const int32_t he = __popc(p1[(c0 + e) * 32] & p0[(c0 + e) * 32]);
            h_str += static_cast<int32_t>(s_ex_wstr[e]) * he;
            h_soft += static_cast<int32_t>(s_ex_wsoft[e]) * he;
          }
        } else {
          modeb_eval_extra_overflow(b1, b0, m, max_ov, x_u, n0, nm1, n_conf, n_paws,
                                    has_margin, has_paws, pow2, pscale, pmargin, c0_wsoft,
                                    s_code, s_idx0, s_idx_c, s_word_wt, h_str, h_soft);
        }

        const int32_t delta_strict = s_fg_str[b1] + s_fg_str[b0] - h_str;
        const int32_t delta_soft = s_fg_soft[b1] + s_fg_soft[b0] - h_soft;

        bool is_tabu = ((((forbid_add >> b0) | (forbid_drop >> b1)) & 1u) != 0u);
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
        if (is_tabu) sc += 1e15f;
        if (sc < my_score) {
          my_score = sc;
          my_sw = sw;
          my_dsoft = delta_soft;
          my_dstrict = delta_strict;
        }
      }
    }

    for (int off = 16; off > 0; off >>= 1) {
      const float ov = __shfl_down_sync(0xFFFFFFFFu, my_score, off);
      const int32_t oi = __shfl_down_sync(0xFFFFFFFFu, my_sw, off);
      const int32_t ods = __shfl_down_sync(0xFFFFFFFFu, my_dsoft, off);
      const int32_t odst = __shfl_down_sync(0xFFFFFFFFu, my_dstrict, off);
      if (ov < my_score || (ov == my_score && oi < my_sw)) {
        my_score = ov; my_sw = oi; my_dsoft = ods; my_dstrict = odst;
      }
    }
    if (lane == 0) {
      s_red_f[warp] = my_score;
      s_red_i[warp] = my_sw;
      s_red_dsoft[warp] = my_dsoft;
      s_red_dstrict[warp] = my_dstrict;
    }
    __syncthreads();

    if (tid == 0) {
      float best_sc = s_red_f[0];
      int32_t best_tid = s_red_i[0];
      int32_t dsoft = s_red_dsoft[0];
      int32_t dstrict = s_red_dstrict[0];
      for (int ww = 1; ww < kWarps; ++ww) {
        if (s_red_f[ww] < best_sc || (s_red_f[ww] == best_sc && s_red_i[ww] < best_tid)) {
          best_sc = s_red_f[ww];
          best_tid = s_red_i[ww];
          dsoft = s_red_dsoft[ww];
          dstrict = s_red_dstrict[ww];
        }
      }
      s_accept_move = 0;
      if (best_tid >= 0 && best_tid < n_swaps && best_sc < 1e14f) {
        const bool is_aspir =
            (static_cast<int32_t>(s_meta.cur_strict_e) + dstrict) <
            static_cast<int32_t>(s_meta.best_strict_e);
        bool accept = false;
        if (is_aspir || dsoft <= 0) {
          accept = true;
        } else {
          const float eff_t = (s_cur_temp > 0.0f) ? s_cur_temp : 0.0f;
          if (eff_t > 0.0f) {
            const float u_acc = u01_open(mix32(sseed ^ 0x517CC1B7u));
            accept = (u_acc < __expf(-static_cast<float>(dsoft) / eff_t));
          }
        }
        if (accept) {
          s_accept_move = 1;
          s_accept_dsoft = has_paws ? dstrict : dsoft;
          const int b1 = static_cast<int>(s_ones[s_sw_i1[best_tid]]);
          const int b0 = static_cast<int>(s_zeros[s_sw_i0[best_tid]]);
          s_x_new = x_u ^ (1u << b1) ^ (1u << b0);
          s_tabu_ring[s_meta.ring_pos & kTabuRingMask] =
              (static_cast<uint32_t>(u) << 16) | (static_cast<uint32_t>(b1) << 8) |
              static_cast<uint32_t>(b0);
          s_meta.ring_pos += 1u;
          const uint32_t new_tabu = step + s_meta.word_tenure;
          s_word_tabu_rel[u] = static_cast<uint16_t>(new_tabu - step0);
          d_word_tabus[base_m + u] = new_tabu;
        }
      }
      if (!s_accept_move) {
        s_meta.stall += 1u;
        if (s_meta.stall_limit > 0u && s_meta.stall >= s_meta.stall_limit) {
          s_meta.stall = 0u;
          s_meta.reheat_left = s_meta.reheat_steps;
        }
        if (it + 1 < n_steps) {
          s_meta.step += 1u;
          const uint64_t r64 = xorshift64s(s_meta.rng_state);
          s_step_seed = static_cast<uint32_t>(r64 ^ (r64 >> 32));
          if (s_meta.reheat_left > 0u) {
            const float frac =
                static_cast<float>(s_meta.reheat_left) /
                static_cast<float>(s_meta.reheat_steps > 0u ? s_meta.reheat_steps : 1u);
            s_cur_temp = s_meta.temp_base + (s_meta.temp_reheat - s_meta.temp_base) * frac;
            s_meta.reheat_left -= 1u;
          } else {
            s_cur_temp = s_meta.temp_base;
          }
          s_n0 = 0u; s_nm1 = 0u; s_n_conf = 0u; s_n1 = 0u; s_n_paws = 0u; s_n_extra = 0u; s_ex_ovf = 0u;
          s_save_best = 0; s_forbid_add = 0u; s_forbid_drop = 0u;
        }
      }
    }
    if (tid < 32) {
      s_dup_mask[tid] = 0u;
      s_fg_str[tid] = 0;
      s_fg_soft[tid] = 0;
    }
    __syncthreads();

    if (!s_accept_move) continue;

    // Step C: Exact incremental update (fast-path skips ~98% of non-conflicting words).
    const uint32_t x_new = s_x_new;
    int32_t loc_ds = 0, loc_ue = 0, loc_udeg = 0, loc_dcw = 0;

    for (int j = tid; j < m; j += BT) {
      if (j == u) continue;
      const uint32_t xj = s_code[j];
      const int o_old = __popc(x_u & xj);
      const int o_new = __popc(x_new & xj);
      if (o_old > max_ov || o_new > max_ov) {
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
    }

    int32_t tot_ds = 0, tot_ue = 0, tot_udeg = 0, tot_dcw = 0;
    block_sum4<kWarps>(loc_ds, loc_ue, loc_udeg, loc_dcw, s_red4, tot_ds, tot_ue, tot_udeg, tot_dcw);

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
        s_save_best = 0;
        s_meta.stall += 1u;
        if (s_meta.stall_limit > 0u && s_meta.stall >= s_meta.stall_limit) {
          s_meta.stall = 0u;
          s_meta.reheat_left = s_meta.reheat_steps;
        }
      }
      if (!s_stop_now && it + 1 < n_steps) {
        s_meta.step += 1u;
        const uint64_t r64 = xorshift64s(s_meta.rng_state);
        s_step_seed = static_cast<uint32_t>(r64 ^ (r64 >> 32));
        if (s_meta.reheat_left > 0u) {
          const float frac =
              static_cast<float>(s_meta.reheat_left) /
              static_cast<float>(s_meta.reheat_steps > 0u ? s_meta.reheat_steps : 1u);
          s_cur_temp = s_meta.temp_base + (s_meta.temp_reheat - s_meta.temp_base) * frac;
          s_meta.reheat_left -= 1u;
        } else {
          s_cur_temp = s_meta.temp_base;
        }
        s_n0 = 0u; s_nm1 = 0u; s_n_conf = 0u; s_n1 = 0u; s_n_paws = 0u; s_n_extra = 0u; s_ex_ovf = 0u;
        s_forbid_add = 0u; s_forbid_drop = 0u;
      }
    }
    __syncthreads();

    if (s_save_best) {
      for (int j = tid; j < m; j += BT) {
        d_best_codes[base_m + j] = s_code[j];
      }
      __syncthreads();
    }
  }

  // Write back persistent island state to global memory.
  for (int j = tid; j < m; j += BT) {
    d_codes[base_m + j] = s_code[j];
    d_conf_e[base_m + j] = s_conf_e[j];
    d_conf_deg[base_m + j] = s_conf_deg[j];
    d_word_wt[base_m + j] = s_word_wt[j];
  }
  if (tid < kTabuRingSize) {
    d_tabu_rings[static_cast<size_t>(isl) * kTabuRingSize + tid] = s_tabu_ring[tid];
  }
  if (tid == 0) {
    d_meta[isl] = s_meta;
  }
}

// Single-step verification kernel for M1 zero-trust parity of the exact bit-transposed
// 2nd-difference Step A + Step B math, duplicate-ban mask, and O(1) bitmask tabu lookup.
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
  constexpr int kWarps = kBBlock / 32;
  extern __shared__ unsigned char smem[];
  const int m_pad2 = (m + 1) & ~1;
  const int p_pad2 = (kPlaneCap + 1) & ~1;
  uint32_t* s_code = reinterpret_cast<uint32_t*>(smem);
  uint32_t* s_plane = s_code + m;
  uint16_t* s_idx0 = reinterpret_cast<uint16_t*>(s_plane + kPlaneCap * 32);
  uint16_t* s_idx_c = s_idx0 + m_pad2;
  int16_t* s_ex_wstr = reinterpret_cast<int16_t*>(s_idx_c + m_pad2);
  int16_t* s_ex_wsoft = s_ex_wstr + p_pad2;

  __shared__ int32_t s_pen_strict[34];
  __shared__ int32_t s_pen_soft[34];
  __shared__ uint8_t s_ones[32];
  __shared__ uint8_t s_zeros[32];
  __shared__ uint32_t s_dup_mask[32];
  __shared__ int32_t s_fg_str[32];
  __shared__ int32_t s_fg_soft[32];
  __shared__ uint32_t s_n0, s_nm1, s_n_conf, s_n1, s_n_extra, s_ex_ovf;
  __shared__ uint32_t s_forbid_add, s_forbid_drop, s_x_u;

  const int tid = threadIdx.x;
  const int lane = tid & 31;
  const int warp = tid >> 5;
  const uint32_t lower_mask = (1u << lane) - 1u;

  const bool has_margin = (margin_w > 0u);
  const bool pow2 = (strict_pow == 2u);
  const int pscale = has_margin ? 16 : 1;
  const int pmargin = static_cast<int>(margin_w);
  const int c0_wsoft = pscale - 2 * pmargin;

  if (tid < 34) {
    int o = tid;
    int ex = o - max_ov;
    int ps = (ex > 0) ? (pow2 ? (ex * ex) : ex) : 0;
    int psoft = ps * pscale;
    if (o == max_ov) psoft += pmargin;
    s_pen_strict[o] = ps;
    s_pen_soft[o] = psoft;
  }
  if (tid < 32) {
    s_dup_mask[tid] = 0u;
    s_fg_str[tid] = 0;
    s_fg_soft[tid] = 0;
  }
  for (int j = tid; j < m; j += kBBlock) {
    s_code[j] = d_code[j];
  }
  if (tid == 0) {
    s_n0 = 0u; s_nm1 = 0u; s_n_conf = 0u; s_n1 = 0u; s_n_extra = 0u; s_ex_ovf = 0u;
    s_forbid_add = 0u; s_forbid_drop = 0u;
    const uint32_t xu = d_code[u];
    s_x_u = xu;
    int io = 0, iz = 0;
    for (int bit = 0; bit < n; ++bit) {
      if ((xu >> bit) & 1u) s_ones[io++] = static_cast<uint8_t>(bit);
      else s_zeros[iz++] = static_cast<uint8_t>(bit);
    }
  }
  __syncthreads();

  const uint32_t x_u = s_x_u;
  const int m_round = (m + kBBlock - 1) & ~(kBBlock - 1);
  for (int j = tid; j < m_round; j += kBBlock) {
    const bool valid = (j < m && j != u);
    const uint32_t xj = valid ? s_code[j] : 0u;
    const int ov = valid ? __popc(x_u & xj) : -2;
    if (ov == w - 1) {
      atomicOr(&s_dup_mask[__ffs(x_u & ~xj) - 1], 1u << (__ffs(xj & ~x_u) - 1));
    }
    const bool is_b0 = (ov == max_ov);
    const uint32_t m0 = __ballot_sync(0xFFFFFFFFu, is_b0);
    if (m0 != 0u) {
      int base = 0;
      if (lane == 0) base = static_cast<int>(atomicAdd(&s_n0, static_cast<uint32_t>(__popc(m0))));
      base = __shfl_sync(0xFFFFFFFFu, base, 0);
      if (is_b0) s_idx0[base + __popc(m0 & lower_mask)] = static_cast<uint16_t>(j);
    }
    if (has_margin) {
      const bool is_m1 = (ov == max_ov - 1);
      const uint32_t mm1 = __ballot_sync(0xFFFFFFFFu, is_m1);
      if (mm1 != 0u) {
        int base = 0;
        if (lane == 0) base = static_cast<int>(atomicAdd(&s_nm1, static_cast<uint32_t>(__popc(mm1))));
        base = __shfl_sync(0xFFFFFFFFu, base, 0);
        if (is_m1) s_idx0[m - 1 - (base + __popc(mm1 & lower_mask))] = static_cast<uint16_t>(j);
      }
    }
    const bool is_gt = (ov > max_ov);
    const uint32_t mg = __ballot_sync(0xFFFFFFFFu, is_gt);
    if (mg != 0u) {
      int base = 0;
      if (lane == 0) base = static_cast<int>(atomicAdd(&s_n_conf, static_cast<uint32_t>(__popc(mg))));
      base = __shfl_sync(0xFFFFFFFFu, base, 0);
      if (is_gt) {
        s_idx_c[base + __popc(mg & lower_mask)] = static_cast<uint16_t>(j);
        if (has_margin && ov == max_ov + 1) atomicAdd(&s_n1, 1u);
      }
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

  const int n0 = static_cast<int>(s_n0);
  const int nm1 = static_cast<int>(s_nm1);
  const int n_conf = static_cast<int>(s_n_conf);
  const int c0 = (n0 + 31) >> 5;
  const int cm1 = has_margin ? ((nm1 + 31) >> 5) : 0;
  const int cc = pow2 ? ((n_conf + 31) >> 5) : 0;
  const int c1 = (has_margin && s_n1 > 0u) ? ((n_conf + 31) >> 5) : 0;
  const int tot_chunks = c0 + cm1 + cc + c1;
  const int ex_cap = (kPlaneCap > c0) ? (kPlaneCap - c0) : 0;
  if (c0 > kPlaneCap && tid == 0) s_ex_ovf = 1u;
  const bool lane_in_n = (lane < n);
  const bool lane_is_one = lane_in_n && (((x_u >> lane) & 1u) != 0u);

  auto emit_extra = [&](uint32_t word_masked, int16_t wstr, int16_t wsoft) -> uint32_t {
    const uint32_t col = warp_transpose32_xor(word_masked, lane);
    int slot = 0;
    if (lane == 0) {
      slot = static_cast<int>(atomicAdd(&s_n_extra, 1u));
      if (slot < ex_cap) {
        s_ex_wstr[slot] = wstr;
        s_ex_wsoft[slot] = wsoft;
      } else {
        s_ex_ovf = 1u;
      }
    }
    slot = __shfl_sync(0xFFFFFFFFu, slot, 0);
    if (slot < ex_cap) s_plane[(c0 + slot) * 32 + lane] = col;
    return col;
  };

  int32_t loc_fg_str = 0, loc_fg_soft = 0;
  for (int task = warp; task <= tot_chunks; task += kWarps) {
    if (task < c0) {
      const int idx = task * 32 + lane;
      const uint32_t word = (idx < n0) ? s_code[s_idx0[idx]] : 0u;
      const uint32_t col = warp_transpose32_xor(word, lane);
      if (task < kPlaneCap) s_plane[task * 32 + lane] = col;
      if (lane_in_n) {
        const int32_t cnt = __popc(col);
        if (lane_is_one) { if (has_margin) loc_fg_soft -= pmargin * cnt; }
        else { loc_fg_str += cnt; loc_fg_soft += (pscale - pmargin) * cnt; }
      }
    } else if (task < c0 + cm1) {
      const int idx = (task - c0) * 32 + lane;
      const uint32_t word = (idx < nm1) ? s_code[s_idx0[m - 1 - idx]] : 0u;
      const uint32_t col = emit_extra(word, 0, static_cast<int16_t>(pmargin));
      if (lane_in_n && !lane_is_one) loc_fg_soft += pmargin * __popc(col);
    } else if (task < c0 + cm1 + cc) {
      const int idx = (task - c0 - cm1) * 32 + lane;
      const uint32_t word = (idx < n_conf) ? s_code[s_idx_c[idx]] : 0u;
      emit_extra(word, 2, static_cast<int16_t>(2 * pscale));
    } else if (task < tot_chunks) {
      const int idx = (task - c0 - cm1 - cc) * 32 + lane;
      const uint32_t raw_w = (idx < n_conf) ? s_code[s_idx_c[idx]] : 0u;
      const uint32_t word = (idx < n_conf && __popc(x_u & raw_w) == max_ov + 1) ? raw_w : 0u;
      emit_extra(word, 0, static_cast<int16_t>(pmargin));
    } else if (lane_in_n) {
      for (int k = 0; k < n_conf; ++k) {
        const uint32_t xj = s_code[s_idx_c[k]];
        if ((xj >> lane) & 1u) {
          const int ov = __popc(x_u & xj);
          loc_fg_str += lane_is_one ? (s_pen_strict[ov - 1] - s_pen_strict[ov])
                                    : (s_pen_strict[ov + 1] - s_pen_strict[ov]);
          loc_fg_soft += lane_is_one ? (s_pen_soft[ov - 1] - s_pen_soft[ov])
                                     : (s_pen_soft[ov + 1] - s_pen_soft[ov]);
        }
      }
    }
  }
  if (lane_in_n) {
    if (loc_fg_str != 0) atomicAdd(&s_fg_str[lane], loc_fg_str);
    if (loc_fg_soft != 0) atomicAdd(&s_fg_soft[lane], loc_fg_soft);
  }
  __syncthreads();

  const int n_zeros = n - w;
  const int n_swaps = w * n_zeros;
  const int n_extra = static_cast<int>(s_n_extra);
  const bool ex_ovf = (s_ex_ovf != 0u);
  if (tid < n_swaps) {
    const int b1 = static_cast<int>(s_ones[tid / n_zeros]);
    const int b0 = static_cast<int>(s_zeros[tid % n_zeros]);
    const bool dup = ((s_dup_mask[b1] >> b0) & 1u) != 0u;
    int32_t h_str = 0, h_soft = 0;
    if (!ex_ovf) {
      const uint32_t* p1 = s_plane + b1;
      const uint32_t* p0 = s_plane + b0;
      int32_t h0 = 0;
      for (int c = 0; c < c0; ++c) h0 += __popc(p1[c * 32] & p0[c * 32]);
      h_str = h0;
      h_soft = c0_wsoft * h0;
      for (int e = 0; e < n_extra; ++e) {
        const int32_t he = __popc(p1[(c0 + e) * 32] & p0[(c0 + e) * 32]);
        h_str += static_cast<int32_t>(s_ex_wstr[e]) * he;
        h_soft += static_cast<int32_t>(s_ex_wsoft[e]) * he;
      }
    } else {
      modeb_eval_extra_overflow(b1, b0, m, max_ov, x_u, n0, nm1, n_conf, 0,
                                has_margin, false, pow2, pscale, pmargin, c0_wsoft,
                                s_code, s_idx0, s_idx_c, nullptr, h_str, h_soft);
    }
    out_dsoft[tid] = s_fg_soft[b1] + s_fg_soft[b0] - h_soft;
    out_dstrict[tid] = s_fg_str[b1] + s_fg_str[b0] - h_str;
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
  int block_threads;  // 128 or 256 (default 256; auto sets 128 for M <= 1024)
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
  const size_t smem_bytes = modeb_smem_bytes(m);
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
  int rem = n_steps;
  bool launched = false;
  while (rem > 0 || !launched) {
    const int chunk = (rem > kMaxChunkSteps) ? kMaxChunkSteps : rem;
    if (b128) {
      cwc_mode_b_kernel<128><<<h->n_islands, 128, smem_bytes, h->stream>>>(
          h->n, h->w, h->max_ov, m, chunk,
          h->d_codes, h->d_best_codes, h->d_conf_e, h->d_conf_deg,
          h->d_tabu_rings, h->d_word_tabus, h->d_meta, h->d_any_zero, h->d_word_wt);
    } else {
      cwc_mode_b_kernel<256><<<h->n_islands, 256, smem_bytes, h->stream>>>(
          h->n, h->w, h->max_ov, m, chunk,
          h->d_codes, h->d_best_codes, h->d_conf_e, h->d_conf_deg,
          h->d_tabu_rings, h->d_word_tabus, h->d_meta, h->d_any_zero, h->d_word_wt);
    }
    CK_B(cudaGetLastError());
    rem -= chunk;
    launched = true;
  }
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

  const int m_pad2 = (m + 1) & ~1;
  const int p_pad2 = (kPlaneCap + 1) & ~1;
  const size_t smem_bytes =
      static_cast<size_t>(m) * sizeof(uint32_t) +
      static_cast<size_t>(kPlaneCap) * 32u * sizeof(uint32_t) +
      static_cast<size_t>(m_pad2) * 2u * sizeof(uint16_t) +
      static_cast<size_t>(p_pad2) * 2u * sizeof(int16_t) + 64u;
  if (smem_bytes > 48u * 1024u) {
    CK_B(cudaFuncSetAttribute(cwc_mode_b_eval_step_b_kernel,
                              cudaFuncAttributeMaxDynamicSharedMemorySize,
                              static_cast<int>(smem_bytes)));
  }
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
