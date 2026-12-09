// CUDA 16+16 Hypergeometric kill_score Exhaustive Scanner & Low-Conflict Reservoir Builder
// for binary constant-weight codes A(n, d, w) with 16 <= n <= 32.
//
// Partitioning:
//   Lower 16 bits (x_lo) come from a 128 KiB L2-resident table grouped by popcount w_lo in 0..16.
//   Upper (n - 16) bits (x_hi) form tiles launched in descending |lo_slice| order (LPT).
//   Per tile, codewords are bucketed in shared memory by descending exact hypergeometric
//   rejection probability via __constant__ d_kill_bin[w_lo][popc(c_lo)][r].

#include <cstdint>
#include <cstdio>
#include <cstring>
#include <cuda_runtime.h>

namespace {

constexpr int kBlockSize = 256;
constexpr int kBins = 16;
constexpr int kMaxResK = 16;

// d_kill_bin[w_lo][cl][r]: 0..15 descending kill probability, 255 = impossible to conflict.
__constant__ uint8_t d_kill_bin[17][17][17];

thread_local char g_err[512];

#define CK(x)                                                                          \
  do {                                                                                 \
    cudaError_t e_ = (x);                                                              \
    if (e_ != cudaSuccess) {                                                           \
      snprintf(g_err, sizeof g_err, "%s:%d %s: %s", __FILE__, __LINE__, #x,            \
               cudaGetErrorString(e_));                                                \
      return 1;                                                                        \
    }                                                                                  \
  } while (0)

// Mode A: Single-hole exhaustive conflict-free candidate extractor.
// Dynamic shared memory layout (16-byte aligned base):
//   uint32_t s_packed[code_len]
//   uint32_t s_active[code_len]
//   uint8_t  s_bin[code_len]
__global__ void __launch_bounds__(kBlockSize)
cwc_scan_kernel(const uint32_t* __restrict__ code, int code_len,
                const uint16_t* __restrict__ lo_words,
                const uint32_t* __restrict__ lo_offsets,
                const uint16_t* __restrict__ tiles, int n_tiles,
                int w, int max_ov,
                uint32_t* __restrict__ out_words, uint32_t out_cap,
                uint32_t* __restrict__ out_count) {
  extern __shared__ unsigned char smem[];
  uint32_t* s_packed = reinterpret_cast<uint32_t*>(smem);
  uint32_t* s_active = s_packed + code_len;
  uint8_t* s_bin = reinterpret_cast<uint8_t*>(s_active + code_len);

  __shared__ uint32_t s_counts[kBins];
  __shared__ uint32_t s_offsets[kBins];
  __shared__ uint32_t s_dead;
  __shared__ uint32_t s_total;

  const int tid = threadIdx.x;
  const int tile_idx = blockIdx.x;
  if (tile_idx >= n_tiles) return;

  const uint32_t x_hi = static_cast<uint32_t>(tiles[tile_idx]);
  const int w_hi = __popc(x_hi);
  const int w_lo = w - w_hi;
  if (w_lo < 0 || w_lo > 16) return;

  if (tid < kBins) s_counts[tid] = 0u;
  if (tid == 0) {
    s_dead = 0u;
    s_total = 0u;
  }
  __syncthreads();

  for (int j = tid; j < code_len; j += kBlockSize) {
    const uint32_t c = code[j];
    const uint32_t c_hi = c >> 16;
    const uint32_t c_lo = c & 0xFFFFu;
    const int oh = __popc(x_hi & c_hi);
    const int r = max_ov - oh;
    if (r < 0) {
      s_dead = 1u;
      s_bin[j] = 255u;
    } else {
      const int cl = __popc(c_lo);
      const uint8_t bin = (r <= 16) ? d_kill_bin[w_lo][cl][r] : 255u;
      s_bin[j] = bin;
      if (bin < kBins) {
        s_packed[j] = (static_cast<uint32_t>(r) << 16) | c_lo;
        atomicAdd(&s_counts[bin], 1u);
      }
    }
  }
  __syncthreads();

  if (s_dead != 0u) return;

  if (tid == 0) {
    uint32_t acc = 0u;
    for (int b = 0; b < kBins; ++b) {
      s_offsets[b] = acc;
      acc += s_counts[b];
    }
    s_total = acc;
  }
  __syncthreads();

  for (int j = tid; j < code_len; j += kBlockSize) {
    const uint8_t bin = s_bin[j];
    if (bin < kBins) {
      const uint32_t pos = atomicAdd(&s_offsets[bin], 1u);
      s_active[pos] = s_packed[j];
    }
  }
  __syncthreads();

  const int n_active = static_cast<int>(s_total);
  const uint32_t lo_start = lo_offsets[w_lo];
  const uint32_t lo_end = lo_offsets[w_lo + 1];
  const uint32_t hi_shifted = x_hi << 16;

  for (uint32_t idx = lo_start + tid; idx < lo_end; idx += kBlockSize) {
    const uint32_t x_lo = static_cast<uint32_t>(lo_words[idx]);
    bool ok = true;
    int k = 0;
    for (; k + 3 < n_active; k += 4) {
      const uint32_t p0 = s_active[k];
      const uint32_t p1 = s_active[k + 1];
      const uint32_t p2 = s_active[k + 2];
      const uint32_t p3 = s_active[k + 3];
      const bool bad =
          (__popc(x_lo & (p0 & 0xFFFFu)) > static_cast<int>(p0 >> 16)) |
          (__popc(x_lo & (p1 & 0xFFFFu)) > static_cast<int>(p1 >> 16)) |
          (__popc(x_lo & (p2 & 0xFFFFu)) > static_cast<int>(p2 >> 16)) |
          (__popc(x_lo & (p3 & 0xFFFFu)) > static_cast<int>(p3 >> 16));
      if (bad) {
        ok = false;
        break;
      }
    }
    if (ok) {
      for (; k < n_active; ++k) {
        const uint32_t p0 = s_active[k];
        if (__popc(x_lo & (p0 & 0xFFFFu)) > static_cast<int>(p0 >> 16)) {
          ok = false;
          break;
        }
      }
    }
    if (ok) {
      const uint32_t slot = atomicAdd(out_count, 1u);
      if (slot < out_cap) {
        out_words[slot] = hi_shifted | x_lo;
      }
    }
  }
}

// Mode A batched (A1): exhaustive conflict-free candidate extraction for up to 32 "holes" of one
// base code in a single pass. Hole h is the sub-code {code[j] : bit h of pres[j] is set}; the
// candidate set of hole h is exactly what cwc_scan_kernel returns for that sub-code.
//   - A codeword killing the whole tile through its upper bits (r < 0) kills the tile only for the
//     holes that contain it (s_dead is a hole mask).
//   - Kill bins 0..15 hold codewords present in every hole (their conflict ends the candidate),
//     bins 16..31 hold the remaining codewords; the scan order only affects speed, not the result.
//   - A candidate keeps `alive` = holes it is still conflict-free in; it exits once alive == 0.
//   - Output: (word, alive-hole mask) pairs; *out_count is the exact total (may exceed out_cap).
// Dynamic shared memory layout:
//   uint32_t s_packed[code_len]
//   uint32_t s_active[code_len]
//   uint32_t s_apres[code_len]
//   uint8_t  s_bin[code_len]
constexpr int kBatchBins = 2 * kBins;

__global__ void __launch_bounds__(kBlockSize)
cwc_scan_batch_kernel(const uint32_t* __restrict__ code, const uint32_t* __restrict__ pres,
                      int code_len, uint32_t full_mask,
                      const uint16_t* __restrict__ lo_words,
                      const uint32_t* __restrict__ lo_offsets,
                      const uint16_t* __restrict__ tiles, int n_tiles,
                      int w, int max_ov,
                      uint32_t* __restrict__ out_words, uint32_t* __restrict__ out_mask,
                      uint32_t out_cap, uint32_t* __restrict__ out_count) {
  extern __shared__ unsigned char smem[];
  uint32_t* s_packed = reinterpret_cast<uint32_t*>(smem);
  uint32_t* s_active = s_packed + code_len;
  uint32_t* s_apres = s_active + code_len;
  uint8_t* s_bin = reinterpret_cast<uint8_t*>(s_apres + code_len);

  __shared__ uint32_t s_counts[kBatchBins];
  __shared__ uint32_t s_offsets[kBatchBins];
  __shared__ uint32_t s_dead;
  __shared__ uint32_t s_total;

  const int tid = threadIdx.x;
  const int tile_idx = blockIdx.x;
  if (tile_idx >= n_tiles) return;

  const uint32_t x_hi = static_cast<uint32_t>(tiles[tile_idx]);
  const int w_hi = __popc(x_hi);
  const int w_lo = w - w_hi;
  if (w_lo < 0 || w_lo > 16) return;

  if (tid < kBatchBins) s_counts[tid] = 0u;
  if (tid == 0) {
    s_dead = 0u;
    s_total = 0u;
  }
  __syncthreads();

  for (int j = tid; j < code_len; j += kBlockSize) {
    const uint32_t c = code[j];
    const uint32_t pm = pres[j] & full_mask;
    const uint32_t c_lo = c & 0xFFFFu;
    const int r = max_ov - __popc(x_hi & (c >> 16));
    if (pm == 0u) {
      s_bin[j] = 255u;  // absent from every hole
    } else if (r < 0) {
      atomicOr(&s_dead, pm);
      s_bin[j] = 255u;
    } else {
      const uint8_t b0 = (r <= 16) ? d_kill_bin[w_lo][__popc(c_lo)][r] : 255u;
      const uint8_t bin =
          (b0 < kBins) ? static_cast<uint8_t>(pm == full_mask ? b0 : b0 + kBins) : 255u;
      s_bin[j] = bin;
      if (bin < kBatchBins) {
        s_packed[j] = (static_cast<uint32_t>(r) << 16) | c_lo;
        atomicAdd(&s_counts[bin], 1u);
      }
    }
  }
  __syncthreads();

  const uint32_t alive0 = full_mask & ~s_dead;
  if (alive0 == 0u) return;

  if (tid == 0) {
    uint32_t acc = 0u;
    for (int b = 0; b < kBatchBins; ++b) {
      s_offsets[b] = acc;
      acc += s_counts[b];
    }
    s_total = acc;
  }
  __syncthreads();

  for (int j = tid; j < code_len; j += kBlockSize) {
    const uint8_t bin = s_bin[j];
    if (bin < kBatchBins) {
      const uint32_t pos = atomicAdd(&s_offsets[bin], 1u);
      s_active[pos] = s_packed[j];
      s_apres[pos] = pres[j] & full_mask;
    }
  }
  __syncthreads();

  const int n_active = static_cast<int>(s_total);
  const uint32_t lo_end = lo_offsets[w_lo + 1];
  const uint32_t hi_shifted = x_hi << 16;

  for (uint32_t idx = lo_offsets[w_lo] + tid; idx < lo_end; idx += kBlockSize) {
    const uint32_t x_lo = static_cast<uint32_t>(lo_words[idx]);
    uint32_t alive = alive0;
    for (int k = 0; k < n_active; ++k) {
      const uint32_t p0 = s_active[k];
      if (__popc(x_lo & (p0 & 0xFFFFu)) > static_cast<int>(p0 >> 16)) {
        alive &= ~s_apres[k];
        if (alive == 0u) break;
      }
    }
    if (alive != 0u) {
      const uint32_t slot = atomicAdd(out_count, 1u);
      if (slot < out_cap) {
        out_words[slot] = hi_shifted | x_lo;
        out_mask[slot] = alive;
      }
    }
  }
}

// Mode A2: Low-Conflict Reservoir Builder R_{<=K}(C).
// Extracts every universe word with <= max_k conflicts against `code`, together with
// the exact list of conflicting codeword indices (0..code_len-1).
// Dynamic shared memory layout:
//   uint32_t s_packed[code_len]
//   uint32_t s_active_pr[code_len]
//   uint16_t s_active_idx[code_len]
//   uint8_t  s_bin[code_len]
__global__ void __launch_bounds__(kBlockSize)
cwc_reservoir_kernel(const uint32_t* __restrict__ code, int code_len,
                     const uint16_t* __restrict__ lo_words,
                     const uint32_t* __restrict__ lo_offsets,
                     const uint16_t* __restrict__ tiles, int n_tiles,
                     int w, int max_ov, int max_k,
                     uint32_t* __restrict__ out_words,
                     uint8_t* __restrict__ out_nconf,
                     uint16_t* __restrict__ out_cidx,
                     uint32_t out_cap,
                     uint32_t* __restrict__ out_count) {
  extern __shared__ unsigned char smem[];
  uint32_t* s_packed = reinterpret_cast<uint32_t*>(smem);
  uint32_t* s_active_pr = s_packed + code_len;
  uint16_t* s_active_idx = reinterpret_cast<uint16_t*>(s_active_pr + code_len);
  uint8_t* s_bin = reinterpret_cast<uint8_t*>(s_active_idx + code_len);

  __shared__ uint32_t s_counts[kBins];
  __shared__ uint32_t s_offsets[kBins];
  __shared__ uint32_t s_base_confs;
  __shared__ uint16_t s_base_idx[kMaxResK];
  __shared__ uint32_t s_total;

  const int tid = threadIdx.x;
  const int tile_idx = blockIdx.x;
  if (tile_idx >= n_tiles) return;

  const uint32_t x_hi = static_cast<uint32_t>(tiles[tile_idx]);
  const int w_hi = __popc(x_hi);
  const int w_lo = w - w_hi;
  if (w_lo < 0 || w_lo > 16) return;

  if (tid < kBins) s_counts[tid] = 0u;
  if (tid == 0) {
    s_base_confs = 0u;
    s_total = 0u;
  }
  __syncthreads();

  for (int j = tid; j < code_len; j += kBlockSize) {
    const uint32_t c = code[j];
    const uint32_t c_hi = c >> 16;
    const uint32_t c_lo = c & 0xFFFFu;
    const int oh = __popc(x_hi & c_hi);
    const int r = max_ov - oh;
    if (r < 0) {
      s_bin[j] = 255u;
      const uint32_t bpos = atomicAdd(&s_base_confs, 1u);
      if (bpos < static_cast<uint32_t>(max_k)) {
        s_base_idx[bpos] = static_cast<uint16_t>(j);
      }
    } else {
      const int cl = __popc(c_lo);
      const uint8_t bin = (r <= 16) ? d_kill_bin[w_lo][cl][r] : 255u;
      s_bin[j] = bin;
      if (bin < kBins) {
        s_packed[j] = (static_cast<uint32_t>(r) << 16) | c_lo;
        atomicAdd(&s_counts[bin], 1u);
      }
    }
  }
  __syncthreads();

  const int base_confs = static_cast<int>(s_base_confs);
  if (base_confs > max_k) return;

  if (tid == 0) {
    uint32_t acc = 0u;
    for (int b = 0; b < kBins; ++b) {
      s_offsets[b] = acc;
      acc += s_counts[b];
    }
    s_total = acc;
  }
  __syncthreads();

  for (int j = tid; j < code_len; j += kBlockSize) {
    const uint8_t bin = s_bin[j];
    if (bin < kBins) {
      const uint32_t pos = atomicAdd(&s_offsets[bin], 1u);
      s_active_pr[pos] = s_packed[j];
      s_active_idx[pos] = static_cast<uint16_t>(j);
    }
  }
  __syncthreads();

  const int n_active = static_cast<int>(s_total);
  const int rem_k = max_k - base_confs;
  const uint32_t lo_start = lo_offsets[w_lo];
  const uint32_t lo_end = lo_offsets[w_lo + 1];
  const uint32_t hi_shifted = x_hi << 16;

  for (uint32_t idx = lo_start + tid; idx < lo_end; idx += kBlockSize) {
    const uint32_t x_lo = static_cast<uint32_t>(lo_words[idx]);
    uint16_t local_idx[kMaxResK];
    int nc = 0;
    bool ok = true;
    for (int k = 0; k < n_active; ++k) {
      const uint32_t p0 = s_active_pr[k];
      if (__popc(x_lo & (p0 & 0xFFFFu)) > static_cast<int>(p0 >> 16)) {
        if (nc >= rem_k) {
          ok = false;
          break;
        }
        local_idx[nc++] = s_active_idx[k];
      }
    }
    if (ok) {
      const uint32_t slot = atomicAdd(out_count, 1u);
      if (slot < out_cap) {
        const int tot = base_confs + nc;
        out_words[slot] = hi_shifted | x_lo;
        out_nconf[slot] = static_cast<uint8_t>(tot);
        uint16_t* dst = out_cidx + static_cast<size_t>(slot) * static_cast<size_t>(max_k);
        for (int i = 0; i < base_confs; ++i) dst[i] = s_base_idx[i];
        for (int i = 0; i < nc; ++i) dst[base_confs + i] = local_idx[i];
      }
    }
  }
}

// Mode A3: Exact Low-Energy Cavity Scanner.
// Extracts every universe word x NOT in `code` whose total strict conflict energy
//   E(x, C) = sum_{c in code} max(0, popc(x & c) - max_ov) <= max_e.
// Dynamic shared memory layout:
//   uint32_t s_packed[code_len]
//   uint32_t s_active[code_len]
//   uint8_t  s_bin[code_len]
__global__ void __launch_bounds__(kBlockSize)
cwc_cavity_scan_kernel(const uint32_t* __restrict__ code, int code_len,
                       const uint16_t* __restrict__ lo_words,
                       const uint32_t* __restrict__ lo_offsets,
                       const uint16_t* __restrict__ tiles, int n_tiles,
                       int w, int max_ov, int max_e,
                       uint32_t* __restrict__ out_words,
                       uint16_t* __restrict__ out_e,
                       uint32_t out_cap,
                       uint32_t* __restrict__ out_count) {
  extern __shared__ unsigned char smem[];
  uint32_t* s_packed = reinterpret_cast<uint32_t*>(smem);
  uint32_t* s_active = s_packed + code_len;
  uint8_t* s_bin = reinterpret_cast<uint8_t*>(s_active + code_len);

  __shared__ uint32_t s_counts[kBins];
  __shared__ uint32_t s_offsets[kBins];
  __shared__ uint32_t s_base_min_e;
  __shared__ uint32_t s_total;

  const int tid = threadIdx.x;
  const int tile_idx = blockIdx.x;
  if (tile_idx >= n_tiles) return;

  const uint32_t x_hi = static_cast<uint32_t>(tiles[tile_idx]);
  const int w_hi = __popc(x_hi);
  const int w_lo = w - w_hi;
  if (w_lo < 0 || w_lo > 16) return;

  if (tid < kBins) s_counts[tid] = 0u;
  if (tid == 0) {
    s_base_min_e = 0u;
    s_total = 0u;
  }
  __syncthreads();

  for (int j = tid; j < code_len; j += kBlockSize) {
    const uint32_t c = code[j];
    const uint32_t c_hi = c >> 16;
    const uint32_t c_lo = c & 0xFFFFu;
    const int oh = __popc(x_hi & c_hi);
    const int r = max_ov - oh;
    const uint32_t same_hi_flag = (c_hi == x_hi) ? (1u << 24) : 0u;
    if (r < 0) {
      atomicAdd(&s_base_min_e, static_cast<uint32_t>(-r));
      s_bin[j] = 0u;
      s_packed[j] = same_hi_flag | (static_cast<uint32_t>(r + 32) << 16) | c_lo;
      atomicAdd(&s_counts[0], 1u);
    } else {
      const int cl = __popc(c_lo);
      const uint8_t bin = (r <= 16) ? d_kill_bin[w_lo][cl][r] : 255u;
      s_bin[j] = bin;
      if (bin < kBins) {
        s_packed[j] = same_hi_flag | (static_cast<uint32_t>(r + 32) << 16) | c_lo;
        atomicAdd(&s_counts[bin], 1u);
      }
    }
  }
  __syncthreads();

  if (static_cast<int>(s_base_min_e) > max_e) return;

  if (tid == 0) {
    uint32_t acc = 0u;
    for (int b = 0; b < kBins; ++b) {
      s_offsets[b] = acc;
      acc += s_counts[b];
    }
    s_total = acc;
  }
  __syncthreads();

  for (int j = tid; j < code_len; j += kBlockSize) {
    const uint8_t bin = s_bin[j];
    if (bin < kBins) {
      const uint32_t pos = atomicAdd(&s_offsets[bin], 1u);
      s_active[pos] = s_packed[j];
    }
  }
  __syncthreads();

  const int n_active = static_cast<int>(s_total);
  const uint32_t lo_start = lo_offsets[w_lo];
  const uint32_t lo_end = lo_offsets[w_lo + 1];
  const uint32_t hi_shifted = x_hi << 16;

  for (uint32_t idx = lo_start + tid; idx < lo_end; idx += kBlockSize) {
    const uint32_t x_lo = static_cast<uint32_t>(lo_words[idx]);
    int e = 0;
    bool ok = true;
    for (int k = 0; k < n_active; ++k) {
      const uint32_t p0 = s_active[k];
      const uint32_t c_lo = p0 & 0xFFFFu;
      if ((p0 & (1u << 24)) && x_lo == c_lo) {
        ok = false;
        break;
      }
      const int r = static_cast<int>((p0 >> 16) & 0xFFu) - 32;
      const int diff = __popc(x_lo & c_lo) - r;
      if (diff > 0) {
        e += diff;
        if (e > max_e) {
          ok = false;
          break;
        }
      }
    }
    if (ok) {
      const uint32_t slot = atomicAdd(out_count, 1u);
      if (slot < out_cap) {
        out_words[slot] = hi_shifted | x_lo;
        out_e[slot] = static_cast<uint16_t>(e);
      }
    }
  }
}

struct CwcGpuHandle {
  int n, w, max_ov;
  uint16_t* d_lo_words;
  uint32_t* d_lo_offsets;
  uint16_t* d_tiles;
  int n_tiles;
  uint16_t* d_custom_tiles;
  int custom_tiles_cap;
  uint32_t* d_code;
  int code_cap;
  // Scan output buffers
  uint32_t* d_out_words;
  uint32_t* d_out_count;
  uint32_t out_cap;
  // Reservoir output buffers (allocated lazily)
  uint32_t* d_res_words;
  uint8_t* d_res_nconf;
  uint16_t* d_res_cidx;
  uint32_t res_cap;
  int res_max_k;
  // Cavity scan output buffers (allocated lazily)
  uint32_t* d_cav_words;
  uint16_t* d_cav_e;
  uint32_t cav_cap;
  // Batched scan (A1) buffers (allocated lazily)
  uint32_t* d_pres;
  int pres_cap;
  uint32_t* d_bat_words;
  uint32_t* d_bat_mask;
  uint32_t bat_cap;
  cudaEvent_t ev_start, ev_stop;
};

int ensure_code_cap(CwcGpuHandle* h, int need) {
  if (need <= h->code_cap) return 0;
  if (h->d_code) cudaFree(h->d_code);
  int cap = need < 1024 ? 1024 : need * 2;
  CK(cudaMalloc(&h->d_code, static_cast<size_t>(cap) * sizeof(uint32_t)));
  h->code_cap = cap;
  return 0;
}

}  // namespace

extern "C" {

const char* cwc_last_error() { return g_err; }

int cwc_gpu_create(int n, int w, int max_ov,
                   const uint8_t* kill_bin_flat,
                   const uint16_t* lo_words,
                   const uint32_t* lo_offsets,
                   const uint16_t* tiles, int n_tiles,
                   uint32_t scan_out_cap,
                   void** out_handle) {
  cudaSetDeviceFlags(cudaDeviceScheduleBlockingSync);
  cudaGetLastError();

  CK(cudaMemcpyToSymbol(d_kill_bin, kill_bin_flat, 17 * 17 * 17 * sizeof(uint8_t)));

  CwcGpuHandle* h = new CwcGpuHandle{};
  h->n = n;
  h->w = w;
  h->max_ov = max_ov;
  h->n_tiles = n_tiles;
  h->out_cap = scan_out_cap;

  CK(cudaMalloc(&h->d_lo_words, 65536 * sizeof(uint16_t)));
  CK(cudaMemcpy(h->d_lo_words, lo_words, 65536 * sizeof(uint16_t), cudaMemcpyHostToDevice));
  CK(cudaMalloc(&h->d_lo_offsets, 18 * sizeof(uint32_t)));
  CK(cudaMemcpy(h->d_lo_offsets, lo_offsets, 18 * sizeof(uint32_t), cudaMemcpyHostToDevice));
  CK(cudaMalloc(&h->d_tiles, static_cast<size_t>(n_tiles) * sizeof(uint16_t)));
  CK(cudaMemcpy(h->d_tiles, tiles, static_cast<size_t>(n_tiles) * sizeof(uint16_t), cudaMemcpyHostToDevice));

  CK(cudaMalloc(&h->d_out_words, static_cast<size_t>(scan_out_cap) * sizeof(uint32_t)));
  CK(cudaMalloc(&h->d_out_count, sizeof(uint32_t)));
  if (ensure_code_cap(h, 1024) != 0) return 1;

  CK(cudaEventCreate(&h->ev_start));
  CK(cudaEventCreateWithFlags(&h->ev_stop, cudaEventBlockingSync));
  *out_handle = h;
  return 0;
}

int cwc_gpu_ensure_scan_cap(void* handle, uint32_t new_cap) {
  CwcGpuHandle* h = static_cast<CwcGpuHandle*>(handle);
  if (new_cap <= h->out_cap) return 0;
  // L5: Allocate new buffer BEFORE freeing old buffer so failure leaves handle valid.
  uint32_t* new_buf = nullptr;
  CK(cudaMalloc(&new_buf, static_cast<size_t>(new_cap) * sizeof(uint32_t)));
  if (h->d_out_words) cudaFree(h->d_out_words);
  h->d_out_words = new_buf;
  h->out_cap = new_cap;
  return 0;
}

int cwc_gpu_scan(void* handle,
                 const uint32_t* code, int code_len,
                 const uint16_t* custom_tiles, int n_custom_tiles,
                 uint32_t* host_out_words, uint32_t host_out_cap,
                 uint32_t* total_found, float* kernel_ms) {
  CwcGpuHandle* h = static_cast<CwcGpuHandle*>(handle);
  if (ensure_code_cap(h, code_len) != 0) return 1;
  if (code_len > 0) {
    CK(cudaMemcpy(h->d_code, code, static_cast<size_t>(code_len) * sizeof(uint32_t), cudaMemcpyHostToDevice));
  }

  const uint16_t* d_t = h->d_tiles;
  int nt = h->n_tiles;
  if (custom_tiles != nullptr && n_custom_tiles > 0) {
    if (n_custom_tiles > h->custom_tiles_cap) {
      uint16_t* new_tiles = nullptr;
      CK(cudaMalloc(&new_tiles, static_cast<size_t>(n_custom_tiles) * sizeof(uint16_t)));
      if (h->d_custom_tiles) cudaFree(h->d_custom_tiles);
      h->d_custom_tiles = new_tiles;
      h->custom_tiles_cap = n_custom_tiles;
    }
    CK(cudaMemcpy(h->d_custom_tiles, custom_tiles,
                  static_cast<size_t>(n_custom_tiles) * sizeof(uint16_t), cudaMemcpyHostToDevice));
    d_t = h->d_custom_tiles;
    nt = n_custom_tiles;
  }

  CK(cudaMemset(h->d_out_count, 0, sizeof(uint32_t)));
  const size_t smem_bytes =
      static_cast<size_t>(code_len) * (sizeof(uint32_t) * 2 + sizeof(uint8_t)) + 64;
  if (smem_bytes > 48u * 1024u) {
    CK(cudaFuncSetAttribute(cwc_scan_kernel, cudaFuncAttributeMaxDynamicSharedMemorySize,
                            static_cast<int>(smem_bytes)));
  }
  const uint32_t eff_cap = host_out_cap < h->out_cap ? host_out_cap : h->out_cap;

  CK(cudaEventRecord(h->ev_start));
  cwc_scan_kernel<<<nt, kBlockSize, smem_bytes>>>(
      h->d_code, code_len, h->d_lo_words, h->d_lo_offsets,
      d_t, nt, h->w, h->max_ov,
      h->d_out_words, eff_cap, h->d_out_count);
  CK(cudaGetLastError());
  CK(cudaEventRecord(h->ev_stop));
  CK(cudaEventSynchronize(h->ev_stop));
  CK(cudaEventElapsedTime(kernel_ms, h->ev_start, h->ev_stop));

  uint32_t found = 0;
  CK(cudaMemcpy(&found, h->d_out_count, sizeof(uint32_t), cudaMemcpyDeviceToHost));
  const uint32_t to_copy = found < eff_cap ? found : eff_cap;
  if (to_copy > 0) {
    CK(cudaMemcpy(host_out_words, h->d_out_words,
                  static_cast<size_t>(to_copy) * sizeof(uint32_t), cudaMemcpyDeviceToHost));
  }
  *total_found = found;
  return 0;
}

// A1: batched multi-hole scan. `pres[j]` bit h = codeword j is present in hole h (n_holes <= 32).
// Writes min(total, host_out_cap) (word, hole-mask) pairs; *total_found is the exact pair count, so
// the caller detects overflow as *total_found > host_out_cap (never silently truncated).
int cwc_gpu_scan_batch(void* handle,
                       const uint32_t* code, const uint32_t* pres, int code_len, int n_holes,
                       uint32_t* host_out_words, uint32_t* host_out_mask, uint32_t host_out_cap,
                       uint32_t* total_found, float* kernel_ms) {
  CwcGpuHandle* h = static_cast<CwcGpuHandle*>(handle);
  if (n_holes < 1 || n_holes > 32) {
    snprintf(g_err, sizeof g_err, "cwc_gpu_scan_batch: n_holes=%d out of range 1..=32", n_holes);
    return 1;
  }
  if (host_out_cap == 0u) {
    snprintf(g_err, sizeof g_err, "cwc_gpu_scan_batch: host_out_cap must be > 0");
    return 1;
  }
  if (ensure_code_cap(h, code_len) != 0) return 1;
  if (code_len > h->pres_cap) {
    const int cap = code_len < 1024 ? 1024 : code_len * 2;
    uint32_t* nb = nullptr;
    CK(cudaMalloc(&nb, static_cast<size_t>(cap) * sizeof(uint32_t)));
    if (h->d_pres) cudaFree(h->d_pres);
    h->d_pres = nb;
    h->pres_cap = cap;
  }
  if (host_out_cap > h->bat_cap) {
    uint32_t* nw = nullptr;
    uint32_t* nm = nullptr;
    CK(cudaMalloc(&nw, static_cast<size_t>(host_out_cap) * sizeof(uint32_t)));
    if (cudaMalloc(&nm, static_cast<size_t>(host_out_cap) * sizeof(uint32_t)) != cudaSuccess) {
      cudaFree(nw);
      snprintf(g_err, sizeof g_err, "cwc_gpu_scan_batch: cudaMalloc of %u mask slots failed",
               host_out_cap);
      return 1;
    }
    if (h->d_bat_words) cudaFree(h->d_bat_words);
    if (h->d_bat_mask) cudaFree(h->d_bat_mask);
    h->d_bat_words = nw;
    h->d_bat_mask = nm;
    h->bat_cap = host_out_cap;
  }
  if (code_len > 0) {
    CK(cudaMemcpy(h->d_code, code, static_cast<size_t>(code_len) * sizeof(uint32_t), cudaMemcpyHostToDevice));
    CK(cudaMemcpy(h->d_pres, pres, static_cast<size_t>(code_len) * sizeof(uint32_t), cudaMemcpyHostToDevice));
  }
  const uint32_t full_mask = (n_holes == 32) ? 0xFFFFFFFFu : ((1u << n_holes) - 1u);

  CK(cudaMemset(h->d_out_count, 0, sizeof(uint32_t)));
  const size_t smem_bytes =
      static_cast<size_t>(code_len) * (sizeof(uint32_t) * 3 + sizeof(uint8_t)) + 64;
  if (smem_bytes > 48u * 1024u) {
    CK(cudaFuncSetAttribute(cwc_scan_batch_kernel, cudaFuncAttributeMaxDynamicSharedMemorySize,
                            static_cast<int>(smem_bytes)));
  }

  CK(cudaEventRecord(h->ev_start));
  cwc_scan_batch_kernel<<<h->n_tiles, kBlockSize, smem_bytes>>>(
      h->d_code, h->d_pres, code_len, full_mask, h->d_lo_words, h->d_lo_offsets,
      h->d_tiles, h->n_tiles, h->w, h->max_ov,
      h->d_bat_words, h->d_bat_mask, host_out_cap, h->d_out_count);
  CK(cudaGetLastError());
  CK(cudaEventRecord(h->ev_stop));
  CK(cudaEventSynchronize(h->ev_stop));
  CK(cudaEventElapsedTime(kernel_ms, h->ev_start, h->ev_stop));

  uint32_t found = 0;
  CK(cudaMemcpy(&found, h->d_out_count, sizeof(uint32_t), cudaMemcpyDeviceToHost));
  const uint32_t to_copy = found < host_out_cap ? found : host_out_cap;
  if (to_copy > 0) {
    CK(cudaMemcpy(host_out_words, h->d_bat_words,
                  static_cast<size_t>(to_copy) * sizeof(uint32_t), cudaMemcpyDeviceToHost));
    CK(cudaMemcpy(host_out_mask, h->d_bat_mask,
                  static_cast<size_t>(to_copy) * sizeof(uint32_t), cudaMemcpyDeviceToHost));
  }
  *total_found = found;
  return 0;
}

int cwc_gpu_reservoir(void* handle,
                      const uint32_t* code, int code_len,
                      int max_k,
                      const uint16_t* custom_tiles, int n_custom_tiles,
                      uint32_t* host_out_words,
                      uint8_t* host_out_nconf,
                      uint16_t* host_out_cidx,
                      uint32_t host_out_cap,
                      uint32_t* total_found, float* kernel_ms) {
  if (max_k < 0 || max_k > kMaxResK) {
    snprintf(g_err, sizeof g_err, "max_k=%d out of range [0..%d]", max_k, kMaxResK);
    return 1;
  }
  CwcGpuHandle* h = static_cast<CwcGpuHandle*>(handle);
  if (ensure_code_cap(h, code_len) != 0) return 1;
  if (code_len > 0) {
    CK(cudaMemcpy(h->d_code, code, static_cast<size_t>(code_len) * sizeof(uint32_t), cudaMemcpyHostToDevice));
  }

  if (host_out_cap > h->res_cap || max_k > h->res_max_k) {
    if (h->d_res_words) cudaFree(h->d_res_words);
    if (h->d_res_nconf) cudaFree(h->d_res_nconf);
    if (h->d_res_cidx) cudaFree(h->d_res_cidx);
    const uint32_t new_cap = host_out_cap > h->res_cap ? host_out_cap : h->res_cap;
    const int new_k = max_k > h->res_max_k ? max_k : h->res_max_k;
    const int alloc_k = new_k > 0 ? new_k : 1;
    CK(cudaMalloc(&h->d_res_words, static_cast<size_t>(new_cap) * sizeof(uint32_t)));
    CK(cudaMalloc(&h->d_res_nconf, static_cast<size_t>(new_cap) * sizeof(uint8_t)));
    CK(cudaMalloc(&h->d_res_cidx, static_cast<size_t>(new_cap) * static_cast<size_t>(alloc_k) * sizeof(uint16_t)));
    h->res_cap = new_cap;
    h->res_max_k = new_k;
  }

  const uint16_t* d_t = h->d_tiles;
  int nt = h->n_tiles;
  if (custom_tiles != nullptr && n_custom_tiles > 0) {
    if (n_custom_tiles > h->custom_tiles_cap) {
      uint16_t* new_tiles = nullptr;
      CK(cudaMalloc(&new_tiles, static_cast<size_t>(n_custom_tiles) * sizeof(uint16_t)));
      if (h->d_custom_tiles) cudaFree(h->d_custom_tiles);
      h->d_custom_tiles = new_tiles;
      h->custom_tiles_cap = n_custom_tiles;
    }
    CK(cudaMemcpy(h->d_custom_tiles, custom_tiles,
                  static_cast<size_t>(n_custom_tiles) * sizeof(uint16_t), cudaMemcpyHostToDevice));
    d_t = h->d_custom_tiles;
    nt = n_custom_tiles;
  }

  CK(cudaMemset(h->d_out_count, 0, sizeof(uint32_t)));
  const size_t smem_bytes =
      static_cast<size_t>(code_len) * (sizeof(uint32_t) * 2 + sizeof(uint16_t) + sizeof(uint8_t)) + 64;
  if (smem_bytes > 48u * 1024u) {
    CK(cudaFuncSetAttribute(cwc_reservoir_kernel, cudaFuncAttributeMaxDynamicSharedMemorySize,
                            static_cast<int>(smem_bytes)));
  }

  CK(cudaEventRecord(h->ev_start));
  cwc_reservoir_kernel<<<nt, kBlockSize, smem_bytes>>>(
      h->d_code, code_len, h->d_lo_words, h->d_lo_offsets,
      d_t, nt, h->w, h->max_ov, max_k,
      h->d_res_words, h->d_res_nconf, h->d_res_cidx,
      host_out_cap, h->d_out_count);
  CK(cudaGetLastError());
  CK(cudaEventRecord(h->ev_stop));
  CK(cudaEventSynchronize(h->ev_stop));
  CK(cudaEventElapsedTime(kernel_ms, h->ev_start, h->ev_stop));

  uint32_t found = 0;
  CK(cudaMemcpy(&found, h->d_out_count, sizeof(uint32_t), cudaMemcpyDeviceToHost));
  const uint32_t to_copy = found < host_out_cap ? found : host_out_cap;
  if (to_copy > 0) {
    CK(cudaMemcpy(host_out_words, h->d_res_words,
                  static_cast<size_t>(to_copy) * sizeof(uint32_t), cudaMemcpyDeviceToHost));
    CK(cudaMemcpy(host_out_nconf, h->d_res_nconf,
                  static_cast<size_t>(to_copy) * sizeof(uint8_t), cudaMemcpyDeviceToHost));
    if (max_k > 0) {
      CK(cudaMemcpy(host_out_cidx, h->d_res_cidx,
                    static_cast<size_t>(to_copy) * static_cast<size_t>(max_k) * sizeof(uint16_t),
                    cudaMemcpyDeviceToHost));
    }
  }
  *total_found = found;
  return 0;
}

int cwc_gpu_scan_cavities(void* handle,
                          const uint32_t* code, int code_len,
                          int max_e,
                          const uint16_t* custom_tiles, int n_custom_tiles,
                          uint32_t* host_out_words,
                          uint16_t* host_out_e,
                          uint32_t host_out_cap,
                          uint32_t* total_found, float* kernel_ms) {
  if (max_e < 0) {
    snprintf(g_err, sizeof g_err, "max_e=%d must be >= 0", max_e);
    return 1;
  }
  CwcGpuHandle* h = static_cast<CwcGpuHandle*>(handle);
  if (ensure_code_cap(h, code_len) != 0) return 1;
  if (code_len > 0) {
    CK(cudaMemcpy(h->d_code, code, static_cast<size_t>(code_len) * sizeof(uint32_t), cudaMemcpyHostToDevice));
  }

  if (host_out_cap > h->cav_cap) {
    uint32_t* new_w = nullptr;
    uint16_t* new_e = nullptr;
    CK(cudaMalloc(&new_w, static_cast<size_t>(host_out_cap) * sizeof(uint32_t)));
    if (cudaMalloc(&new_e, static_cast<size_t>(host_out_cap) * sizeof(uint16_t)) != cudaSuccess) {
      cudaFree(new_w);
      snprintf(g_err, sizeof g_err, "cudaMalloc d_cav_e failed for cap=%u", host_out_cap);
      return 1;
    }
    if (h->d_cav_words) cudaFree(h->d_cav_words);
    if (h->d_cav_e) cudaFree(h->d_cav_e);
    h->d_cav_words = new_w;
    h->d_cav_e = new_e;
    h->cav_cap = host_out_cap;
  }

  const uint16_t* d_t = h->d_tiles;
  int nt = h->n_tiles;
  if (custom_tiles != nullptr && n_custom_tiles > 0) {
    if (n_custom_tiles > h->custom_tiles_cap) {
      uint16_t* new_tiles = nullptr;
      CK(cudaMalloc(&new_tiles, static_cast<size_t>(n_custom_tiles) * sizeof(uint16_t)));
      if (h->d_custom_tiles) cudaFree(h->d_custom_tiles);
      h->d_custom_tiles = new_tiles;
      h->custom_tiles_cap = n_custom_tiles;
    }
    CK(cudaMemcpy(h->d_custom_tiles, custom_tiles,
                  static_cast<size_t>(n_custom_tiles) * sizeof(uint16_t), cudaMemcpyHostToDevice));
    d_t = h->d_custom_tiles;
    nt = n_custom_tiles;
  }

  CK(cudaMemset(h->d_out_count, 0, sizeof(uint32_t)));
  const size_t smem_bytes =
      static_cast<size_t>(code_len) * (sizeof(uint32_t) * 2 + sizeof(uint8_t)) + 64;
  if (smem_bytes > 48u * 1024u) {
    CK(cudaFuncSetAttribute(cwc_cavity_scan_kernel, cudaFuncAttributeMaxDynamicSharedMemorySize,
                            static_cast<int>(smem_bytes)));
  }

  CK(cudaEventRecord(h->ev_start));
  cwc_cavity_scan_kernel<<<nt, kBlockSize, smem_bytes>>>(
      h->d_code, code_len, h->d_lo_words, h->d_lo_offsets,
      d_t, nt, h->w, h->max_ov, max_e,
      h->d_cav_words, h->d_cav_e, host_out_cap, h->d_out_count);
  CK(cudaGetLastError());
  CK(cudaEventRecord(h->ev_stop));
  CK(cudaEventSynchronize(h->ev_stop));
  CK(cudaEventElapsedTime(kernel_ms, h->ev_start, h->ev_stop));

  uint32_t found = 0;
  CK(cudaMemcpy(&found, h->d_out_count, sizeof(uint32_t), cudaMemcpyDeviceToHost));
  const uint32_t to_copy = found < host_out_cap ? found : host_out_cap;
  if (to_copy > 0) {
    CK(cudaMemcpy(host_out_words, h->d_cav_words,
                  static_cast<size_t>(to_copy) * sizeof(uint32_t), cudaMemcpyDeviceToHost));
    CK(cudaMemcpy(host_out_e, h->d_cav_e,
                  static_cast<size_t>(to_copy) * sizeof(uint16_t), cudaMemcpyDeviceToHost));
  }
  *total_found = found;
  return 0;
}

void cwc_gpu_destroy(void* handle) {
  CwcGpuHandle* h = static_cast<CwcGpuHandle*>(handle);
  if (!h) return;
  if (h->d_lo_words) cudaFree(h->d_lo_words);
  if (h->d_lo_offsets) cudaFree(h->d_lo_offsets);
  if (h->d_tiles) cudaFree(h->d_tiles);
  if (h->d_custom_tiles) cudaFree(h->d_custom_tiles);
  if (h->d_code) cudaFree(h->d_code);
  if (h->d_out_words) cudaFree(h->d_out_words);
  if (h->d_out_count) cudaFree(h->d_out_count);
  if (h->d_res_words) cudaFree(h->d_res_words);
  if (h->d_res_nconf) cudaFree(h->d_res_nconf);
  if (h->d_res_cidx) cudaFree(h->d_res_cidx);
  if (h->d_cav_words) cudaFree(h->d_cav_words);
  if (h->d_cav_e) cudaFree(h->d_cav_e);
  if (h->d_pres) cudaFree(h->d_pres);
  if (h->d_bat_words) cudaFree(h->d_bat_words);
  if (h->d_bat_mask) cudaFree(h->d_bat_mask);
  cudaEventDestroy(h->ev_start);
  cudaEventDestroy(h->ev_stop);
  delete h;
}

}  // extern "C"
