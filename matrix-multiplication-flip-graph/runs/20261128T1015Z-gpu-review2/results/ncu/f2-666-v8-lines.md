total: 553 warp instructions per step, 27818489 stall samples
| samples % | inst/step | line | source |
|---|---|---|---|
| 14.2 | 5.7 | walk.cu:645 | `const uint32_t cand = __ballot_sync(kFull, v != 0 && (m & (m - 1)) != ` |
| 8.3 | 40.7 | walk.cu:381 | `if (h < 0 && !self && t.at(i, 0) != 0 && (int(e0) + int(e1) + int(e2) ` |
| 7.6 | 56.0 | walk.cu:780 | `hit |= !self && (te == qx || tf == qy);` |
| 4.5 | 22.7 | sm_30_intrinsics.hpp:372 | `ret = __nvvm_shfl_idx_sync(mask, var, srcLane, c);` |
| 4.1 | 25.3 | walk.cu:383 | `g = !e0 ? 0 : (!e1 ? 1 : 2);` |
| 3.1 | 24.3 | walk.cu:380 | `const bool e0 = t.at(i, 0) == q.a, e1 = t.at(i, 1) == q.b, e2 = t.at(i` |
| 3.1 | 22.7 | walk.cu:136 | `return static_cast<uint32_t>((static_cast<unsigned long long>(xs(s)) *` |
| 2.6 | 18.0 | walk.cu:269 | `__device__ __forceinline__ F col(int i, int c) const { return r(i, c);` |
| 2.3 | 11.0 | walk.cu:271 | `__device__ __forceinline__ void xr(int s, int c, F v) { r(s, c) ^= v; ` |
| 2.0 | 18.9 | walk.cu:119 | `s ^= s >> 12;` |
| 1.8 | 9.9 | walk.cu:782 | `if (qx == 0 || qy == 0 || __ballot_sync(kFull, hit)) {` |
| 1.8 | 2.0 | walk.cu:607 | `if (check_found && (step & 255u) == 0) {` |
| 1.7 | 17.9 | walk.cu:122 | `return static_cast<uint32_t>((s * 0x2545F4914F6CDD1DULL) >> 32);` |
| 1.6 | 5.9 | sm_30_intrinsics.hpp:535 | `__shfl_sync(mask, (unsigned long long) var, srcLane, width) :` |
| 1.6 | 5.9 | sm_30_intrinsics.hpp:462 | `return (unsigned long long) __shfl_sync(mask, (long long) var, srcLane` |
| 1.6 | 5.9 | sm_30_intrinsics.hpp:456 | `hi = __shfl_sync(mask, hi, srcLane, width);` |
| 1.6 | 7.0 | walk.cu:669 | `const int y = (mx & (mx - 1)) == 0 ? __ffs(mx) - 1 : pick(mx, ws);` |
| 1.5 | 7.8 | sm_30_intrinsics.hpp:135 | `return __nvvm_vote_ballot_sync(mask, pred);` |
| 1.4 | 7.8 | walk.cu:143 | `p = __popc(m & 0xFFu);   if (n >= p) { n -= p; lo += 8;  m >>= 8; }` |
| 1.4 | 10.3 | walk.cu:267 | `__device__ __forceinline__ F at(int i, int c) const { return r(i, c); ` |
| 1.4 | 14.8 | walk.cu:266 | `__device__ __forceinline__ F& r(int s, int c) const { return p[(s * 3 ` |
| 1.3 | 7.8 | walk.cu:145 | `p = __popc(m & 0x3u);    if (n >= p) { n -= p; lo += 2;  m >>= 2; }` |
| 1.3 | 7.8 | walk.cu:144 | `p = __popc(m & 0xFu);    if (n >= p) { n -= p; lo += 4;  m >>= 4; }` |
| 1.1 | 5.7 | sm_70_rt.hpp:103 | `__match64_any_sync(mask, (unsigned long long)value):` |
| 1.1 | 17.9 | walk.cu:120 | `s ^= s << 25;` |
| 1.0 | 17.9 | walk.cu:121 | `s ^= s >> 27;` |
| 1.0 | 6.0 | walk.cu:803 | `if (p.plateau && since >= p.plateau) {` |
| 1.0 | 3.0 | walk.cu:604 | `const bool cyclic = (p.flags & kCyclic) != 0;` |
| 0.9 | 3.0 | walk.cu:769 | `const F qx = __shfl_sync(kFull, nv, x), qy = __shfl_sync(kFull, nv, y)` |
| 0.9 | 5.0 | walk.cu:663 | `const uint32_t mx = __shfl_sync(kFull, m, x) & ~(1u << x);` |
| 0.9 | 8.0 | walk.cu:677 | `const int e = (d + 1 + o) % 3, f = (d + 2 - o) % 3;` |
| 0.9 | 7.9 | walk.cu:142 | `p = __popc(m & 0xFFFFu); if (n >= p) { n -= p; lo += 16; m >>= 16; }` |
| 0.8 | 6.3 | walk.cu:151 | `return nth_bit(m, static_cast<int>(below(ws, __popc(m))));` |
| 0.8 | 6.8 | sm_30_intrinsics.hpp:457 | `lo = __shfl_sync(mask, lo, srcLane, width);` |
| 0.8 | 3.0 | walk.cu:807 | `if (rank < best) improve();  // reductions can also happen inside a pl` |
| 0.8 | 7.5 | walk.cu:270 | `__device__ __forceinline__ F get(int s, int c) const { return r(s, c);` |
| 0.8 | 3.5 | walk.cu:646 | `if (!cand) continue;` |
| 0.7 | 5.0 | walk.cu:606 | `for (unsigned long long step = 0; step < steps; ++step) {` |
| 0.7 | 4.0 | walk.cu:611 | `if (__shfl_sync(kFull, f, 0)) break;` |
| 0.6 | 4.2 | walk.cu:626 | `const int d = cyclic ? dc : static_cast<int>(below(ws, 3));` |
