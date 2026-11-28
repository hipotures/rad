total: 433 warp instructions per step, 16478723 stall samples
| samples % | inst/step | line | source |
|---|---|---|---|
| 11.0 | 4.2 | walk.cu:645 | `const uint32_t cand = __ballot_sync(kFull, v != 0 && (m & (m - 1)) != ` |
| 6.0 | 22.3 | walk.cu:381 | `if (h < 0 && !self && t.at(i, 0) != 0 && (int(e0) + int(e1) + int(e2) ` |
| 4.2 | 21.3 | walk.cu:136 | `return static_cast<uint32_t>((static_cast<unsigned long long>(xs(s)) *` |
| 3.8 | 19.8 | sm_30_intrinsics.hpp:372 | `ret = __nvvm_shfl_idx_sync(mask, var, srcLane, c);` |
| 3.5 | 13.9 | walk.cu:383 | `g = !e0 ? 0 : (!e1 ? 1 : 2);` |
| 3.1 | 16.0 | walk.cu:780 | `hit |= !self && (te == qx || tf == qy);` |
| 2.9 | 18.1 | walk.cu:119 | `s ^= s >> 12;` |
| 2.7 | 8.0 | walk.cu:271 | `__device__ __forceinline__ void xr(int s, int c, F v) { r(s, c) ^= v; ` |
| 2.3 | 14.9 | walk.cu:266 | `__device__ __forceinline__ F& r(int s, int c) const { return p[(s * 3 ` |
| 2.2 | 8.4 | sm_30_intrinsics.hpp:135 | `return __nvvm_vote_ballot_sync(mask, pred);` |
| 2.2 | 8.0 | walk.cu:143 | `p = __popc(m & 0xFFu);   if (n >= p) { n -= p; lo += 8;  m >>= 8; }` |
| 2.1 | 9.5 | walk.cu:782 | `if (qx == 0 || qy == 0 || __ballot_sync(kFull, hit)) {` |
| 2.0 | 11.8 | sm_30_intrinsics.hpp:377 | `return (unsigned int) __shfl_sync(mask, (int)var, srcLane, width);` |
| 2.0 | 7.0 | walk.cu:669 | `const int y = (mx & (mx - 1)) == 0 ? __ffs(mx) - 1 : pick(mx, ws);` |
| 2.0 | 8.0 | walk.cu:144 | `p = __popc(m & 0xFu);    if (n >= p) { n -= p; lo += 4;  m >>= 4; }` |
| 2.0 | 9.2 | walk.cu:380 | `const bool e0 = t.at(i, 0) == q.a, e1 = t.at(i, 1) == q.b, e2 = t.at(i` |
| 2.0 | 8.0 | walk.cu:145 | `p = __popc(m & 0x3u);    if (n >= p) { n -= p; lo += 2;  m >>= 2; }` |
| 1.9 | 17.1 | walk.cu:120 | `s ^= s << 25;` |
| 1.7 | 17.1 | walk.cu:122 | `return static_cast<uint32_t>((s * 0x2545F4914F6CDD1DULL) >> 32);` |
| 1.6 | 8.1 | walk.cu:142 | `p = __popc(m & 0xFFFFu); if (n >= p) { n -= p; lo += 16; m >>= 16; }` |
| 1.6 | 9.0 | walk.cu:269 | `__device__ __forceinline__ F col(int i, int c) const { return r(i, c);` |
| 1.3 | 6.0 | walk.cu:803 | `if (p.plateau && since >= p.plateau) {` |
| 1.3 | 6.2 | walk.cu:267 | `__device__ __forceinline__ F at(int i, int c) const { return r(i, c); ` |
| 1.3 | 17.1 | walk.cu:121 | `s ^= s >> 27;` |
| 1.3 | 2.0 | walk.cu:607 | `if (check_found && (step & 255u) == 0) {` |
| 1.3 | 8.0 | walk.cu:677 | `const int e = (d + 1 + o) % 3, f = (d + 2 - o) % 3;` |
| 1.2 | 5.0 | walk.cu:663 | `const uint32_t mx = __shfl_sync(kFull, m, x) & ~(1u << x);` |
| 1.2 | 6.4 | walk.cu:151 | `return nth_bit(m, static_cast<int>(below(ws, __popc(m))));` |
| 1.2 | 1.5 | walk.cu:351 | `if ((q.a | q.b | q.c) == 0) return;  // empty slot` |
| 1.2 | 9.2 | walk.cu:270 | `__device__ __forceinline__ F get(int s, int c) const { return r(s, c);` |
| 1.1 | 5.0 | walk.cu:606 | `for (unsigned long long step = 0; step < steps; ++step) {` |
| 1.1 | 5.0 | walk.cu:769 | `const F qx = __shfl_sync(kFull, nv, x), qy = __shfl_sync(kFull, nv, y)` |
| 1.1 | 3.0 | walk.cu:604 | `const bool cyclic = (p.flags & kCyclic) != 0;` |
| 1.0 | 3.2 | walk.cu:646 | `if (!cand) continue;` |
| 1.0 | 3.0 | walk.cu:807 | `if (rank < best) improve();  // reductions can also happen inside a pl` |
| 0.9 | 3.1 | walk.cu:352 | `if (q.a == 0 || q.b == 0 || q.c == 0) {` |
| 0.9 | 4.6 | walk.cu:146 | `p = static_cast<int>(m & 1u); if (n >= p) { lo += 1; }` |
| 0.8 | 2.3 | walk.cu:387 | `const uint32_t hb = __ballot_sync(kFull, h >= 0);` |
| 0.8 | 3.1 | sm_70_rt.hpp:94 | `return __match32_any_sync(mask, value);` |
| 0.8 | 1.8 | walk.cu:355 | `++cnt.reductions;` |
