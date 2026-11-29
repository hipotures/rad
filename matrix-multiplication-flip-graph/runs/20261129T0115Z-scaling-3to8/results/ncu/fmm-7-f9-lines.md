total: 693 warp instructions per step, 51306194 stall samples
| samples % | inst/step | line | source |
|---|---|---|---|
| 33.3 | 279.6 | walk.cu:807 | `hit |= !self && (ad + int(te == qx) + int(tf == xf) >= 2 || ad + int(t` |
| 14.1 | 6.2 | walk.cu:663 | `const uint32_t cand = __ballot_sync(kFull, v != 0 && (m & (m - 1)) != ` |
| 3.7 | 24.0 | sm_30_intrinsics.hpp:372 | `ret = __nvvm_shfl_idx_sync(mask, var, srcLane, c);` |
| 3.3 | 32.9 | walk.cu:806 | `const int ad = td == xd;` |
| 3.2 | 37.9 | walk.cu:287 | `__device__ __forceinline__ F col(int i, int c) const { return r(i, c);` |
| 2.1 | 11.0 | walk.cu:289 | `__device__ __forceinline__ void xr(int s, int c, F v) { r(s, c) ^= v; ` |
| 1.6 | 2.0 | walk.cu:625 | `if (check_found && (step & 255u) == 0) {` |
| 1.5 | 18.6 | walk.cu:284 | `__device__ __forceinline__ F& r(int s, int c) const { return p[(s * 3 ` |
| 1.5 | 9.0 | walk.cu:812 | `if (qx == 0 || qy == 0 || __ballot_sync(kFull, hit)) {` |
| 1.4 | 7.0 | sm_30_intrinsics.hpp:535 | `__shfl_sync(mask, (unsigned long long) var, srcLane, width) :` |
| 1.4 | 7.0 | sm_30_intrinsics.hpp:462 | `return (unsigned long long) __shfl_sync(mask, (long long) var, srcLane` |
| 1.4 | 7.0 | sm_30_intrinsics.hpp:456 | `hi = __shfl_sync(mask, hi, srcLane, width);` |
| 1.4 | 6.8 | walk.cu:684 | `const int y = (mx & (mx - 1)) == 0 ? __ffs(mx) - 1` |
| 1.1 | 7.6 | walk.cu:161 | `p = __popc(m & 0xFFu);   if (n >= p) { n -= p; lo += 8;  m >>= 8; }` |
| 1.1 | 3.0 | walk.cu:787 | `const F qx = __shfl_sync(kFull, nv, x), qy = __shfl_sync(kFull, nv, y)` |
| 1.1 | 7.6 | walk.cu:163 | `p = __popc(m & 0x3u);    if (n >= p) { n -= p; lo += 2;  m >>= 2; }` |
| 1.1 | 7.6 | walk.cu:162 | `p = __popc(m & 0xFu);    if (n >= p) { n -= p; lo += 4;  m >>= 4; }` |
| 1.0 | 10.9 | walk.cu:288 | `__device__ __forceinline__ F get(int s, int c) const { return r(s, c);` |
| 1.0 | 6.0 | walk.cu:624 | `for (unsigned long long step = 0; step < steps; ++step) {` |
| 1.0 | 3.6 | sm_70_rt.hpp:103 | `__match64_any_sync(mask, (unsigned long long)value):` |
| 0.9 | 9.3 | walk.cu:136 | `s ^= s >> 12;` |
| 0.9 | 6.6 | sm_30_intrinsics.hpp:135 | `return __nvvm_vote_ballot_sync(mask, pred);` |
| 0.9 | 6.0 | walk.cu:833 | `if (p.plateau && since >= p.plateau) {` |
| 0.8 | 5.0 | walk.cu:681 | `const uint32_t mx = __shfl_sync(kFull, m, x) & ~(1u << x);` |
| 0.8 | 3.0 | walk.cu:837 | `if (rank < best) improve();  // reductions can also happen inside a pl` |
| 0.8 | 9.3 | walk.cu:139 | `return static_cast<uint32_t>((s * 0x2545F4914F6CDD1DULL) >> 32);` |
| 0.7 | 8.0 | walk.cu:695 | `const int e = (d + 1 + o) % 3, f = (d + 2 - o) % 3;` |
| 0.7 | 4.0 | walk.cu:154 | `return static_cast<uint32_t>((static_cast<unsigned long long>(xs(s)) *` |
| 0.6 | 7.7 | walk.cu:160 | `p = __popc(m & 0xFFFFu); if (n >= p) { n -= p; lo += 16; m >>= 16; }` |
| 0.6 | 6.0 | sm_30_intrinsics.hpp:457 | `lo = __shfl_sync(mask, lo, srcLane, width);` |
