/*
 * z27_mv: Direct rank-27 -> rank-23 T_{3,3,3} searcher over Z (ternary {-1,0,1}
 * plus bounded non-binary [-2,2] with nb_cap=8) with native Machina Visualis
 * protocol v1 live telemetry, exact 729/729 Z verification on every hit, and
 * off-hot-path exact F_2 BFS / GL_3(F_2)^3 screening.
 *
 * Environment variables:
 *   MV_SPOOL    Path to writable Machina Visualis source spool (required unless --no-telemetry).
 *   A2_SESSION  Optional Agent Angel session ID; when set, attaches session metadata to definition.
 *
 * Usage:
 *   z27_mv --seconds 900 --tern-threads 12 --tern-steps 192000 \
 *          --z-threads 4 --z-steps 96000 --nb-cap 8 --ma 2 \
 *          --cadence 30 --seed 2026122399 --exp-id <id> --out <dir> \
 *          [--self-check-c4096 <path>] [--no-telemetry]
 */

#ifndef _GNU_SOURCE
#define _GNU_SOURCE
#endif

#include <algorithm>
#include <array>
#include <atomic>
#include <cerrno>
#include <chrono>
#include <csignal>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <ctime>
#include <deque>
#include <fcntl.h>
#include <fstream>
#include <iomanip>
#include <iostream>
#include <linux/fs.h>
#include <map>
#include <mutex>
#include <sstream>
#include <string>
#include <sys/stat.h>
#include <sys/syscall.h>
#include <thread>
#include <unistd.h>
#include <unordered_set>
#include <vector>

static constexpr int MAX_R = 28;
static constexpr int R23 = 23;
static constexpr int BFS_MAX_NODES = 45000;
static constexpr int BFS_HASH_SIZE = (1 << 18);
static constexpr int BFS_HASH_MASK = BFS_HASH_SIZE - 1;
static constexpr size_t MAX_QUEUE = 16384;

static std::atomic<bool> g_stop_signal{false};

static void handle_signal(int) {
    g_stop_signal.store(true, std::memory_order_relaxed);
}

/* ---------- RNG ---------- */
struct Rng {
    uint64_t s;
    explicit Rng(uint64_t seed) : s(seed ? seed : 0x9e3779b97f4a7c15ULL) {}
    inline uint64_t next() {
        uint64_t x = s;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        s = x;
        return x * 0x2545F4914F6CDD1DULL;
    }
    inline uint32_t pick(uint32_t n) { return static_cast<uint32_t>(next() % n); }
};

/* ---------- F_2 State (for BFS screener) ---------- */
struct F2State {
    int r = 0;
    std::array<std::array<uint16_t, MAX_R>, 3> m{};
};

static bool verify_f2(const F2State& st) {
    uint8_t acc[729] = {};
    for (int t = 0; t < st.r; ++t) {
        uint16_t u = st.m[0][t], v = st.m[1][t], w = st.m[2][t];
        for (int i = 0; i < 9; ++i) {
            if (!((u >> i) & 1)) continue;
            for (int j = 0; j < 9; ++j) {
                if (!((v >> j) & 1)) continue;
                int bij = i * 81 + j * 9;
                for (int k = 0; k < 9; ++k) {
                    if ((w >> k) & 1) acc[bij + k] ^= 1;
                }
            }
        }
    }
    for (int i = 0; i < 9; ++i) {
        int i0 = i / 3, i1 = i % 3;
        for (int j = 0; j < 9; ++j) {
            int j0 = j / 3, j1 = j % 3;
            bool match = (i1 == j0);
            int tk = 3 * i0 + j1;
            int bij = i * 81 + j * 9;
            for (int k = 0; k < 9; ++k) {
                uint8_t tgt = (match && k == tk) ? 1 : 0;
                if (acc[bij + k] != tgt) return false;
            }
        }
    }
    return true;
}

/* ---------- Ternary {-1, 0, 1} State ---------- */
struct Trow {
    uint16_t p = 0, n = 0;
    inline bool zero() const { return (p | n) == 0; }
    inline uint16_t supp() const { return static_cast<uint16_t>(p | n); }
    inline int sign() const {
        uint16_t s = static_cast<uint16_t>(p | n);
        if (!s) return 0;
        uint16_t lsb = static_cast<uint16_t>(s & static_cast<uint16_t>(-s));
        return (p & lsb) ? 1 : -1;
    }
    inline Trow canon() const { return (sign() < 0) ? Trow{n, p} : *this; }
};

static inline int prop_sign_t(Trow a, Trow b) {
    if (a.p == b.p && a.n == b.n) return 1;
    if (a.p == b.n && a.n == b.p) return -1;
    return 0;
}

static inline bool add_t(Trow a, Trow b, int s, Trow& out) {
    uint16_t bp = (s > 0) ? b.p : b.n;
    uint16_t bn = (s > 0) ? b.n : b.p;
    if ((a.p & bp) || (a.n & bn)) return false;
    out = Trow{static_cast<uint16_t>((a.p | bp) & ~(a.n | bn)),
               static_cast<uint16_t>((a.n | bn) & ~(a.p | bp))};
    return true;
}

struct TState {
    int r = 0;
    std::array<std::array<Trow, MAX_R>, 3> m{};
    std::array<std::array<uint32_t, MAX_R>, 3> key{};
    inline void upd(int l, int t) {
        Trow c = m[l][t].canon();
        key[l][t] = static_cast<uint32_t>(c.p) | (static_cast<uint32_t>(c.n) << 9);
    }
    inline void upd_all() {
        for (int l = 0; l < 3; ++l)
            for (int t = 0; t < r; ++t) upd(l, t);
    }
    inline void rem(int idx) {
        int last = r - 1;
        if (idx != last) {
            for (int l = 0; l < 3; ++l) {
                m[l][idx] = m[l][last];
                key[l][idx] = key[l][last];
            }
        }
        --r;
    }
};

static TState trivial_t() {
    TState st;
    st.r = 27;
    int t = 0;
    for (int i = 0; i < 3; ++i)
        for (int j = 0; j < 3; ++j)
            for (int k = 0; k < 3; ++k) {
                st.m[0][t] = Trow{static_cast<uint16_t>(1u << (3 * i + j)), 0};
                st.m[1][t] = Trow{static_cast<uint16_t>(1u << (3 * j + k)), 0};
                st.m[2][t] = Trow{static_cast<uint16_t>(1u << (3 * i + k)), 0};
                ++t;
            }
    st.upd_all();
    return st;
}

static bool verify_t(const TState& st) {
    int acc[729] = {};
    for (int t = 0; t < st.r; ++t) {
        for (int i = 0; i < 9; ++i) {
            int ui = ((st.m[0][t].p >> i) & 1) - ((st.m[0][t].n >> i) & 1);
            if (!ui) continue;
            for (int j = 0; j < 9; ++j) {
                int vj = ((st.m[1][t].p >> j) & 1) - ((st.m[1][t].n >> j) & 1);
                if (!vj) continue;
                int uv = ui * vj, bij = i * 81 + j * 9;
                for (int k = 0; k < 9; ++k) {
                    int wk = ((st.m[2][t].p >> k) & 1) - ((st.m[2][t].n >> k) & 1);
                    if (wk) acc[bij + k] += uv * wk;
                }
            }
        }
    }
    for (int i = 0; i < 9; ++i) {
        int i0 = i / 3, i1 = i % 3;
        for (int j = 0; j < 9; ++j) {
            int j0 = j / 3, j1 = j % 3;
            bool match = (i1 == j0);
            int tk = 3 * i0 + j1, bij = i * 81 + j * 9;
            for (int k = 0; k < 9; ++k) {
                if (acc[bij + k] != ((match && k == tk) ? 1 : 0)) return false;
            }
        }
    }
    return true;
}

static int reduce_t(TState& st) {
    int red = 0;
    bool ch = true;
    while (ch) {
        ch = false;
        for (int t = st.r - 1; t >= 0; --t) {
            if (st.m[0][t].zero() || st.m[1][t].zero() || st.m[2][t].zero()) {
                st.rem(t);
                ++red;
                ch = true;
            }
        }
        for (int i = 0; i < st.r && !ch; ++i) {
            uint32_t k0 = st.key[0][i], k1 = st.key[1][i], k2 = st.key[2][i];
            for (int j = i + 1; j < st.r; ++j) {
                int mc = (k0 == st.key[0][j]) + (k1 == st.key[1][j]) + (k2 == st.key[2][j]);
                if (mc < 2) continue;
                int sp = 1, ml = 0;
                for (int l = 0; l < 3; ++l) {
                    if (st.key[l][i] == st.key[l][j]) sp *= prop_sign_t(st.m[l][i], st.m[l][j]);
                    else ml = l;
                }
                Trow nr;
                if (add_t(st.m[ml][i], st.m[ml][j], sp, nr)) {
                    st.rem(j);
                    if (nr.zero()) {
                        st.rem(i);
                        red += 2;
                    } else {
                        st.m[ml][i] = nr;
                        st.upd(ml, i);
                        ++red;
                    }
                    ch = true;
                    break;
                }
            }
        }
    }
    return red;
}

struct TMove { uint8_t l, x, y; int8_t s; Trow na, nb; };

static int enum_t_moves(const TState& st, TMove* buf, int max_buf) {
    int cnt = 0;
    for (int l = 0; l < 3; ++l) {
        int a = (l + 1) % 3, b = (l + 2) % 3;
        for (int i = 0; i < st.r; ++i) {
            uint32_t ki = st.key[l][i];
            for (int j = i + 1; j < st.r; ++j) {
                if (ki != st.key[l][j]) continue;
                int bsg = prop_sign_t(st.m[l][i], st.m[l][j]);
                for (int dir = 0; dir < 2; ++dir) {
                    int x = dir ? j : i, y = dir ? i : j;
                    for (int s = -1; s <= 1; s += 2) {
                        Trow na, nb;
                        if (!add_t(st.m[a][x], st.m[a][y], s, na)) continue;
                        if (!add_t(st.m[b][y], st.m[b][x], -s * bsg, nb)) continue;
                        if (cnt < max_buf) {
                            buf[cnt++] = TMove{static_cast<uint8_t>(l), static_cast<uint8_t>(x),
                                               static_cast<uint8_t>(y), static_cast<int8_t>(s), na, nb};
                        }
                    }
                }
            }
        }
    }
    return cnt;
}

static int sum_d_t(const TState& st) {
    int tot = 0;
    for (int l = 0; l < 3; ++l) {
        std::array<uint32_t, MAX_R> u;
        for (int t = 0; t < st.r; ++t) u[t] = st.key[l][t];
        std::sort(u.begin(), u.begin() + st.r);
        int cnt = (st.r > 0) ? 1 : 0;
        for (int t = 1; t < st.r; ++t) if (u[t] != u[t - 1]) ++cnt;
        tot += cnt;
    }
    return tot;
}

/* ---------- Bounded Non-Binary Integer Z State ---------- */
using Row = std::array<int8_t, 9>;

static inline int row_sign(const Row& r) {
    for (int i = 0; i < 9; ++i) if (r[i]) return r[i] > 0 ? 1 : -1;
    return 0;
}
static inline bool is_zero(const Row& r) {
    for (int i = 0; i < 9; ++i) if (r[i]) return false;
    return true;
}
static inline int prop_sign_z(const Row& a, const Row& b) {
    int sa = row_sign(a), sb = row_sign(b);
    if (!sa || !sb) return 0;
    if (sa == sb) {
        for (int i = 0; i < 9; ++i) if (a[i] != b[i]) return 0;
        return 1;
    }
    for (int i = 0; i < 9; ++i) if (a[i] != -b[i]) return 0;
    return -1;
}
static inline uint64_t hash_canon(const Row& r) {
    int s = row_sign(r);
    uint64_t h = 1469598103934665603ULL;
    for (int i = 0; i < 9; ++i) {
        int8_t v = (s < 0) ? static_cast<int8_t>(-r[i]) : r[i];
        h ^= static_cast<uint8_t>(v);
        h *= 1099511628211ULL;
    }
    return h;
}
static inline int row_nb(const Row& r) {
    int c = 0;
    for (int i = 0; i < 9; ++i) if (r[i] > 1 || r[i] < -1) ++c;
    return c;
}
static inline bool add_z(const Row& a, const Row& b, int s, int ma, Row& out, bool& z, int& nb_delta) {
    bool nz = false;
    int old_nb = 0, new_nb = 0;
    for (int i = 0; i < 9; ++i) {
        if (a[i] > 1 || a[i] < -1) ++old_nb;
        int v = static_cast<int>(a[i]) + s * static_cast<int>(b[i]);
        if (v > ma || v < -ma) return false;
        out[i] = static_cast<int8_t>(v);
        if (v) nz = true;
        if (v > 1 || v < -1) ++new_nb;
    }
    z = !nz;
    nb_delta = new_nb - old_nb;
    return true;
}

struct ZState {
    int r = 0;
    int nb_total = 0;
    std::array<std::array<Row, MAX_R>, 3> m{};
    std::array<std::array<uint64_t, MAX_R>, 3> ch{};
    inline void upd(int l, int t) { ch[l][t] = hash_canon(m[l][t]); }
    inline void upd_all() {
        nb_total = 0;
        for (int l = 0; l < 3; ++l)
            for (int t = 0; t < r; ++t) {
                upd(l, t);
                nb_total += row_nb(m[l][t]);
            }
    }
    inline void rem(int idx) {
        for (int l = 0; l < 3; ++l) nb_total -= row_nb(m[l][idx]);
        int last = r - 1;
        if (idx != last) {
            for (int l = 0; l < 3; ++l) {
                m[l][idx] = m[l][last];
                ch[l][idx] = ch[l][last];
            }
        }
        --r;
    }
};

static ZState trivial_z() {
    ZState st;
    st.r = 27;
    int t = 0;
    for (int i = 0; i < 3; ++i)
        for (int j = 0; j < 3; ++j)
            for (int k = 0; k < 3; ++k) {
                st.m[0][t].fill(0); st.m[1][t].fill(0); st.m[2][t].fill(0);
                st.m[0][t][3 * i + j] = 1;
                st.m[1][t][3 * j + k] = 1;
                st.m[2][t][3 * i + k] = 1;
                ++t;
            }
    st.upd_all();
    return st;
}

static bool verify_z(const ZState& st) {
    int acc[729] = {};
    for (int t = 0; t < st.r; ++t) {
        for (int i = 0; i < 9; ++i) {
            int ui = st.m[0][t][i]; if (!ui) continue;
            for (int j = 0; j < 9; ++j) {
                int vj = st.m[1][t][j]; if (!vj) continue;
                int uv = ui * vj, bij = i * 81 + j * 9;
                for (int k = 0; k < 9; ++k) {
                    int wk = st.m[2][t][k];
                    if (wk) acc[bij + k] += uv * wk;
                }
            }
        }
    }
    for (int i = 0; i < 9; ++i) {
        int i0 = i / 3, i1 = i % 3;
        for (int j = 0; j < 9; ++j) {
            int j0 = j / 3, j1 = j % 3;
            bool match = (i1 == j0);
            int tk = 3 * i0 + j1, bij = i * 81 + j * 9;
            for (int k = 0; k < 9; ++k) {
                if (acc[bij + k] != ((match && k == tk) ? 1 : 0)) return false;
            }
        }
    }
    return true;
}

static int reduce_z(ZState& st, int ma) {
    int red = 0;
    bool ch = true;
    while (ch) {
        ch = false;
        for (int t = st.r - 1; t >= 0; --t) {
            if (is_zero(st.m[0][t]) || is_zero(st.m[1][t]) || is_zero(st.m[2][t])) {
                st.rem(t);
                ++red;
                ch = true;
            }
        }
        for (int i = 0; i < st.r && !ch; ++i) {
            for (int j = i + 1; j < st.r; ++j) {
                int mc = 0, ml = 0, sp = 1;
                for (int l = 0; l < 3; ++l) {
                    if (st.ch[l][i] != st.ch[l][j]) { ml = l; continue; }
                    int sg = prop_sign_z(st.m[l][i], st.m[l][j]);
                    if (sg) { ++mc; sp *= sg; } else ml = l;
                }
                if (mc >= 2) {
                    int l = (mc == 3) ? 0 : ml;
                    Row nr; bool z = false; int nbd = 0;
                    if (add_z(st.m[l][i], st.m[l][j], sp, ma, nr, z, nbd)) {
                        st.rem(j);
                        if (z) { st.rem(i); red += 2; }
                        else { st.m[l][i] = nr; st.nb_total += nbd; st.upd(l, i); ++red; }
                        ch = true;
                        break;
                    }
                }
            }
        }
    }
    return red;
}

struct ZMove { uint8_t l, x, y; int8_t s; Row na, nb; int nbd; };

static int enum_z_moves(const ZState& st, int ma, int nb_cap, ZMove* buf, int max_buf) {
    int cnt = 0;
    for (int l = 0; l < 3; ++l) {
        int a = (l + 1) % 3, b = (l + 2) % 3;
        for (int i = 0; i < st.r; ++i) {
            for (int j = i + 1; j < st.r; ++j) {
                if (st.ch[l][i] != st.ch[l][j]) continue;
                int bsg = prop_sign_z(st.m[l][i], st.m[l][j]);
                if (!bsg) continue;
                for (int dir = 0; dir < 2; ++dir) {
                    int x = dir ? j : i, y = dir ? i : j;
                    for (int s = -1; s <= 1; s += 2) {
                        Row na, nb; bool za = false, zb = false; int da = 0, db = 0;
                        if (!add_z(st.m[a][x], st.m[a][y], s, ma, na, za, da)) continue;
                        if (!add_z(st.m[b][y], st.m[b][x], -s * bsg, ma, nb, zb, db)) continue;
                        if (st.nb_total + da + db > nb_cap) continue;
                        if (cnt < max_buf) {
                            buf[cnt++] = ZMove{static_cast<uint8_t>(l), static_cast<uint8_t>(x),
                                               static_cast<uint8_t>(y), static_cast<int8_t>(s), na, nb, da + db};
                        }
                    }
                }
            }
        }
    }
    return cnt;
}

static int mod2_zero_rows_z(const ZState& st) {
    int zc = 0;
    for (int l = 0; l < 3; ++l)
        for (int t = 0; t < st.r; ++t) {
            bool any_odd = false;
            for (int i = 0; i < 9; ++i) if (st.m[l][t][i] & 1) { any_odd = true; break; }
            if (!any_odd) ++zc;
        }
    return zc;
}

static int sum_d_z(const ZState& st) {
    int tot = 0;
    for (int l = 0; l < 3; ++l) {
        std::vector<Row> u;
        u.reserve(st.r);
        for (int t = 0; t < st.r; ++t) {
            Row rw = st.m[l][t];
            int s = row_sign(rw);
            if (s < 0) for (int i = 0; i < 9; ++i) rw[i] = static_cast<int8_t>(-rw[i]);
            u.push_back(rw);
        }
        std::sort(u.begin(), u.end());
        int cnt = (st.r > 0) ? 1 : 0;
        for (int t = 1; t < st.r; ++t) if (u[t] != u[t - 1]) ++cnt;
        tot += cnt;
    }
    return tot;
}

/* ---------- Exact F_2 BFS + GL_3(F_2)^3 std_floor screener ---------- */
struct Node23 { uint32_t t[R23]; };

struct ScreenResult {
    bool valid = false;
    uint64_t comp_hash = 0;
    int comp_size = 0;
    bool capped = false;
    int min_d_f2 = 999;
    int min_std_fl_f2 = 999;
};

struct Screener {
    std::vector<Node23> nodes;
    std::vector<int> htab;
    int8_t r1_bit[512]{};
    uint8_t basis_vecs[28][3]{};
    uint8_t dual_vecs[28][3]{};
    int num_bases = 0;
    uint64_t pm_UV[28][28]{};
    uint64_t pm_UW[28][28]{};

    Screener() : nodes(BFS_MAX_NODES), htab(BFS_HASH_SIZE, -1) {
        std::memset(r1_bit, -1, sizeof(r1_bit));
        for (int r = 1; r <= 7; ++r) {
            for (int c = 1; c <= 7; ++c) {
                uint16_t m = 0;
                for (int i = 0; i < 3; ++i)
                    if ((r >> i) & 1)
                        for (int j = 0; j < 3; ++j)
                            if ((c >> j) & 1)
                                m |= static_cast<uint16_t>(1u << (3 * i + j));
                r1_bit[m] = static_cast<int8_t>((r - 1) * 7 + (c - 1));
            }
        }
        for (int a = 1; a <= 7; ++a)
            for (int b = a + 1; b <= 7; ++b)
                for (int c = b + 1; c <= 7; ++c)
                    if ((a ^ b) != c) {
                        basis_vecs[num_bases][0] = static_cast<uint8_t>(a);
                        basis_vecs[num_bases][1] = static_cast<uint8_t>(b);
                        basis_vecs[num_bases][2] = static_cast<uint8_t>(c);
                        for (int j = 0; j < 3; ++j)
                            for (int d = 1; d <= 7; ++d) {
                                bool ok = true;
                                for (int i = 0; i < 3; ++i) {
                                    if ((__builtin_popcount(basis_vecs[num_bases][i] & d) & 1) != (i == j)) {
                                        ok = false;
                                        break;
                                    }
                                }
                                if (ok) { dual_vecs[num_bases][j] = static_cast<uint8_t>(d); break; }
                            }
                        ++num_bases;
                    }
        for (int u = 0; u < 28; ++u)
            for (int v = 0; v < 28; ++v) {
                uint64_t mUV = 0, mUW = 0;
                for (int i = 0; i < 3; ++i)
                    for (int j = 0; j < 3; ++j) {
                        mUV |= 1ULL << ((basis_vecs[u][i] - 1) * 7 + (dual_vecs[v][j] - 1));
                        mUW |= 1ULL << ((dual_vecs[u][i] - 1) * 7 + (basis_vecs[v][j] - 1));
                    }
                pm_UV[u][v] = mUV;
                pm_UW[u][v] = mUW;
            }
    }

    static inline uint32_t pack_t(uint16_t a, uint16_t b, uint16_t c) {
        return (static_cast<uint32_t>(a) << 18) | (static_cast<uint32_t>(b) << 9) | static_cast<uint32_t>(c);
    }
    static inline void sort_node(Node23& n) {
        for (int i = 1; i < R23; ++i) {
            uint32_t k = n.t[i];
            int j = i - 1;
            while (j >= 0 && n.t[j] > k) { n.t[j + 1] = n.t[j]; --j; }
            n.t[j + 1] = k;
        }
    }
    static inline uint64_t hash_node(const Node23& n) {
        uint64_t h = 0xcbf29ce484222325ULL;
        for (int i = 0; i < R23; ++i) { h ^= n.t[i]; h *= 0x100000001b3ULL; }
        h ^= h >> 30; h *= 0xbf58476d1ce4e5b9ULL;
        h ^= h >> 27; h *= 0x94d049bb133111ebULL;
        h ^= h >> 31;
        return h;
    }
    inline int ht_insert(const Node23& n, int count) {
        uint64_t h = hash_node(n);
        size_t idx = static_cast<size_t>(h) & BFS_HASH_MASK;
        while (htab[idx] != -1) {
            if (std::memcmp(nodes[htab[idx]].t, n.t, sizeof(n.t)) == 0) return 0;
            idx = (idx + 1) & BFS_HASH_MASK;
        }
        if (count >= BFS_MAX_NODES) return -1;
        nodes[count] = n;
        htab[idx] = count;
        return 1;
    }

    ScreenResult screen(const F2State& st) {
        ScreenResult res;
        if (st.r != R23 || !verify_f2(st)) return res;
        res.valid = true;

        Node23 seed;
        for (int i = 0; i < R23; ++i) seed.t[i] = pack_t(st.m[0][i], st.m[1][i], st.m[2][i]);
        sort_node(seed);
        std::fill(htab.begin(), htab.end(), -1);
        ht_insert(seed, 0);
        int qtail = 1;
        bool capped = false;
        uint64_t comp_min_h = hash_node(seed);

        for (int qhead = 0; qhead < qtail && !capped; ++qhead) {
            const Node23 cur = nodes[qhead];
            uint16_t leg[3][R23];
            for (int t = 0; t < R23; ++t) {
                leg[0][t] = static_cast<uint16_t>((cur.t[t] >> 18) & 511u);
                leg[1][t] = static_cast<uint16_t>((cur.t[t] >> 9) & 511u);
                leg[2][t] = static_cast<uint16_t>(cur.t[t] & 511u);
            }
            for (int l = 0; l < 3 && !capped; ++l)
                for (int i = 0; i < R23 && !capped; ++i)
                    for (int j = i + 1; j < R23 && !capped; ++j) {
                        if (leg[l][i] != leg[l][j]) continue;
                        int a = (l + 1) % 3, b = (l + 2) % 3;
                        for (int dir = 0; dir < 2; ++dir) {
                            int x = dir ? j : i, y = dir ? i : j;
                            uint16_t na = static_cast<uint16_t>(leg[a][x] ^ leg[a][y]);
                            uint16_t nb = static_cast<uint16_t>(leg[b][y] ^ leg[b][x]);
                            if (!na || !nb) continue;
                            Node23 nx = cur;
                            uint16_t lv[3][2] = {
                                {leg[0][x], leg[0][y]}, {leg[1][x], leg[1][y]}, {leg[2][x], leg[2][y]}
                            };
                            lv[a][0] = na; lv[b][1] = nb;
                            nx.t[x] = pack_t(lv[0][0], lv[1][0], lv[2][0]);
                            nx.t[y] = pack_t(lv[0][1], lv[1][1], lv[2][1]);
                            sort_node(nx);
                            int ins = ht_insert(nx, qtail);
                            if (ins == 1) {
                                uint64_t nh = hash_node(nx);
                                if (nh < comp_min_h) comp_min_h = nh;
                                ++qtail;
                            } else if (ins == -1) {
                                capped = true;
                                break;
                            }
                        }
                    }
        }
        res.comp_hash = comp_min_h;
        res.comp_size = qtail;
        res.capped = capped;

        for (int idx = 0; idx < qtail; ++idx) {
            uint16_t leg[3][R23];
            uint64_t r1m[3] = {0, 0, 0};
            int dsum = 0;
            for (int t = 0; t < R23; ++t) {
                leg[0][t] = static_cast<uint16_t>((nodes[idx].t[t] >> 18) & 511u);
                leg[1][t] = static_cast<uint16_t>((nodes[idx].t[t] >> 9) & 511u);
                leg[2][t] = static_cast<uint16_t>(nodes[idx].t[t] & 511u);
            }
            for (int l = 0; l < 3; ++l) {
                uint16_t u[R23];
                std::memcpy(u, leg[l], sizeof(u));
                std::sort(u, u + R23);
                int cnt = 0;
                for (int t = 0; t < R23; ++t) {
                    if (t == 0 || u[t] != u[t - 1]) {
                        ++cnt;
                        int8_t b = r1_bit[u[t]];
                        if (b >= 0) r1m[l] |= (1ULL << b);
                    }
                }
                dsum += cnt;
            }
            if (dsum < res.min_d_f2) res.min_d_f2 = dsum;
            int eA[28][28], eB[28][28], eC[28][28];
            int best_eA = 0, best_eB = 0, best_eC = 0;
            for (int u = 0; u < 28; ++u)
                for (int v = 0; v < 28; ++v) {
                    int ca = __builtin_popcountll(r1m[0] & pm_UW[u][v]);
                    int cb = __builtin_popcountll(r1m[1] & pm_UW[u][v]);
                    int cc = __builtin_popcountll(r1m[2] & pm_UV[u][v]);
                    eA[u][v] = ca; if (ca > best_eA) best_eA = ca;
                    eB[u][v] = cb; if (cb > best_eB) best_eB = cb;
                    eC[u][v] = cc; if (cc > best_eC) best_eC = cc;
                }
            if (14 + dsum - (best_eA + best_eB + best_eC) >= res.min_std_fl_f2) continue;
            for (int u = 0; u < 28; ++u)
                for (int v = 0; v < 28; ++v) {
                    int base = 14 + dsum - eA[u][v];
                    if (base - (best_eB + best_eC) >= res.min_std_fl_f2) continue;
                    for (int w = 0; w < 28; ++w) {
                        int fl = base - (eB[v][w] + eC[u][w]);
                        if (fl < res.min_std_fl_f2) res.min_std_fl_f2 = fl;
                    }
                }
        }
        return res;
    }
};

/* ---------- Filesystem & MV Protocol v1 Helpers ---------- */
static bool mkdir_p(const std::string& path) {
    if (path.empty()) return false;
    std::string cur;
    for (size_t i = 0; i < path.size(); ++i) {
        cur.push_back(path[i]);
        if (path[i] == '/' || i + 1 == path.size()) {
            if (cur == "/") continue;
            if (::mkdir(cur.c_str(), 0755) != 0 && errno != EEXIST) return false;
        }
    }
    return true;
}

static bool fsync_dir(const std::string& dir) {
    int dfd = ::open(dir.c_str(), O_RDONLY | O_DIRECTORY);
    if (dfd < 0) return false;
    int rc = ::fsync(dfd);
    ::close(dfd);
    return rc == 0;
}

static std::string json_escape(const std::string& s) {
    std::string out;
    out.reserve(s.size() + 8);
    for (unsigned char c : s) {
        switch (c) {
            case '"': out += "\\\""; break;
            case '\\': out += "\\\\"; break;
            case '\b': out += "\\b"; break;
            case '\f': out += "\\f"; break;
            case '\n': out += "\\n"; break;
            case '\r': out += "\\r"; break;
            case '\t': out += "\\t"; break;
            default:
                if (c < 0x20) {
                    char buf[8];
                    std::snprintf(buf, sizeof(buf), "\\u%04x", c);
                    out += buf;
                } else {
                    out.push_back(static_cast<char>(c));
                }
        }
    }
    return out;
}

static std::string utc_now_rfc3339() {
    using namespace std::chrono;
    auto now = system_clock::now();
    auto ms = duration_cast<milliseconds>(now.time_since_epoch()) % 1000;
    std::time_t tt = system_clock::to_time_t(now);
    std::tm tm{};
    gmtime_r(&tt, &tm);
    char buf[80];
    std::snprintf(buf, sizeof(buf), "%04d-%02d-%02dT%02d:%02d:%02d.%03lldZ",
                  tm.tm_year + 1900, tm.tm_mon + 1, tm.tm_mday,
                  tm.tm_hour, tm.tm_min, tm.tm_sec,
                  static_cast<long long>(ms.count()));
    return buf;
}

static std::string gen_uuid_v4() {
    uint8_t b[16]{};
    int fd = ::open("/dev/urandom", O_RDONLY);
    if (fd >= 0) {
        ssize_t n = 0;
        while (n < 16) {
            ssize_t r = ::read(fd, b + n, static_cast<size_t>(16 - n));
            if (r <= 0) break;
            n += r;
        }
        ::close(fd);
    } else {
        uint64_t t = static_cast<uint64_t>(std::chrono::steady_clock::now().time_since_epoch().count());
        Rng r(t ^ static_cast<uint64_t>(::getpid()));
        uint64_t x = r.next(), y = r.next();
        std::memcpy(b, &x, 8);
        std::memcpy(b + 8, &y, 8);
    }
    b[6] = static_cast<uint8_t>((b[6] & 0x0f) | 0x40);
    b[8] = static_cast<uint8_t>((b[8] & 0x3f) | 0x80);
    char buf[80];
    std::snprintf(buf, sizeof(buf),
                  "%02x%02x%02x%02x-%02x%02x-%02x%02x-%02x%02x-%02x%02x%02x%02x%02x%02x",
                  b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
                  b[8], b[9], b[10], b[11], b[12], b[13], b[14], b[15]);
    return buf;
}

static bool write_immutable_json(const std::string& dir, const std::string& final_name, const std::string& body, std::string& err) {
    if (body.size() > 1048576) { err = "payload exceeds 1 MiB limit"; return false; }
    std::string final_path = dir + "/" + final_name;
    std::string tmp_path = dir + "/." + final_name + "." + std::to_string(::getpid()) + "." + gen_uuid_v4() + ".tmp";
    int fd = ::open(tmp_path.c_str(), O_WRONLY | O_CREAT | O_EXCL | O_CLOEXEC, 0644);
    if (fd < 0) { err = std::string("open tmp failed: ") + std::strerror(errno); return false; }
    size_t off = 0;
    while (off < body.size()) {
        ssize_t w = ::write(fd, body.data() + off, body.size() - off);
        if (w <= 0) {
            if (w < 0 && errno == EINTR) continue;
            err = std::string("write tmp failed: ") + std::strerror(errno);
            ::close(fd); ::unlink(tmp_path.c_str()); return false;
        }
        off += static_cast<size_t>(w);
    }
    if (::fsync(fd) != 0) { err = std::string("fsync tmp failed: ") + std::strerror(errno); ::close(fd); ::unlink(tmp_path.c_str()); return false; }
    ::close(fd);
    long rc = ::syscall(SYS_renameat2, AT_FDCWD, tmp_path.c_str(), AT_FDCWD, final_path.c_str(), RENAME_NOREPLACE);
    if (rc != 0) { err = std::string("renameat2 failed: ") + std::strerror(errno); ::unlink(tmp_path.c_str()); return false; }
    if (!fsync_dir(dir)) { err = std::string("fsync dir failed: ") + std::strerror(errno); return false; }
    return true;
}

static bool valid_id(const std::string& id) {
    if (id.empty() || id.size() > 80) return false;
    for (unsigned char c : id) {
        if (!((c >= 'A' && c <= 'Z') || (c >= 'a' && c <= 'z') || (c >= '0' && c <= '9') || c == '-' || c == '_'))
            return false;
    }
    return true;
}

static bool file_exists(const std::string& p) {
    struct stat st{};
    return ::stat(p.c_str(), &st) == 0;
}

static std::string build_definition_json(const std::string& exp_id, const std::string& session_id) {
    std::ostringstream o;
    o << "{\n"
      << "  \"protocol_version\": 1,\n"
      << "  \"experiment_id\": \"" << json_escape(exp_id) << "\",\n"
      << "  \"version\": 1,\n"
      << "  \"title\": \"T_{3,3,3} direct Z 27 to 23 frontier\",\n"
      << "  \"description\": \"Direct rank-27 to rank-23 valid-flip walks over Z combining ternary {-1,0,1} (192k) and bounded non-binary [-2,2] (nb_cap=8, 96k) with exact 729/729 Z verification and off-hot-path F_2 BFS and GL_3(F_2)^3 screening.\"";
    if (!session_id.empty() && valid_id(session_id)) {
        o << ",\n  \"session\": {\n"
          << "    \"id\": \"" << json_escape(session_id) << "\",\n"
          << "    \"title\": \"matmul3x3-frontier direct Z 27 to 23\",\n"
          << "    \"group_id\": \"z27-direct\",\n"
          << "    \"group_title\": \"Direct Z 27 to 23 walks\"\n"
          << "  }";
    }
    o << ",\n"
      << "  \"datasets\": [\n"
      << "    {\n"
      << "      \"id\": \"progress\",\n"
      << "      \"mode\": \"append\",\n"
      << "      \"dimensions\": [\n"
      << "        {\"id\": \"time\", \"type\": \"time\", \"domain\": \"temporal\"},\n"
      << "        {\"id\": \"elapsed_s\", \"type\": \"number\", \"domain\": \"continuous\", \"min\": 0, \"max\": null, \"unit\": \"s\", \"precision\": 1},\n"
      << "        {\"id\": \"tern_walks\", \"type\": \"integer\", \"domain\": \"discrete\", \"min\": 0, \"max\": null, \"quantization\": 1},\n"
      << "        {\"id\": \"tern_hits23\", \"type\": \"integer\", \"domain\": \"discrete\", \"min\": 0, \"max\": null, \"quantization\": 1},\n"
      << "        {\"id\": \"z_walks\", \"type\": \"integer\", \"domain\": \"discrete\", \"min\": 0, \"max\": null, \"quantization\": 1},\n"
      << "        {\"id\": \"z_hits23\", \"type\": \"integer\", \"domain\": \"discrete\", \"min\": 0, \"max\": null, \"quantization\": 1},\n"
      << "        {\"id\": \"distinct_comps\", \"type\": \"integer\", \"domain\": \"discrete\", \"min\": 0, \"max\": null, \"quantization\": 1},\n"
      << "        {\"id\": \"d60_comps\", \"type\": \"integer\", \"domain\": \"discrete\", \"min\": 0, \"max\": null, \"quantization\": 1},\n"
      << "        {\"id\": \"alerts\", \"type\": \"integer\", \"domain\": \"discrete\", \"min\": 0, \"max\": null, \"quantization\": 1},\n"
      << "        {\"id\": \"mod2z_hits\", \"type\": \"integer\", \"domain\": \"discrete\", \"min\": 0, \"max\": null, \"quantization\": 1},\n"
      << "        {\"id\": \"min_d_z\", \"type\": \"integer\", \"domain\": \"discrete\", \"min\": 1, \"max\": 69, \"quantization\": 1, \"nullable\": true},\n"
      << "        {\"id\": \"min_d_f2\", \"type\": \"integer\", \"domain\": \"discrete\", \"min\": 1, \"max\": 69, \"quantization\": 1, \"nullable\": true},\n"
      << "        {\"id\": \"max_comp_size\", \"type\": \"integer\", \"domain\": \"discrete\", \"min\": 1, \"max\": null, \"quantization\": 1, \"nullable\": true},\n"
      << "        {\"id\": \"tern_hits_per_min\", \"type\": \"number\", \"domain\": \"continuous\", \"min\": 0, \"max\": null, \"unit\": \"hits/min\", \"precision\": 1, \"nullable\": true},\n"
      << "        {\"id\": \"z_hits_per_min\", \"type\": \"number\", \"domain\": \"continuous\", \"min\": 0, \"max\": null, \"unit\": \"hits/min\", \"precision\": 1, \"nullable\": true},\n"
      << "        {\"id\": \"queue_depth\", \"type\": \"integer\", \"domain\": \"discrete\", \"min\": 0, \"max\": null, \"quantization\": 1},\n"
      << "        {\"id\": \"queue_drops\", \"type\": \"integer\", \"domain\": \"discrete\", \"min\": 0, \"max\": null, \"quantization\": 1}\n"
      << "      ]\n"
      << "    },\n"
      << "    {\n"
      << "      \"id\": \"size_dist\",\n"
      << "      \"mode\": \"snapshot\",\n"
      << "      \"dimensions\": [\n"
      << "        {\"id\": \"size_bucket\", \"type\": \"string\", \"domain\": \"categorical\", \"label\": \"Component size\"},\n"
      << "        {\"id\": \"count\", \"type\": \"integer\", \"domain\": \"discrete\", \"min\": 0, \"max\": null, \"quantization\": 1},\n"
      << "        {\"id\": \"min_d_f2\", \"type\": \"integer\", \"domain\": \"discrete\", \"min\": 1, \"max\": 69, \"quantization\": 1},\n"
      << "        {\"id\": \"min_fl_f2\", \"type\": \"integer\", \"domain\": \"discrete\", \"min\": 1, \"max\": 69, \"quantization\": 1}\n"
      << "      ]\n"
      << "    },\n"
      << "    {\n"
      << "      \"id\": \"rank_hist\",\n"
      << "      \"mode\": \"snapshot\",\n"
      << "      \"dimensions\": [\n"
      << "        {\"id\": \"rank\", \"type\": \"integer\", \"domain\": \"discrete\", \"min\": 1, \"max\": 27, \"quantization\": 1},\n"
      << "        {\"id\": \"tern_walks\", \"type\": \"integer\", \"domain\": \"discrete\", \"min\": 0, \"max\": null, \"quantization\": 1},\n"
      << "        {\"id\": \"z_walks\", \"type\": \"integer\", \"domain\": \"discrete\", \"min\": 0, \"max\": null, \"quantization\": 1}\n"
      << "      ]\n"
      << "    },\n"
      << "    {\n"
      << "      \"id\": \"config\",\n"
      << "      \"mode\": \"snapshot\",\n"
      << "      \"dimensions\": [\n"
      << "        {\"id\": \"param\", \"type\": \"string\", \"domain\": \"categorical\"},\n"
      << "        {\"id\": \"value\", \"type\": \"string\", \"domain\": \"categorical\"}\n"
      << "      ]\n"
      << "    }\n"
      << "  ],\n"
      << "  \"widgets\": [\n"
      << "    {\"id\": \"kpi_tern_hits\", \"title\": \"Ternary hits (r=23)\", \"kind\": \"kpi\", \"datasets\": [\"progress\"], \"field\": \"tern_hits23\", \"reduce\": \"last\"},\n"
      << "    {\"id\": \"kpi_z_hits\", \"title\": \"Non-binary Z hits (r=23)\", \"kind\": \"kpi\", \"datasets\": [\"progress\"], \"field\": \"z_hits23\", \"reduce\": \"last\"},\n"
      << "    {\"id\": \"kpi_distinct\", \"title\": \"Distinct raw F_2 comps\", \"kind\": \"kpi\", \"datasets\": [\"progress\"], \"field\": \"distinct_comps\", \"reduce\": \"last\"},\n"
      << "    {\"id\": \"kpi_alerts\", \"title\": \"Alerts\", \"kind\": \"kpi\", \"datasets\": [\"progress\"], \"field\": \"alerts\", \"reduce\": \"last\"},\n"
      << "    {\"id\": \"kpi_min_dz\", \"title\": \"Best d_Z\", \"kind\": \"kpi\", \"datasets\": [\"progress\"], \"field\": \"min_d_z\", \"reduce\": \"last\"},\n"
      << "    {\"id\": \"kpi_min_df2\", \"title\": \"Best d_F2\", \"kind\": \"kpi\", \"datasets\": [\"progress\"], \"field\": \"min_d_f2\", \"reduce\": \"last\"},\n"
      << "    {\"id\": \"kpi_d60\", \"title\": \"d_F2=60 comps\", \"kind\": \"kpi\", \"datasets\": [\"progress\"], \"field\": \"d60_comps\", \"reduce\": \"last\"},\n"
      << "    {\"id\": \"kpi_mod2z\", \"title\": \"mod2 zero-row hits\", \"kind\": \"kpi\", \"datasets\": [\"progress\"], \"field\": \"mod2z_hits\", \"reduce\": \"last\"},\n"
      << "    {\n"
      << "      \"id\": \"chart_rates\",\n"
      << "      \"title\": \"Verified rank-23 hit rates (lifetime cumulative)\",\n"
      << "      \"kind\": \"chart\",\n"
      << "      \"datasets\": [\"progress\"],\n"
      << "      \"option\": {\n"
      << "        \"xAxis\": {\"type\": \"time\"},\n"
      << "        \"yAxis\": [\n"
      << "          {\"name\": \"Ternary hits/min\", \"type\": \"value\", \"min\": 0, \"position\": \"left\"},\n"
      << "          {\"name\": \"Non-binary Z hits/min\", \"type\": \"value\", \"min\": 0, \"position\": \"right\"}\n"
      << "        ],\n"
      << "        \"series\": [\n"
      << "          {\"name\": \"Ternary hits/min\", \"type\": \"line\", \"showSymbol\": false, \"yAxisIndex\": 0, \"encode\": {\"x\": \"time\", \"y\": \"tern_hits_per_min\"}},\n"
      << "          {\"name\": \"Non-binary Z hits/min\", \"type\": \"line\", \"showSymbol\": false, \"yAxisIndex\": 1, \"encode\": {\"x\": \"time\", \"y\": \"z_hits_per_min\"}}\n"
      << "        ]\n"
      << "      }\n"
      << "    },\n"
      << "    {\n"
      << "      \"id\": \"chart_frontier\",\n"
      << "      \"title\": \"Frontier bounds vs known ceiling (d=60, size=13248)\",\n"
      << "      \"kind\": \"chart\",\n"
      << "      \"datasets\": [\"progress\"],\n"
      << "      \"option\": {\n"
      << "        \"xAxis\": {\"type\": \"time\"},\n"
      << "        \"yAxis\": [\n"
      << "          {\"name\": \"min d\", \"type\": \"value\", \"scale\": true, \"minInterval\": 1, \"position\": \"left\"},\n"
      << "          {\"name\": \"Max comp size\", \"type\": \"log\", \"min\": 1, \"position\": \"right\"}\n"
      << "        ],\n"
      << "        \"series\": [\n"
      << "          {\"name\": \"Best d_Z\", \"type\": \"line\", \"step\": \"end\", \"showSymbol\": false, \"yAxisIndex\": 0, \"encode\": {\"x\": \"time\", \"y\": \"min_d_z\"}},\n"
      << "          {\"name\": \"Best d_F2\", \"type\": \"line\", \"step\": \"end\", \"showSymbol\": false, \"yAxisIndex\": 0, \"encode\": {\"x\": \"time\", \"y\": \"min_d_f2\"}, \"markLine\": {\"data\": [{\"yAxis\": 59, \"name\": \"Target at most 59\"}]}},\n"
      << "          {\"name\": \"Max comp size\", \"type\": \"line\", \"step\": \"end\", \"showSymbol\": false, \"yAxisIndex\": 1, \"encode\": {\"x\": \"time\", \"y\": \"max_comp_size\"}, \"markLine\": {\"data\": [{\"yAxis\": 13248, \"name\": \"Known max\"}]}}\n"
      << "        ]\n"
      << "      }\n"
      << "    },\n"
      << "    {\n"
      << "      \"id\": \"chart_backlog\",\n"
      << "      \"title\": \"Screener queue depth and distinct F_2 comps\",\n"
      << "      \"kind\": \"chart\",\n"
      << "      \"datasets\": [\"progress\"],\n"
      << "      \"option\": {\n"
      << "        \"xAxis\": {\"type\": \"time\"},\n"
      << "        \"yAxis\": [\n"
      << "          {\"name\": \"Queue depth\", \"type\": \"value\", \"min\": 0, \"minInterval\": 1, \"position\": \"left\"},\n"
      << "          {\"name\": \"Distinct comps\", \"type\": \"value\", \"min\": 0, \"minInterval\": 1, \"position\": \"right\"}\n"
      << "        ],\n"
      << "        \"series\": [\n"
      << "          {\"name\": \"Queue depth\", \"type\": \"line\", \"showSymbol\": false, \"yAxisIndex\": 0, \"encode\": {\"x\": \"time\", \"y\": \"queue_depth\"}},\n"
      << "          {\"name\": \"Distinct raw comps\", \"type\": \"line\", \"showSymbol\": false, \"yAxisIndex\": 1, \"encode\": {\"x\": \"time\", \"y\": \"distinct_comps\"}}\n"
      << "        ]\n"
      << "      }\n"
      << "    },\n"
      << "    {\n"
      << "      \"id\": \"chart_size_dist\",\n"
      << "      \"title\": \"Component size distribution and min d_F2\",\n"
      << "      \"kind\": \"chart\",\n"
      << "      \"datasets\": [\"size_dist\"],\n"
      << "      \"option\": {\n"
      << "        \"xAxis\": {\"type\": \"category\", \"name\": \"Comp size\"},\n"
      << "        \"yAxis\": [\n"
      << "          {\"name\": \"Count\", \"type\": \"value\", \"min\": 0, \"minInterval\": 1, \"position\": \"left\"},\n"
      << "          {\"name\": \"min d_F2\", \"type\": \"value\", \"scale\": true, \"minInterval\": 1, \"position\": \"right\"}\n"
      << "        ],\n"
      << "        \"series\": [\n"
      << "          {\"name\": \"Raw comps\", \"type\": \"bar\", \"yAxisIndex\": 0, \"encode\": {\"x\": \"size_bucket\", \"y\": \"count\"}},\n"
      << "          {\"name\": \"min d_F2\", \"type\": \"line\", \"yAxisIndex\": 1, \"encode\": {\"x\": \"size_bucket\", \"y\": \"min_d_f2\"}}\n"
      << "        ]\n"
      << "      }\n"
      << "    },\n"
      << "    {\n"
      << "      \"id\": \"chart_rank_hist\",\n"
      << "      \"title\": \"Best rank reached per walk\",\n"
      << "      \"kind\": \"chart\",\n"
      << "      \"datasets\": [\"rank_hist\"],\n"
      << "      \"option\": {\n"
      << "        \"xAxis\": {\"type\": \"category\", \"name\": \"Best rank\"},\n"
      << "        \"yAxis\": {\"name\": \"Walks\", \"type\": \"value\", \"min\": 0, \"minInterval\": 1},\n"
      << "        \"series\": [\n"
      << "          {\"name\": \"Ternary walks\", \"type\": \"bar\", \"encode\": {\"x\": \"rank\", \"y\": \"tern_walks\"}},\n"
      << "          {\"name\": \"Non-binary Z walks\", \"type\": \"bar\", \"encode\": {\"x\": \"rank\", \"y\": \"z_walks\"}}\n"
      << "        ]\n"
      << "      }\n"
      << "    },\n"
      << "    {\"id\": \"table_size_dist\", \"title\": \"Component size summary\", \"kind\": \"table\", \"datasets\": [\"size_dist\"]},\n"
      << "    {\"id\": \"table_config\", \"title\": \"Run configuration\", \"kind\": \"table\", \"datasets\": [\"config\"]}\n"
      << "  ],\n"
      << "  \"layout\": [\n"
      << "    {\n"
      << "      \"title\": \"Overview\",\n"
      << "      \"panels\": [\n"
      << "        {\"title\": \"Hits & coverage\", \"columns\": 4, \"widgets\": [\"kpi_tern_hits\", \"kpi_z_hits\", \"kpi_distinct\", \"kpi_alerts\"]},\n"
      << "        {\"title\": \"Best bounds\", \"columns\": 4, \"widgets\": [\"kpi_min_dz\", \"kpi_min_df2\", \"kpi_d60\", \"kpi_mod2z\"]},\n"
      << "        {\"title\": \"Discovery rates\", \"columns\": 1, \"widgets\": [\"chart_rates\"]}\n"
      << "      ]\n"
      << "    },\n"
      << "    {\n"
      << "      \"title\": \"Frontier & Distributions\",\n"
      << "      \"panels\": [\n"
      << "        {\"title\": \"Bounds & screener\", \"columns\": 2, \"widgets\": [\"chart_frontier\", \"chart_backlog\"]},\n"
      << "        {\"title\": \"Size & rank histograms\", \"columns\": 2, \"widgets\": [\"chart_size_dist\", \"chart_rank_hist\"]},\n"
      << "        {\"title\": \"Tables\", \"columns\": 2, \"widgets\": [\"table_size_dist\", \"table_config\"]}\n"
      << "      ]\n"
      << "    }\n"
      << "  ]\n"
      << "}\n";
    return o.str();
}

struct HitItem {
    bool is_z = false;
    F2State f2;
    int r = 0;
    int d_z = 999;
    int nb = 0;
    int mod2z = 0;
    uint64_t walk = 0;
    uint64_t wseed = 0;
    std::string model_json;
};

struct SizeAgg {
    int count = 0;
    int min_d = 999;
    int min_fl = 999;
};

static std::string fmt_t_model_json(const TState& st) {
    std::ostringstream os;
    os << "[";
    for (int l = 0; l < 3; ++l) {
        if (l) os << ",";
        os << "[";
        for (int t = 0; t < st.r; ++t) {
            if (t) os << ",";
            os << "[";
            for (int i = 0; i < 9; ++i) {
                if (i) os << ",";
                os << (((st.m[l][t].p >> i) & 1) - ((st.m[l][t].n >> i) & 1));
            }
            os << "]";
        }
        os << "]";
    }
    os << "]";
    return os.str();
}

static std::string fmt_z_model_json(const ZState& st) {
    std::ostringstream os;
    os << "[";
    for (int l = 0; l < 3; ++l) {
        if (l) os << ",";
        os << "[";
        for (int t = 0; t < st.r; ++t) {
            if (t) os << ",";
            os << "[";
            for (int i = 0; i < 9; ++i) {
                if (i) os << ",";
                os << static_cast<int>(st.m[l][t][i]);
            }
            os << "]";
        }
        os << "]";
    }
    os << "]";
    return os.str();
}

int main(int argc, char** argv) {
    int seconds = 900;
    int tern_threads = 12;
    int tern_steps = 192000;
    int z_threads = 4;
    int z_steps = 96000;
    int nb_cap = 8;
    int ma = 2;
    int cadence = 30;
    uint64_t seed_off = 2026122399ULL;
    std::string exp_id;
    std::string out_dir;
    std::string self_check_c4096;
    bool telemetry_on = true;

    for (int i = 1; i < argc; ++i) {
        std::string a = argv[i];
        auto need = [&](const char* name) -> std::string {
            if (i + 1 >= argc) { std::cerr << "Missing value for " << name << "\n"; std::exit(2); }
            return argv[++i];
        };
        if (a == "--seconds") seconds = std::atoi(need("--seconds").c_str());
        else if (a == "--tern-threads") tern_threads = std::atoi(need("--tern-threads").c_str());
        else if (a == "--tern-steps") tern_steps = std::atoi(need("--tern-steps").c_str());
        else if (a == "--z-threads") z_threads = std::atoi(need("--z-threads").c_str());
        else if (a == "--z-steps") z_steps = std::atoi(need("--z-steps").c_str());
        else if (a == "--nb-cap") nb_cap = std::atoi(need("--nb-cap").c_str());
        else if (a == "--ma") ma = std::atoi(need("--ma").c_str());
        else if (a == "--cadence") cadence = std::atoi(need("--cadence").c_str());
        else if (a == "--seed") seed_off = std::strtoull(need("--seed").c_str(), nullptr, 10);
        else if (a == "--exp-id") exp_id = need("--exp-id");
        else if (a == "--out") out_dir = need("--out");
        else if (a == "--self-check-c4096") self_check_c4096 = need("--self-check-c4096");
        else if (a == "--no-telemetry") telemetry_on = false;
        else { std::cerr << "Unknown arg: " << a << "\n"; return 2; }
    }

    if (out_dir.empty() || !mkdir_p(out_dir)) {
        std::cerr << "ERROR: valid --out <dir> is required\n"; return 2;
    }

    std::string mv_spool, def_dir, pend_dir, session_id;
    if (telemetry_on) {
        const char* sp = std::getenv("MV_SPOOL");
        if (!sp || !*sp) { std::cerr << "ERROR: MV_SPOOL not set\n"; return 2; }
        mv_spool = sp;
        if (exp_id.empty()) exp_id = "z27-" + gen_uuid_v4().substr(0, 18);
        if (!valid_id(exp_id)) { std::cerr << "ERROR: invalid --exp-id\n"; return 2; }
        const char* a2s = std::getenv("A2_SESSION");
        if (a2s && *a2s) session_id = a2s;
        def_dir = mv_spool + "/" + exp_id + "/definitions";
        pend_dir = mv_spool + "/" + exp_id + "/pending";
        if (!mkdir_p(def_dir) || !mkdir_p(pend_dir)) {
            std::cerr << "ERROR: cannot create MV_SPOOL dirs\n"; return 1;
        }
    }

    std::signal(SIGINT, handle_signal);
    std::signal(SIGTERM, handle_signal);

    /* Startup self-checks */
    TState t0 = trivial_t();
    ZState z0 = trivial_z();
    if (!verify_t(t0) || !verify_z(z0)) {
        std::cerr << "FAIL: trivial_27 verification\n"; return 1;
    }
    Screener scr;
    if (!self_check_c4096.empty()) {
        std::ifstream sf(self_check_c4096);
        if (!sf) { std::cerr << "FAIL: cannot open self-check file\n"; return 1; }
        F2State cs; cs.r = R23;
        for (int t = 0; t < R23; ++t) {
            unsigned a, b, c;
            if (!(sf >> a >> b >> c)) { std::cerr << "FAIL: short self-check file\n"; return 1; }
            cs.m[0][t] = static_cast<uint16_t>(a);
            cs.m[1][t] = static_cast<uint16_t>(b);
            cs.m[2][t] = static_cast<uint16_t>(c);
        }
        ScreenResult sr = scr.screen(cs);
        if (!sr.valid || sr.comp_size != 4096 || sr.min_d_f2 != 60 || sr.min_std_fl_f2 != 55) {
            std::cerr << "FAIL: c4096 self-check mismatch size=" << sr.comp_size
                      << " d=" << sr.min_d_f2 << " fl=" << sr.min_std_fl_f2 << "\n";
            return 1;
        }
        std::cerr << "[self-check] c4096 PASS (size=4096, min_d_f2=60, min_std_fl_f2=55)\n";
    }

    if (telemetry_on) {
        std::string err;
        std::string def_path = def_dir + "/00000001.json";
        if (!file_exists(def_path)) {
            if (!write_immutable_json(def_dir, "00000001.json", build_definition_json(exp_id, session_id), err)) {
                std::cerr << "ERROR writing MV definition: " << err << "\n"; return 1;
            }
        }
    }

    std::atomic<bool> stop_workers{false};
    std::atomic<bool> stop_screener{false};
    std::atomic<bool> interrupted{false};
    std::atomic<uint64_t> tern_walks{0}, tern_hits23{0}, z_walks{0}, z_hits23{0};
    std::atomic<uint64_t> hits_lt23{0}, mod2z_hits{0}, queue_drops{0};
    std::atomic<int> min_d_z{999};
    std::atomic<uint64_t> tern_rank_hist[29];
    std::atomic<uint64_t> z_rank_hist[29];
    for (int i = 0; i < 29; ++i) { tern_rank_hist[i] = 0; z_rank_hist[i] = 0; }

    std::mutex q_mu;
    std::deque<HitItem> hit_q;
    std::atomic<uint64_t> queue_depth{0};

    std::mutex res_mu;
    std::unordered_set<uint64_t> seen_comps;
    std::map<int, SizeAgg> size_agg;
    std::map<int, uint64_t> d_f2_hist;
    std::map<int, uint64_t> fl_f2_hist;
    std::map<int, uint64_t> d_z_hist;
    std::map<int, uint64_t> d60_size_hist;
    uint64_t distinct_comps = 0, d60_comps = 0, alerts = 0, capped_comps = 0;
    int min_d_f2 = 999, max_comp_size = 0;

    std::ofstream comps_fs(out_dir + "/comps.jsonl", std::ios::app);
    std::ofstream alerts_fs(out_dir + "/alerts.jsonl", std::ios::app);
    std::ofstream zhits_fs(out_dir + "/z_nonbin_hits.jsonl", std::ios::app);
    std::ofstream lowd_fs(out_dir + "/low_dz_hits.jsonl", std::ios::app);
    std::mutex io_mu;

    auto t_start = std::chrono::steady_clock::now();

    /* Off-hot-path screener thread */
    std::thread screener([&]() {
        while (true) {
            HitItem item;
            bool got = false;
            {
                std::lock_guard<std::mutex> lk(q_mu);
                if (!hit_q.empty()) {
                    item = std::move(hit_q.front());
                    hit_q.pop_front();
                    queue_depth.store(hit_q.size(), std::memory_order_relaxed);
                    got = true;
                }
            }
            if (!got) {
                if (stop_screener.load(std::memory_order_relaxed)) break;
                std::this_thread::sleep_for(std::chrono::milliseconds(5));
                continue;
            }
            if (item.is_z || item.d_z <= 61) {
                std::lock_guard<std::mutex> lk(io_mu);
                if (item.is_z) {
                    zhits_fs << "{\"walk\":" << item.walk << ",\"seed\":" << item.wseed
                             << ",\"r\":" << item.r << ",\"d_z\":" << item.d_z
                             << ",\"nb\":" << item.nb << ",\"mod2z\":" << item.mod2z
                             << ",\"model\":" << item.model_json << "}\n";
                }
                if (item.d_z <= 61) {
                    lowd_fs << "{\"kind\":\"" << (item.is_z ? "z" : "tern") << "\",\"walk\":" << item.walk
                            << ",\"seed\":" << item.wseed << ",\"r\":" << item.r
                            << ",\"d_z\":" << item.d_z << ",\"nb\":" << item.nb
                            << ",\"mod2z\":" << item.mod2z << ",\"model\":" << item.model_json << "}\n";
                }
            }
            if (item.r <= 22 || item.mod2z > 0) {
                std::lock_guard<std::mutex> lk(res_mu);
                ++alerts;
                std::lock_guard<std::mutex> ik(io_mu);
                alerts_fs << "{\"reason\":\"" << (item.r <= 22 ? "r_le_22" : "mod2_zero_row")
                          << "\",\"kind\":\"" << (item.is_z ? "z" : "tern")
                          << "\",\"walk\":" << item.walk << ",\"seed\":" << item.wseed
                          << ",\"r\":" << item.r << ",\"d_z\":" << item.d_z
                          << ",\"nb\":" << item.nb << ",\"mod2z\":" << item.mod2z
                          << ",\"model\":" << item.model_json << "}\n";
                alerts_fs.flush();
                continue;
            }

            ScreenResult sr = scr.screen(item.f2);
            if (!sr.valid) continue;

            std::lock_guard<std::mutex> lk(res_mu);
            ++d_z_hist[item.d_z];
            bool is_new = seen_comps.insert(sr.comp_hash).second;
            if (is_new) {
                ++distinct_comps;
                if (sr.capped) ++capped_comps;
                ++d_f2_hist[sr.min_d_f2];
                ++fl_f2_hist[sr.min_std_fl_f2];
                if (sr.min_d_f2 < min_d_f2) min_d_f2 = sr.min_d_f2;
                if (sr.comp_size > max_comp_size) max_comp_size = sr.comp_size;
                auto& agg = size_agg[sr.comp_size];
                ++agg.count;
                if (sr.min_d_f2 < agg.min_d) agg.min_d = sr.min_d_f2;
                if (sr.min_std_fl_f2 < agg.min_fl) agg.min_fl = sr.min_std_fl_f2;
                if (sr.min_d_f2 == 60) { ++d60_comps; ++d60_size_hist[sr.comp_size]; }
                std::lock_guard<std::mutex> ik(io_mu);
                comps_fs << "{\"kind\":\"" << (item.is_z ? "z" : "tern")
                         << "\",\"hash\":\"" << std::hex << sr.comp_hash << std::dec
                         << "\",\"size\":" << sr.comp_size
                         << ",\"capped\":" << (sr.capped ? "true" : "false")
                         << ",\"min_d_f2\":" << sr.min_d_f2
                         << ",\"min_std_fl_f2\":" << sr.min_std_fl_f2
                         << ",\"d_z\":" << item.d_z
                         << ",\"nb\":" << item.nb << "}\n";
            }
            bool bad = (sr.comp_size > 13248) || (sr.min_d_f2 <= 59) || (sr.min_std_fl_f2 <= 51) ||
                       (sr.min_d_f2 == 60 && sr.comp_size != 4096 && sr.comp_size != 10560 && sr.comp_size != 13248);
            if (bad) {
                ++alerts;
                std::lock_guard<std::mutex> ik(io_mu);
                alerts_fs << "{\"reason\":\"f2_frontier_alert\",\"kind\":\"" << (item.is_z ? "z" : "tern")
                          << "\",\"hash\":\"" << std::hex << sr.comp_hash << std::dec
                          << "\",\"size\":" << sr.comp_size << ",\"min_d_f2\":" << sr.min_d_f2
                          << ",\"min_std_fl_f2\":" << sr.min_std_fl_f2
                          << ",\"d_z\":" << item.d_z << ",\"nb\":" << item.nb
                          << ",\"model\":" << item.model_json << "}\n";
                alerts_fs.flush();
            }
        }
    });

    auto enqueue_hit = [&](HitItem&& h) {
        std::lock_guard<std::mutex> lk(q_mu);
        if (hit_q.size() >= MAX_QUEUE) {
            queue_drops.fetch_add(1, std::memory_order_relaxed);
            return;
        }
        hit_q.push_back(std::move(h));
        queue_depth.store(hit_q.size(), std::memory_order_relaxed);
    };

    auto update_min_dz = [&](int dz) {
        int cur = min_d_z.load(std::memory_order_relaxed);
        while (dz < cur && !min_d_z.compare_exchange_weak(cur, dz, std::memory_order_relaxed)) {}
    };

    std::vector<std::thread> workers;
    /* Ternary workers */
    for (int tid = 0; tid < tern_threads; ++tid) {
        workers.emplace_back([&, tid]() {
            Rng rng(seed_off ^ (static_cast<uint64_t>(tid + 1) * 0x9e3779b97f4a7c15ULL));
            std::vector<TMove> buf(4096);
            while (!stop_workers.load(std::memory_order_relaxed)) {
                uint64_t wid = tern_walks.fetch_add(1, std::memory_order_relaxed);
                uint64_t wseed = rng.next();
                Rng wrng(wseed);
                TState st = t0;
                int br = 27;
                for (int k = 0; k < tern_steps; ++k) {
                    if ((k & 1023) == 0 && stop_workers.load(std::memory_order_relaxed)) break;
                    int nm = enum_t_moves(st, buf.data(), static_cast<int>(buf.size()));
                    if (nm == 0) break;
                    const TMove& mv = buf[wrng.pick(static_cast<uint32_t>(nm))];
                    st.m[(mv.l + 1) % 3][mv.x] = mv.na;
                    st.m[(mv.l + 2) % 3][mv.y] = mv.nb;
                    st.upd((mv.l + 1) % 3, mv.x);
                    st.upd((mv.l + 2) % 3, mv.y);
                    if (reduce_t(st) > 0 && st.r < br) br = st.r;
                    if (st.r <= 23) {
                        if (!verify_t(st)) { std::cerr << "FATAL: tern verify_t failed!\n"; std::exit(3); }
                        tern_hits23.fetch_add(1, std::memory_order_relaxed);
                        if (st.r <= 22) hits_lt23.fetch_add(1, std::memory_order_relaxed);
                        int dz = sum_d_t(st);
                        update_min_dz(dz);
                        HitItem hi;
                        hi.is_z = false; hi.r = st.r; hi.d_z = dz; hi.nb = 0; hi.mod2z = 0;
                        hi.walk = wid; hi.wseed = wseed;
                        if (st.r == R23) {
                            hi.f2.r = R23;
                            for (int l = 0; l < 3; ++l)
                                for (int t = 0; t < R23; ++t) hi.f2.m[l][t] = st.m[l][t].supp();
                        }
                        if (st.r <= 22 || dz <= 61) hi.model_json = fmt_t_model_json(st);
                        enqueue_hit(std::move(hi));
                        break;
                    }
                }
                tern_rank_hist[br].fetch_add(1, std::memory_order_relaxed);
            }
        });
    }

    /* Non-binary bounded Z workers */
    for (int tid = 0; tid < z_threads; ++tid) {
        workers.emplace_back([&, tid]() {
            Rng rng((seed_off + 0x55AAULL) ^ (static_cast<uint64_t>(tid + 101) * 0xbf58476d1ce4e5b9ULL));
            std::vector<ZMove> buf(4096);
            while (!stop_workers.load(std::memory_order_relaxed)) {
                uint64_t wid = z_walks.fetch_add(1, std::memory_order_relaxed);
                uint64_t wseed = rng.next();
                Rng wrng(wseed);
                ZState st = z0;
                int br = 27;
                for (int k = 0; k < z_steps; ++k) {
                    if ((k & 1023) == 0 && stop_workers.load(std::memory_order_relaxed)) break;
                    int nm = enum_z_moves(st, ma, nb_cap, buf.data(), static_cast<int>(buf.size()));
                    if (nm == 0) break;
                    const ZMove& mv = buf[wrng.pick(static_cast<uint32_t>(nm))];
                    st.m[(mv.l + 1) % 3][mv.x] = mv.na;
                    st.m[(mv.l + 2) % 3][mv.y] = mv.nb;
                    st.nb_total += mv.nbd;
                    st.upd((mv.l + 1) % 3, mv.x);
                    st.upd((mv.l + 2) % 3, mv.y);
                    if (reduce_z(st, ma) > 0 && st.r < br) br = st.r;
                    if (st.r <= 23) {
                        if (!verify_z(st)) { std::cerr << "FATAL: z verify_z failed!\n"; std::exit(3); }
                        z_hits23.fetch_add(1, std::memory_order_relaxed);
                        if (st.r <= 22) hits_lt23.fetch_add(1, std::memory_order_relaxed);
                        int m2z = mod2_zero_rows_z(st);
                        if (m2z > 0) mod2z_hits.fetch_add(1, std::memory_order_relaxed);
                        int dz = sum_d_z(st);
                        update_min_dz(dz);
                        HitItem hi;
                        hi.is_z = true; hi.r = st.r; hi.d_z = dz; hi.nb = st.nb_total; hi.mod2z = m2z;
                        hi.walk = wid; hi.wseed = wseed;
                        hi.model_json = fmt_z_model_json(st);
                        if (st.r == R23) {
                            hi.f2.r = R23;
                            for (int l = 0; l < 3; ++l)
                                for (int t = 0; t < R23; ++t) {
                                    uint16_t mask = 0;
                                    for (int j = 0; j < 9; ++j) if (st.m[l][t][j] & 1) mask |= static_cast<uint16_t>(1u << j);
                                    hi.f2.m[l][t] = mask;
                                }
                        }
                        enqueue_hit(std::move(hi));
                        break;
                    }
                }
                z_rank_hist[br].fetch_add(1, std::memory_order_relaxed);
            }
        });
    }

    uint64_t mv_emitted = 0, mv_errors = 0;
    auto emit_mv = [&](const std::string& status) {
        if (!telemetry_on) return;
        double el = std::chrono::duration<double>(std::chrono::steady_clock::now() - t_start).count();
        std::string now = utc_now_rfc3339();
        uint64_t tw = tern_walks.load(), th = tern_hits23.load();
        uint64_t zw = z_walks.load(), zh = z_hits23.load();
        uint64_t qd = queue_depth.load(), qdr = queue_drops.load();
        uint64_t m2z = mod2z_hits.load();
        int mdz = min_d_z.load();

        uint64_t dc, d60, al;
        int mdf2, mxsz;
        std::map<int, SizeAgg> sa_copy;
        {
            std::lock_guard<std::mutex> lk(res_mu);
            dc = distinct_comps; d60 = d60_comps; al = alerts;
            mdf2 = min_d_f2; mxsz = max_comp_size;
            sa_copy = size_agg;
        }
        std::string mid = gen_uuid_v4();
        std::ostringstream o;
        o << std::fixed;
        o << "{\n"
          << "  \"protocol_version\": 1,\n"
          << "  \"experiment_id\": \"" << json_escape(exp_id) << "\",\n"
          << "  \"definition_version\": 1,\n"
          << "  \"measurement_id\": \"" << mid << "\",\n"
          << "  \"observed_at\": \"" << now << "\",\n"
          << "  \"status\": \"" << status << "\",\n"
          << "  \"datasets\": {\n"
          << "    \"progress\": [{\n"
          << "      \"time\": \"" << now << "\",\n"
          << "      \"elapsed_s\": " << std::setprecision(1) << el << ",\n"
          << "      \"tern_walks\": " << tw << ",\n"
          << "      \"tern_hits23\": " << th << ",\n"
          << "      \"z_walks\": " << zw << ",\n"
          << "      \"z_hits23\": " << zh << ",\n"
          << "      \"distinct_comps\": " << dc << ",\n"
          << "      \"d60_comps\": " << d60 << ",\n"
          << "      \"alerts\": " << al << ",\n"
          << "      \"mod2z_hits\": " << m2z << ",\n"
          << "      \"min_d_z\": " << (mdz < 900 ? std::to_string(mdz) : "null") << ",\n"
          << "      \"min_d_f2\": " << (mdf2 < 900 ? std::to_string(mdf2) : "null") << ",\n"
          << "      \"max_comp_size\": " << (mxsz > 0 ? std::to_string(mxsz) : "null") << ",\n"
          << "      \"tern_hits_per_min\": " << (el > 0.01 ? std::to_string(static_cast<double>(th) * 60.0 / el) : "null") << ",\n"
          << "      \"z_hits_per_min\": " << (el > 0.01 ? std::to_string(static_cast<double>(zh) * 60.0 / el) : "null") << ",\n"
          << "      \"queue_depth\": " << qd << ",\n"
          << "      \"queue_drops\": " << qdr << "\n"
          << "    }],\n"
          << "    \"size_dist\": [";
        bool first = true;
        for (const auto& kv : sa_copy) {
            if (!first) o << ",";
            first = false;
            o << "{\"size_bucket\":\"" << kv.first << "\",\"count\":" << kv.second.count
              << ",\"min_d_f2\":" << kv.second.min_d << ",\"min_fl_f2\":" << kv.second.min_fl << "}";
        }
        o << "],\n    \"rank_hist\": [";
        first = true;
        for (int r = 20; r <= 27; ++r) {
            uint64_t tv = tern_rank_hist[r].load();
            uint64_t zv = z_rank_hist[r].load();
            if (tv == 0 && zv == 0 && r < 23) continue;
            if (!first) o << ",";
            first = false;
            o << "{\"rank\":" << r << ",\"tern_walks\":" << tv << ",\"z_walks\":" << zv << "}";
        }
        o << "],\n    \"config\": [\n"
          << "      {\"param\":\"method\",\"value\":\"direct_z_tern_plus_nb\"},\n"
          << "      {\"param\":\"tern_threads\",\"value\":\"" << tern_threads << "\"},\n"
          << "      {\"param\":\"tern_steps\",\"value\":\"" << tern_steps << "\"},\n"
          << "      {\"param\":\"z_threads\",\"value\":\"" << z_threads << "\"},\n"
          << "      {\"param\":\"z_steps\",\"value\":\"" << z_steps << "\"},\n"
          << "      {\"param\":\"ma\",\"value\":\"" << ma << "\"},\n"
          << "      {\"param\":\"nb_cap\",\"value\":\"" << nb_cap << "\"},\n"
          << "      {\"param\":\"target_seconds\",\"value\":\"" << seconds << "\"},\n"
          << "      {\"param\":\"seed\",\"value\":\"" << seed_off << "\"},\n"
          << "      {\"param\":\"cadence_s\",\"value\":\"" << cadence << "\"}\n"
          << "    ]\n"
          << "  }\n}\n";
        std::string err;
        if (write_immutable_json(pend_dir, mid + ".json", o.str(), err)) ++mv_emitted;
        else { ++mv_errors; std::cerr << "MV emit error: " << err << "\n"; }
    };

    auto next_emit = t_start + std::chrono::seconds(cadence);
    auto end_time = t_start + std::chrono::seconds(seconds);
    while (std::chrono::steady_clock::now() < end_time) {
        if (g_stop_signal.load(std::memory_order_relaxed) || file_exists(".a2/stop")) {
            interrupted.store(true, std::memory_order_relaxed);
            break;
        }
        if (std::chrono::steady_clock::now() >= next_emit) {
            emit_mv("running");
            next_emit += std::chrono::seconds(cadence);
        }
        std::this_thread::sleep_for(std::chrono::milliseconds(200));
    }

    stop_workers.store(true, std::memory_order_relaxed);
    for (auto& w : workers) w.join();
    stop_screener.store(true, std::memory_order_relaxed);
    screener.join();

    bool is_int = interrupted.load();
    emit_mv(is_int ? "interrupted" : "completed");

    double elapsed = std::chrono::duration<double>(std::chrono::steady_clock::now() - t_start).count();
    {
        std::ofstream sf(out_dir + "/summary.json");
        sf << std::fixed << std::setprecision(2);
        sf << "{\n"
           << "  \"status\": \"" << (is_int ? "interrupted" : "completed") << "\",\n"
           << "  \"elapsed_s\": " << elapsed << ",\n"
           << "  \"tern_threads\": " << tern_threads << ",\n"
           << "  \"tern_steps\": " << tern_steps << ",\n"
           << "  \"tern_walks\": " << tern_walks.load() << ",\n"
           << "  \"tern_hits23\": " << tern_hits23.load() << ",\n"
           << "  \"z_threads\": " << z_threads << ",\n"
           << "  \"z_steps\": " << z_steps << ",\n"
           << "  \"z_walks\": " << z_walks.load() << ",\n"
           << "  \"z_hits23\": " << z_hits23.load() << ",\n"
           << "  \"hits_lt23\": " << hits_lt23.load() << ",\n"
           << "  \"mod2z_hits\": " << mod2z_hits.load() << ",\n"
           << "  \"distinct_comps\": " << distinct_comps << ",\n"
           << "  \"capped_comps\": " << capped_comps << ",\n"
           << "  \"d60_comps\": " << d60_comps << ",\n"
           << "  \"alerts\": " << alerts << ",\n"
           << "  \"min_d_z\": " << min_d_z.load() << ",\n"
           << "  \"min_d_f2\": " << min_d_f2 << ",\n"
           << "  \"max_comp_size\": " << max_comp_size << ",\n"
           << "  \"queue_drops\": " << queue_drops.load() << ",\n"
           << "  \"mv_emitted\": " << mv_emitted << ",\n"
           << "  \"mv_errors\": " << mv_errors << ",\n"
           << "  \"distinct_sizes\": " << size_agg.size() << ",\n"
           << "  \"d60_size_hist\": {";
        bool f = true;
        for (auto& kv : d60_size_hist) { if (!f) sf << ","; f = false; sf << "\"" << kv.first << "\":" << kv.second; }
        sf << "},\n  \"min_d_f2_hist\": {"; f = true;
        for (auto& kv : d_f2_hist) { if (!f) sf << ","; f = false; sf << "\"" << kv.first << "\":" << kv.second; }
        sf << "},\n  \"min_std_fl_f2_hist\": {"; f = true;
        for (auto& kv : fl_f2_hist) { if (!f) sf << ","; f = false; sf << "\"" << kv.first << "\":" << kv.second; }
        sf << "},\n  \"d_z_hist\": {"; f = true;
        for (auto& kv : d_z_hist) { if (!f) sf << ","; f = false; sf << "\"" << kv.first << "\":" << kv.second; }
        sf << "},\n  \"tern_rank_hist\": {"; f = true;
        for (int r = 20; r <= 27; ++r) { uint64_t v = tern_rank_hist[r].load(); if (v) { if (!f) sf << ","; f = false; sf << "\"" << r << "\":" << v; } }
        sf << "},\n  \"z_rank_hist\": {"; f = true;
        for (int r = 20; r <= 27; ++r) { uint64_t v = z_rank_hist[r].load(); if (v) { if (!f) sf << ","; f = false; sf << "\"" << r << "\":" << v; } }
        sf << "}\n}\n";
    }
    return is_int ? 75 : 0;
}
