total: 874 warp instructions per step, 37607989 stall samples
| samples % | inst/step | line | source |
|---|---|---|---|
| 8.7 | 5.8 | walk.cu:620 | `live = (live & ~(1u << ss)) | (static_cast<uint32_t>((u.a | u.b | u.c)` |
| 8.5 | 61.9 | walk.cu:352 | `if (q.a == 0 || q.b == 0 || q.c == 0) {` |
| 7.6 | 65.9 | walk.cu:354 | `--rank;` |
| 6.5 | 107.9 | walk.cu:210 | `}` |
| 4.5 | 47.8 | sm_30_intrinsics.hpp:372 | `ret = __nvvm_shfl_idx_sync(mask, var, srcLane, c);` |
| 4.1 | 15.1 | walk.cu:361 | `for (int i = 0; i < S; ++i) {` |
| 2.1 | 14.8 | walk.cu:184 | `` |
| 2.1 | 14.8 | sm_30_intrinsics.hpp:535 | `__shfl_sync(mask, (unsigned long long) var, srcLane, width) :` |
| 2.1 | 14.8 | sm_30_intrinsics.hpp:462 | `return (unsigned long long) __shfl_sync(mask, (long long) var, srcLane` |
| 2.1 | 14.8 | sm_30_intrinsics.hpp:456 | `hi = __shfl_sync(mask, hi, srcLane, width);` |
| 2.0 | 13.4 | sm_30_intrinsics.hpp:135 | `return __nvvm_vote_ballot_sync(mask, pred);` |
| 1.9 | 18.0 | walk.cu:255 | `__device__ __forceinline__ F col(int i, int c) const { return c == 0 ?` |
| 1.6 | 17.1 | walk.cu:261 | `};` |
| 1.6 | 16.0 | walk.cu:340 | `return last;` |
| 1.5 | 10.0 | walk.cu:339 | `if (wL1 == L && wS1 == last) wS1 = s;` |
| 1.4 | 10.0 | walk.cu:372 | `const int k = s0 == 0 ? 0 : (s1 == 0 ? 1 : 2);` |
| 1.4 | 28.0 | walk.cu:353 | `kill(L, s);` |
| 1.4 | 28.3 | walk.cu:654 | `#endif` |
| 1.3 | 9.6 | walk.cu:131 | `// needed ~33% more flips to reach <4,4,4>:49 over ZT).` |
| 1.3 | 9.6 | walk.cu:133 | `}` |
| 1.3 | 9.6 | walk.cu:132 | `return x * 0x9E3779B1u;` |
| 1.2 | 7.4 | walk.cu:639 | `#ifdef FMM_SPEC_RNG` |
| 1.1 | 12.0 | sm_30_intrinsics.hpp:458 | `return (long long)(((unsigned long long)(unsigned)hi << 32) | (unsigne` |
| 1.1 | 15.8 | sm_30_intrinsics.hpp:457 | `lo = __shfl_sync(mask, lo, srcLane, width);` |
| 1.0 | 10.6 | walk.cu:254 | `__device__ __forceinline__ void put(int i, int c, F v) { t[i][c] = v; ` |
| 1.0 | 5.0 | walk.cu:343 | `return -1;` |
| 0.9 | 12.5 | walk.cu:194 | `__device__ __forceinline__ Tri<F> bcast_term(const T& t, int s, int L)` |
| 0.9 | 2.0 | walk.cu:587 | `if (lane == L1) t.xr(s1, P, y.get(P));  // x[P] += y[P]` |
| 0.9 | 13.8 | walk.cu:111 | `` |
| 0.8 | 10.2 | walk.cu:659 | `flipped = true;` |
| 0.8 | 4.0 | walk.cu:373 | `const int sig = k == 0 ? s1 * s2 : (k == 1 ? s0 * s2 : s0 * s1);` |
| 0.8 | 9.9 | walk.cu:130 | `// xorshift32 output is linearly correlated with earlier states (measu` |
| 0.8 | 9.1 | walk.cu:650 | `const uint32_t rr = xs(ws);  // bits 0-15: x, bit 16: orientation, bit` |
| 0.8 | 13.8 | walk.cu:113 | `struct Tri {` |
| 0.8 | 13.8 | walk.cu:110 | `};` |
| 0.8 | 5.7 | walk.cu:636 | `int sg = 1;` |
| 0.8 | 2.4 | walk.cu:617 | `const Tri<F> v = t.term(ss);` |
| 0.8 | 2.4 | walk.cu:203 | `__device__ __forceinline__ bool zadd(uint64_t u, uint64_t v, uint64_t&` |
| 0.8 | 6.0 | walk.cu:719 | `const bool self = (is_x || is_y) && i == s;` |
| 0.7 | 2.5 | walk.cu:662 | `}` |
