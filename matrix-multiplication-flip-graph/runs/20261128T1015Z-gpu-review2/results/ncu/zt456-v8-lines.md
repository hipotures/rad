total: 798 warp instructions per step, 33836108 stall samples
| samples % | inst/step | line | source |
|---|---|---|---|
| 13.1 | 6.7 | walk.cu:645 | `const uint32_t cand = __ballot_sync(kFull, v != 0 && (m & (m - 1)) != ` |
| 10.5 | 75.2 | walk.cu:222 | `__device__ __forceinline__ int zeq(uint64_t u, uint64_t v) { return u ` |
| 7.1 | 43.5 | walk.cu:722 | `const int ax = ad + (zeq(te, qx) != 0) + (zeq(tf, xf) != 0);` |
| 3.3 | 49.5 | walk.cu:723 | `const int ay = ad + (zeq(te, ye) != 0) + (zeq(tf, qy) != 0);` |
| 3.0 | 34.2 | sm_30_intrinsics.hpp:372 | `ret = __nvvm_shfl_idx_sync(mask, var, srcLane, c);` |
| 2.9 | 20.8 | walk.cu:721 | `const int ad = zeq(td, xd) != 0;` |
| 2.4 | 28.3 | walk.cu:120 | `s ^= s << 25;` |
| 2.3 | 21.4 | walk.cu:136 | `return static_cast<uint32_t>((static_cast<unsigned long long>(xs(s)) *` |
| 2.0 | 8.5 | walk.cu:663 | `const uint32_t mx = __shfl_sync(kFull, m, x) & ~(1u << x);` |
| 1.9 | 26.9 | walk.cu:122 | `return static_cast<uint32_t>((s * 0x2545F4914F6CDD1DULL) >> 32);` |
| 1.9 | 28.3 | walk.cu:119 | `s ^= s >> 12;` |
| 1.7 | 9.9 | walk.cu:143 | `p = __popc(m & 0xFFu);   if (n >= p) { n -= p; lo += 8;  m >>= 8; }` |
| 1.6 | 8.5 | walk.cu:669 | `const int y = (mx & (mx - 1)) == 0 ? __ffs(mx) - 1 : pick(mx, ws);` |
| 1.6 | 8.9 | walk.cu:726 | `if (qx == 0 || qy == 0 || __ballot_sync(kFull, hit)) {` |
| 1.6 | 9.9 | walk.cu:145 | `p = __popc(m & 0x3u);    if (n >= p) { n -= p; lo += 2;  m >>= 2; }` |
| 1.6 | 12.9 | sm_30_intrinsics.hpp:135 | `return __nvvm_vote_ballot_sync(mask, pred);` |
| 1.5 | 9.9 | walk.cu:144 | `p = __popc(m & 0xFu);    if (n >= p) { n -= p; lo += 4;  m >>= 4; }` |
| 1.5 | 2.0 | walk.cu:607 | `if (check_found && (step & 255u) == 0) {` |
| 1.5 | 17.3 | walk.cu:208 | `r = static_cast<uint64_t>((up | vp) & ~cancel) | (static_cast<uint64_t` |
| 1.4 | 26.9 | walk.cu:121 | `s ^= s >> 27;` |
| 1.3 | 10.1 | walk.cu:142 | `p = __popc(m & 0xFFFFu); if (n >= p) { n -= p; lo += 16; m >>= 16; }` |
| 1.2 | 8.5 | walk.cu:686 | `const int lam = (xs(ws) & 1u) ? 1 : -1;` |
| 1.1 | 20.7 | walk.cu:206 | `if ((up & vp) | (un & vn)) return false;` |
| 1.1 | 6.1 | walk.cu:685 | `const F got = __shfl_sync(kFull, is_x ? mf : me, is_x ? y : x);` |
| 1.1 | 8.7 | walk.cu:207 | `const uint32_t cancel = (up & vn) | (un & vp);` |
| 1.1 | 12.1 | sm_30_intrinsics.hpp:457 | `lo = __shfl_sync(mask, lo, srcLane, width);` |
| 1.1 | 22.8 | walk.cu:269 | `__device__ __forceinline__ F col(int i, int c) const { return r(i, c);` |
| 1.0 | 9.7 | walk.cu:677 | `const int e = (d + 1 + o) % 3, f = (d + 2 - o) % 3;` |
| 1.0 | 2.9 | walk.cu:637 | `if constexpr (kZT) v = zcanon(v, sg);  // match u and -u` |
| 1.0 | 2.9 | walk.cu:215 | `const uint32_t nz = pp | nn, low = nz & (0u - nz);` |
| 0.9 | 10.3 | sm_30_intrinsics.hpp:456 | `hi = __shfl_sync(mask, hi, srcLane, width);` |
| 0.9 | 6.0 | walk.cu:803 | `if (p.plateau && since >= p.plateau) {` |
| 0.8 | 2.9 | walk.cu:699 | `if (!ok0 && !ok1) continue;  // not ternary for either lambda: probe a` |
| 0.8 | 3.0 | walk.cu:611 | `if (__shfl_sync(kFull, f, 0)) break;` |
| 0.8 | 4.4 | walk.cu:683 | `const bool is_x = lane == x, is_y = lane == y;` |
| 0.7 | 11.4 | walk.cu:270 | `__device__ __forceinline__ F get(int s, int c) const { return r(s, c);` |
| 0.7 | 5.9 | walk.cu:697 | `const bool ok0 = (__ballot_sync(kFull, o0) & both) == both;` |
| 0.7 | 5.7 | walk.cu:146 | `p = static_cast<int>(m & 1u); if (n >= p) { lo += 1; }` |
| 0.7 | 3.4 | walk.cu:604 | `const bool cyclic = (p.flags & kCyclic) != 0;` |
| 0.7 | 7.3 | walk.cu:690 | `o0 = zadd(me, sigma * lam > 0 ? got : zneg(got), c0);` |
