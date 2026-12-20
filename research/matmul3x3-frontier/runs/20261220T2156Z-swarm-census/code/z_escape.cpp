#include <algorithm>
#include <array>
#include <atomic>
#include <chrono>
#include <cstdint>
#include <cstdlib>
#include <fstream>
#include <iomanip>
#include <iostream>
#include <map>
#include <mutex>
#include <queue>
#include <sstream>
#include <string>
#include <thread>
#include <unordered_map>
#include <unordered_set>
#include <vector>

using namespace std;

using Vec9 = array<int8_t, 9>;
struct DynZ {
    vector<Vec9> leg[3];
    size_t rank() const { return leg[0].size(); }
};
using FixZ = array<array<Vec9, 23>, 3>;
using FixF2 = array<array<uint16_t, 23>, 3>;

static inline uint64_t mix64(uint64_t z) {
    z = (z ^ (z >> 30)) * 0xbf58476d1ce4e5b9ULL;
    z = (z ^ (z >> 27)) * 0x94d049bb133111ebULL;
    return z ^ (z >> 31);
}

struct Rng {
    uint64_t s;
    explicit Rng(uint64_t seed) : s(seed) {}
    uint64_t next() { s += 0x9e3779b97f4a7c15ULL; return mix64(s); }
    size_t pick(size_t n) { return (size_t)(next() % n); }
    double uni() { return (double)(next() >> 11) * (1.0 / (double)(1ULL << 53)); }
};

static inline bool is_zero(const Vec9& v) {
    for (int i = 0; i < 9; ++i) if (v[i] != 0) return false;
    return true;
}

static inline int vec_sign(const Vec9& v) {
    for (int i = 0; i < 9; ++i) if (v[i] != 0) return (v[i] < 0) ? -1 : 1;
    return 1;
}

static inline Vec9 norm_v(const Vec9& v) {
    int s = vec_sign(v);
    Vec9 r;
    for (int i = 0; i < 9; ++i) r[i] = (int8_t)(v[i] * s);
    return r;
}

static inline bool fits_bound(const Vec9& v, int max_abs) {
    for (int i = 0; i < 9; ++i) if (abs((int)v[i]) > max_abs) return false;
    return true;
}

// Check if a == k * b for some k in {-1, 1}
static inline int eq_sign(const Vec9& a, const Vec9& b) {
    int k = 0;
    for (int i = 0; i < 9; ++i) {
        if (a[i] == 0 && b[i] == 0) continue;
        if (a[i] == b[i]) {
            if (k == -1) return 0;
            k = 1;
        } else if (a[i] == -b[i]) {
            if (k == 1) return 0;
            k = -1;
        } else {
            return 0;
        }
    }
    return k;
}

// Check if a == k * b for some k in {-2, -1, 1, 2}
static inline int eq_small_mult(const Vec9& a, const Vec9& b) {
    int k = 0;
    for (int i = 0; i < 9; ++i) {
        if (a[i] == 0 && b[i] == 0) continue;
        if (b[i] == 0 || a[i] % b[i] != 0) return 0;
        int q = a[i] / b[i];
        if (abs(q) > 2 || q == 0) return 0;
        if (k == 0) k = q;
        else if (k != q) return 0;
    }
    return k;
}

static bool valid_dyn_z(const DynZ& m) {
    size_t r = m.rank();
    if (m.leg[1].size() != r || m.leg[2].size() != r) return false;
    for (int a = 0; a < 9; ++a) {
        for (int b = 0; b < 9; ++b) {
            for (int c = 0; c < 9; ++c) {
                long long s = 0;
                for (size_t t = 0; t < r; ++t) {
                    s += (long long)m.leg[0][t][a] * m.leg[1][t][b] * m.leg[2][t][c];
                }
                int rhs = (a % 3 == b / 3 && c == 3 * (a / 3) + b % 3) ? 1 : 0;
                if (s != rhs) return false;
            }
        }
    }
    return true;
}

static bool valid_fix_z(const FixZ& m) {
    for (int a = 0; a < 9; ++a) {
        for (int b = 0; b < 9; ++b) {
            for (int c = 0; c < 9; ++c) {
                long long s = 0;
                for (int t = 0; t < 23; ++t) {
                    s += (long long)m[0][t][a] * m[1][t][b] * m[2][t][c];
                }
                int rhs = (a % 3 == b / 3 && c == 3 * (a / 3) + b % 3) ? 1 : 0;
                if (s != rhs) return false;
            }
        }
    }
    return true;
}

static inline uint64_t hash_fix_z(const FixZ& m) {
    array<array<Vec9, 3>, 23> terms;
    for (int i = 0; i < 23; ++i) {
        int s = vec_sign(m[0][i]) * vec_sign(m[1][i]);
        terms[i][0] = norm_v(m[0][i]);
        terms[i][1] = norm_v(m[1][i]);
        for (int k = 0; k < 9; ++k) terms[i][2][k] = (int8_t)(m[2][i][k] * s);
    }
    sort(terms.begin(), terms.end());
    uint64_t h = 0xcbf29ce484222325ULL ^ uint64_t('Z');
    h *= 0x100000001b3ULL;
    for (auto& t : terms)
        for (int l = 0; l < 3; ++l)
            for (int k = 0; k < 9; ++k) {
                h ^= (uint64_t)(uint8_t)t[l][k];
                h *= 0x100000001b3ULL;
            }
    return mix64(h);
}

static inline uint64_t hash_fix_f2(const FixF2& m) {
    array<array<uint16_t, 3>, 23> terms;
    for (int i = 0; i < 23; ++i) terms[i] = {m[0][i], m[1][i], m[2][i]};
    sort(terms.begin(), terms.end());
    uint64_t h = 0xcbf29ce484222325ULL ^ uint64_t('F');
    h *= 0x100000001b3ULL;
    for (auto& t : terms)
        for (int l = 0; l < 3; ++l) {
            h ^= t[l];
            h *= 0x100000001b3ULL;
        }
    return mix64(h);
}

static array<uint8_t, 3> leg_counts_z(const FixZ& m) {
    array<uint8_t, 3> res;
    for (int l = 0; l < 3; ++l) {
        array<Vec9, 23> rows;
        for (int t = 0; t < 23; ++t) rows[t] = norm_v(m[l][t]);
        sort(rows.begin(), rows.end());
        uint8_t cnt = 1;
        for (int t = 1; t < 23; ++t) if (rows[t] != rows[t - 1]) ++cnt;
        res[l] = cnt;
    }
    return res;
}

static int sum_d_z(const FixZ& m) {
    auto c = leg_counts_z(m);
    return int(c[0]) + int(c[1]) + int(c[2]);
}

static int leg_distinct_dyn_z(const DynZ& m) {
    int total = 0;
    size_t n = m.rank();
    vector<Vec9> rows(n);
    for (int l = 0; l < 3; ++l) {
        for (size_t t = 0; t < n; ++t) rows[t] = norm_v(m.leg[l][t]);
        sort(rows.begin(), rows.end());
        int cnt = (n > 0) ? 1 : 0;
        for (size_t t = 1; t < n; ++t) if (rows[t] != rows[t - 1]) ++cnt;
        total += cnt;
    }
    return total;
}

static int std_floor(const FixZ& m) {
    int total = 14;
    for (int l = 0; l < 3; ++l) {
        array<Vec9, 23> rows;
        for (int t = 0; t < 23; ++t) rows[t] = norm_v(m[l][t]);
        sort(rows.begin(), rows.end());
        for (int t = 0; t < 23; ++t) {
            if (t > 0 && rows[t] == rows[t - 1]) continue;
            int nz = 0, ones = 0;
            for (int k = 0; k < 9; ++k) {
                if (rows[t][k] != 0) { ++nz; if (rows[t][k] == 1) ++ones; }
            }
            if (!(nz == 1 && ones == 1)) ++total;
        }
    }
    return total;
}

static int l1_weight(const FixZ& m) {
    int w = 0;
    for (int l = 0; l < 3; ++l)
        for (int t = 0; t < 23; ++t)
            for (int k = 0; k < 9; ++k)
                w += abs((int)m[l][t][k]);
    return w;
}

static bool apply_shear(const FixZ& m, int idx, int max_abs, FixZ& out) {
    int axis = idx / 12;
    int rem = idx % 12;
    int u = rem / 4;
    int v = (u + 1 + (rem % 4) / 2) % 3;
    int s = (rem % 2 == 0) ? 1 : -1;
    out = m;
    for (int t = 0; t < 23; ++t) {
        if (axis == 0) {
            for (int j = 0; j < 3; ++j) {
                int x = out[0][t][3 * u + j] + s * out[0][t][3 * v + j];
                if (abs(x) > max_abs) return false;
                out[0][t][3 * u + j] = (int8_t)x;
            }
            for (int k = 0; k < 3; ++k) {
                int x = out[2][t][3 * v + k] - s * out[2][t][3 * u + k];
                if (abs(x) > max_abs) return false;
                out[2][t][3 * v + k] = (int8_t)x;
            }
        } else if (axis == 1) {
            for (int i = 0; i < 3; ++i) {
                int x = out[0][t][3 * i + v] - s * out[0][t][3 * i + u];
                if (abs(x) > max_abs) return false;
                out[0][t][3 * i + v] = (int8_t)x;
            }
            for (int k = 0; k < 3; ++k) {
                int x = out[1][t][3 * u + k] + s * out[1][t][3 * v + k];
                if (abs(x) > max_abs) return false;
                out[1][t][3 * u + k] = (int8_t)x;
            }
        } else {
            for (int j = 0; j < 3; ++j) {
                int x = out[1][t][3 * j + v] - s * out[1][t][3 * j + u];
                if (abs(x) > max_abs) return false;
                out[1][t][3 * j + v] = (int8_t)x;
            }
            for (int i = 0; i < 3; ++i) {
                int x = out[2][t][3 * i + u] + s * out[2][t][3 * i + v];
                if (abs(x) > max_abs) return false;
                out[2][t][3 * i + u] = (int8_t)x;
            }
        }
    }
    return true;
}

static pair<int, FixZ> align_std_beam(const FixZ& start, int max_abs_out, int beam_w = 4, int depth = 6) {
    int best_f = std_floor(start);
    int best_w = l1_weight(start);
    FixZ best_m = start;
    struct Node { int f, w; uint64_t h; FixZ m; };
    vector<Node> beam = {{best_f, best_w, hash_fix_z(start), start}};
    unordered_set<uint64_t> seen = {beam[0].h};
    int allow = max(3, max_abs_out);
    for (int d = 0; d < depth; ++d) {
        vector<Node> nxt;
        for (auto& nd : beam) {
            for (int idx = 0; idx < 36; ++idx) {
                FixZ cand;
                if (!apply_shear(nd.m, idx, allow, cand)) continue;
                uint64_t h = hash_fix_z(cand);
                if (!seen.insert(h).second) continue;
                int f = std_floor(cand);
                int w = l1_weight(cand);
                bool fits = true;
                for (int l = 0; l < 3 && fits; ++l)
                    for (int t = 0; t < 23 && fits; ++t)
                        if (!fits_bound(cand[l][t], max_abs_out)) fits = false;
                if (fits && make_pair(f, w) < make_pair(best_f, best_w)) {
                    best_f = f; best_w = w; best_m = cand;
                }
                nxt.push_back({f, w, h, cand});
            }
        }
        if (nxt.empty()) break;
        sort(nxt.begin(), nxt.end(), [](const Node& a, const Node& b) {
            return make_tuple(a.f, a.w, a.h) < make_tuple(b.f, b.w, b.h);
        });
        if ((int)nxt.size() > beam_w) nxt.resize(beam_w);
        beam = move(nxt);
    }
    return {best_f, best_m};
}

// Compute mod-2 projection stats & reduced rank
struct Mod2Info {
    int zero_terms = 0;
    int reduced_rank = 0;
    FixF2 f2{};
};

static Mod2Info project_mod2(const FixZ& m) {
    Mod2Info info;
    vector<uint16_t> leg[3];
    for (int t = 0; t < 23; ++t) {
        uint16_t w[3] = {0, 0, 0};
        bool any_zero = false;
        for (int l = 0; l < 3; ++l) {
            for (int k = 0; k < 9; ++k) if (m[l][t][k] & 1) w[l] |= (uint16_t)(1u << k);
            if (w[l] == 0) any_zero = true;
        }
        if (any_zero) {
            info.zero_terms++;
        } else {
            for (int l = 0; l < 3; ++l) leg[l].push_back(w[l]);
        }
    }
    // Reduce mod 2
    while (true) {
        size_t n = leg[0].size();
        bool merged = false;
        for (size_t i = 0; i < n && !merged; ++i) {
            for (size_t j = 0; j < i; ++j) {
                int eq = 0, diff = 0;
                for (int l = 0; l < 3; ++l) {
                    if (leg[l][i] == leg[l][j]) ++eq;
                    else diff = l;
                }
                if (eq >= 2) {
                    if (eq == 3 || (leg[diff][i] ^ leg[diff][j]) == 0) {
                        for (int l = 0; l < 3; ++l) {
                            leg[l][i] = leg[l].back(); leg[l].pop_back();
                            leg[l][j] = leg[l].back(); leg[l].pop_back();
                        }
                    } else {
                        leg[diff][j] ^= leg[diff][i];
                        for (int l = 0; l < 3; ++l) {
                            leg[l][i] = leg[l].back(); leg[l].pop_back();
                        }
                    }
                    merged = true;
                    break;
                }
            }
        }
        if (!merged) break;
    }
    info.reduced_rank = (int)leg[0].size();
    if (info.reduced_rank == 23) {
        for (int l = 0; l < 3; ++l)
            for (int t = 0; t < 23; ++t)
                info.f2[l][t] = leg[l][t];
    }
    return info;
}

static int bfs_f2_size(const FixF2& seed, size_t limit, vector<uint64_t>& out_hashes) {
    unordered_set<uint64_t> seen;
    seen.reserve(min(limit, size_t(25000)) * 2);
    queue<FixF2> q;
    seen.insert(hash_fix_f2(seed));
    q.push(seed);
    while (!q.empty()) {
        FixF2 m = q.front();
        q.pop();
        for (int l = 0; l < 3; ++l) {
            int a = (l + 1) % 3, b = (l + 2) % 3;
            for (int i = 0; i < 23; ++i) {
                uint16_t v = m[l][i];
                for (int j = 0; j < i; ++j) {
                    if (m[l][j] != v) continue;
                    int xs[2] = {i, j}, ys[2] = {j, i};
                    for (int d = 0; d < 2; ++d) {
                        int x = xs[d], y = ys[d];
                        uint16_t na = m[a][x] ^ m[a][y];
                        uint16_t nb = m[b][y] ^ m[b][x];
                        if (na == 0 || nb == 0) continue;
                        FixF2 nm = m;
                        nm[a][x] = na; nm[b][y] = nb;
                        uint64_t h = hash_fix_f2(nm);
                        if (seen.insert(h).second) {
                            if (seen.size() >= limit) {
                                out_hashes.assign(seen.begin(), seen.end());
                                return (int)seen.size();
                            }
                            q.push(nm);
                        }
                    }
                }
            }
        }
    }
    out_hashes.assign(seen.begin(), seen.end());
    return (int)seen.size();
}

static DynZ to_dyn(const FixZ& m) {
    DynZ d;
    for (int l = 0; l < 3; ++l) d.leg[l].assign(m[l].begin(), m[l].end());
    return d;
}

static FixZ to_fix(const DynZ& d) {
    FixZ m;
    for (int l = 0; l < 3; ++l)
        for (int t = 0; t < 23; ++t)
            m[l][t] = d.leg[l][t];
    return m;
}

static bool flip_dyn_z(DynZ& m, Rng& rng, int max_abs, bool allow_s2) {
    size_t n = m.rank();
    struct P { uint8_t l, i, j; int8_t sig; };
    P pairs[1024];
    int np = 0;
    for (int l = 0; l < 3; ++l) {
        for (size_t i = 0; i < n; ++i) {
            for (size_t j = 0; j < i; ++j) {
                int s = eq_sign(m.leg[l][i], m.leg[l][j]);
                if (s != 0 && np < 1024) pairs[np++] = {(uint8_t)l, (uint8_t)i, (uint8_t)j, (int8_t)s};
            }
        }
    }
    if (np == 0) return false;
    auto p = pairs[rng.pick(np)];
    int i = p.i, j = p.j;
    if (rng.pick(2) == 0) swap(i, j);
    int a = (p.l + 1) % 3, b = (p.l + 2) % 3;
    int s = (rng.pick(2) == 0) ? 1 : -1;
    if (allow_s2 && rng.pick(4) == 0) s *= 2;
    Vec9 na, nb;
    for (int k = 0; k < 9; ++k) {
        int xa = (int)m.leg[a][i][k] + s * (int)m.leg[a][j][k];
        int xb = (int)m.leg[b][j][k] - s * (int)p.sig * (int)m.leg[b][i][k];
        if (abs(xa) > max_abs || abs(xb) > max_abs) return false;
        na[k] = (int8_t)xa;
        nb[k] = (int8_t)xb;
    }
    if (is_zero(na) || is_zero(nb)) return false;
    m.leg[a][i] = na;
    m.leg[b][j] = nb;
    return true;
}

static bool plus_dyn_z(DynZ& m, Rng& rng, int max_abs) {
    size_t n = m.rank();
    if (n < 2) return false;
    for (int att = 0; att < 16; ++att) {
        size_t i = rng.pick(n);
        size_t j = (i + 1 + rng.pick(n - 1)) % n;
        int p0 = (int)rng.pick(3);
        int p1 = (p0 + 1 + (int)rng.pick(2)) % 3;
        int p2 = 3 - p0 - p1;
        int s1 = (rng.pick(2) == 0) ? 1 : -1;
        int s2 = (rng.pick(2) == 0) ? 1 : -1;
        Vec9 ai = m.leg[p0][i], aj = m.leg[p0][j];
        Vec9 bi = m.leg[p1][i], bj = m.leg[p1][j];
        Vec9 ci = m.leg[p2][i], cj = m.leg[p2][j];
        Vec9 nc, na, nb;
        bool ok = true;
        for (int k = 0; k < 9; ++k) {
            int xc = ci[k] - s1 * cj[k];
            int xa = aj[k] - s2 * ai[k];
            int xb = s1 * bi[k] + s2 * bj[k];
            if (abs(xc) > max_abs || abs(xa) > max_abs || abs(xb) > max_abs) { ok = false; break; }
            nc[k] = (int8_t)xc; na[k] = (int8_t)xa; nb[k] = (int8_t)xb;
        }
        if (!ok || is_zero(nc) || is_zero(na) || is_zero(nb)) continue;
        m.leg[p0][i] = ai; m.leg[p1][i] = bi; m.leg[p2][i] = nc;
        m.leg[p0][j] = na; m.leg[p1][j] = bj; m.leg[p2][j] = cj;
        m.leg[p0].push_back(ai); m.leg[p1].push_back(nb); m.leg[p2].push_back(cj);
        return true;
    }
    return false;
}

static bool split_dyn_z(DynZ& m, Rng& rng, int max_abs) {
    size_t n = m.rank();
    if (n >= 32) return false;
    for (int att = 0; att < 12; ++att) {
        size_t i = rng.pick(n);
        int l = (int)rng.pick(3);
        Vec9 u = m.leg[l][i];
        Vec9 u1{}, u2{};
        if (rng.pick(2) == 0) {
            // Pull off ± an existing leg vector
            size_t k = rng.pick(n);
            int s = (rng.pick(2) == 0) ? 1 : -1;
            bool ok = true;
            for (int c = 0; c < 9; ++c) {
                int a = s * m.leg[l][k][c];
                int b = u[c] - a;
                if (abs(a) > max_abs || abs(b) > max_abs) { ok = false; break; }
                u1[c] = (int8_t)a; u2[c] = (int8_t)b;
            }
            if (!ok || is_zero(u1) || is_zero(u2)) continue;
        } else {
            // Split ±2 entry or non-zero entry
            bool has2 = false;
            int idx2 = -1;
            for (int c = 0; c < 9; ++c) if (abs((int)u[c]) >= 2) { has2 = true; idx2 = c; break; }
            if (!has2) continue;
            int half = u[idx2] / 2;
            u1[idx2] = (int8_t)half;
            u2 = u;
            u2[idx2] = (int8_t)(u[idx2] - half);
            if (is_zero(u1) || is_zero(u2)) continue;
        }
        m.leg[l][i] = u1;
        m.leg[0].push_back(m.leg[0][i]);
        m.leg[1].push_back(m.leg[1][i]);
        m.leg[2].push_back(m.leg[2][i]);
        m.leg[l].back() = u2;
        return true;
    }
    return false;
}

static void reduce_dyn_z(DynZ& m, int max_abs) {
    while (true) {
        size_t n = m.rank();
        bool merged = false;
        for (size_t i = 0; i < n && !merged; ++i) {
            for (size_t j = 0; j < i; ++j) {
                // Check if two legs are small integer multiples of each other
                for (int diff = 0; diff < 3; ++diff) {
                    int l1 = (diff + 1) % 3, l2 = (diff + 2) % 3;
                    int k1 = eq_small_mult(m.leg[l1][i], m.leg[l1][j]);
                    if (k1 == 0) continue;
                    int k2 = eq_small_mult(m.leg[l2][i], m.leg[l2][j]);
                    if (k2 == 0) continue;
                    int coef = k1 * k2;
                    Vec9 nv;
                    bool ok = true;
                    for (int c = 0; c < 9; ++c) {
                        int x = (int)m.leg[diff][j][c] + coef * (int)m.leg[diff][i][c];
                        if (abs(x) > max_abs) { ok = false; break; }
                        nv[c] = (int8_t)x;
                    }
                    if (!ok) continue;
                    if (is_zero(nv)) {
                        for (int l = 0; l < 3; ++l) {
                            m.leg[l][i] = m.leg[l].back(); m.leg[l].pop_back();
                            m.leg[l][j] = m.leg[l].back(); m.leg[l].pop_back();
                        }
                    } else {
                        m.leg[diff][j] = nv;
                        for (int l = 0; l < 3; ++l) {
                            m.leg[l][i] = m.leg[l].back(); m.leg[l].pop_back();
                        }
                    }
                    merged = true;
                    break;
                }
                if (merged) break;
            }
        }
        if (!merged) break;
    }
}

struct ZStats {
    int max_abs = 0;
    int num_abs2 = 0;
    int num_abs3 = 0;
    bool has_even_nz = false;
};

static ZStats z_stats(const FixZ& m) {
    ZStats st;
    for (int l = 0; l < 3; ++l)
        for (int t = 0; t < 23; ++t)
            for (int k = 0; k < 9; ++k) {
                int v = abs((int)m[l][t][k]);
                if (v > st.max_abs) st.max_abs = v;
                if (v >= 2) st.num_abs2++;
                if (v >= 3) st.num_abs3++;
                if (v != 0 && (v % 2 == 0)) st.has_even_nz = true;
            }
    return st;
}

static string json_z(const FixZ& m) {
    ostringstream oss;
    oss << "[";
    for (int l = 0; l < 3; ++l) {
        if (l) oss << ",";
        oss << "[";
        for (int t = 0; t < 23; ++t) {
            if (t) oss << ",";
            oss << "[";
            for (int k = 0; k < 9; ++k) {
                if (k) oss << ",";
                oss << (int)m[l][t][k];
            }
            oss << "]";
        }
        oss << "]";
    }
    oss << "]";
    return oss.str();
}

struct SeedZ {
    string name;
    FixZ m;
};

static vector<SeedZ> load_z_seeds(const string& path) {
    vector<SeedZ> out;
    ifstream in(path);
    string name;
    while (in >> name) {
        FixZ m;
        for (int l = 0; l < 3; ++l)
            for (int t = 0; t < 23; ++t)
                for (int k = 0; k < 9; ++k) {
                    int v; in >> v; m[l][t][k] = (int8_t)v;
                }
        if (!valid_fix_z(m)) {
            cerr << "INVALID Z seed: " << name << endl;
            exit(1);
        }
        out.push_back({name, m});
    }
    return out;
}

int main(int argc, char** argv) {
    if (argc < 7) {
        cerr << "Usage: z_escape <mode> <seconds> <threads> <seed> <z_seeds_file> <out_dir>\n";
        return 1;
    }
    string mode = argv[1];
    int seconds = stoi(argv[2]);
    int threads = min(4, stoi(argv[3]));
    uint64_t base_seed = stoull(argv[4]);
    string seeds_file = argv[5];
    string out_dir = argv[6];

    auto seeds = load_z_seeds(seeds_file);
    cout << "[" << mode << "] loaded " << seeds.size() << " verified Z seeds, threads=" << threads
         << ", seconds=" << seconds << endl;

    int max_abs = 2;
    int target_rank = 25;
    int warmup = 36;
    bool allow_s2 = true;
    bool guided_lowd = false;
    bool use_split = true;

    if (mode == "z_pm2_24") {
        max_abs = 2; target_rank = 24; warmup = 32;
    } else if (mode == "z_pm2_25") {
        max_abs = 2; target_rank = 25; warmup = 40;
    } else if (mode == "z_pm2_guided") {
        max_abs = 2; target_rank = 25; warmup = 44; guided_lowd = true;
    } else if (mode == "z_pm3_25") {
        max_abs = 3; target_rank = 25; warmup = 40; guided_lowd = true;
    } else if (mode == "z_pm2_27") {
        max_abs = 2; target_rank = 27; warmup = 48;
    } else {
        cerr << "Unknown mode: " << mode << endl;
        return 1;
    }

    // Precompute known big F2 hashes from seeds
    unordered_set<uint64_t> known_f2;
    unordered_map<uint64_t, int> f2_size_cache;
    for (auto& s : seeds) {
        auto mi = project_mod2(s.m);
        if (mi.reduced_rank == 23) {
            uint64_t fh = hash_fix_f2(mi.f2);
            if (!known_f2.count(fh)) {
                vector<uint64_t> hs;
                int sz = bfs_f2_size(mi.f2, 25000, hs);
                if (sz == 4096 || sz == 10560 || sz == 13248) {
                    cout << "  precomputed mod2(" << s.name << ") size=" << sz << endl;
                    for (uint64_t h : hs) { known_f2.insert(h); f2_size_cache[h] = sz; }
                }
            }
        }
    }

    mutex mtx;
    unordered_set<uint64_t> seen_z;
    seen_z.reserve(400000);
    vector<FixZ> elites;
    for (auto& s : seeds) elites.push_back(s.m);

    uint64_t attempts = 0, reduced_23 = 0, reduced_below23 = 0;
    uint64_t new_z = 0, nonbin_z = 0, nonbin_le63 = 0, nonbin_le60 = 0;
    uint64_t bin_le60 = 0, mod2_zero_term_cnt = 0, mod2_rank_ne23 = 0;
    uint64_t mod2_outside_big = 0, nonbin_mod2_outside_big = 0;
    uint64_t aligned_le52_nonbin = 0, aligned_le52_bin = 0;
    int min_d_all = 999, min_d_nonbin = 999, min_m2_d = 999;
    int min_floor_bin = 999, min_floor_nonbin = 999;
    int saved = 0, saved_d60_nb = 0, saved_af53 = 0, saved_out = 0;
    map<int, uint64_t> d_hist_bin, d_hist_nonbin;
    map<int, uint64_t> mod2_comp_hist_nonbin, mod2_comp_hist_bin;
    map<int, int> min_d_nonbin_by_mod2size;
    map<int, uint64_t> floor_hist_nonbin;

    ofstream disc_out(out_dir + "/" + mode + "_discoveries.jsonl");
    auto t_start = chrono::steady_clock::now();

    auto worker = [&](int tid) {
        Rng rng(mix64(base_seed + uint64_t(tid + 1) * 0xd1342543de82ef95ULL));
        uint64_t loc_att = 0, loc_red = 0, loc_b23 = 0;
        vector<FixZ> loc_elites = elites;

        while (true) {
            auto now = chrono::steady_clock::now();
            if (chrono::duration_cast<chrono::seconds>(now - t_start).count() >= seconds) break;

            FixZ base = (rng.pick(3) == 0) ? seeds[rng.pick(seeds.size())].m
                                           : loc_elites[rng.pick(loc_elites.size())];
            DynZ cur = to_dyn(base);
            loc_att++;

            // Optional pure Z-flip warmup allowing ±2
            if (rng.pick(3) == 0) {
                for (int f = 0; f < 16; ++f) flip_dyn_z(cur, rng, max_abs, allow_s2);
            }

            // Ascent
            while ((int)cur.rank() < target_rank) {
                bool ok = false;
                if (use_split && rng.pick(4) == 0) ok = split_dyn_z(cur, rng, max_abs);
                else ok = plus_dyn_z(cur, rng, max_abs);
                if (!ok) break;
                for (int f = 0; f < 10; ++f) flip_dyn_z(cur, rng, max_abs, allow_s2);
            }

            // Warmup at elevated rank
            if (guided_lowd) {
                int cd = leg_distinct_dyn_z(cur);
                for (int f = 0; f < warmup; ++f) {
                    DynZ cand = cur;
                    if (!flip_dyn_z(cand, rng, max_abs, allow_s2)) continue;
                    int nd = leg_distinct_dyn_z(cand);
                    if (nd <= cd || rng.uni() < 0.25) { cur = move(cand); cd = nd; }
                }
            } else {
                for (int f = 0; f < warmup; ++f) flip_dyn_z(cur, rng, max_abs, allow_s2);
            }

            // Reduce back to <= 23
            reduce_dyn_z(cur, max_abs);
            for (int step = 0; step < 240 && cur.rank() > 23; ++step) {
                flip_dyn_z(cur, rng, max_abs, allow_s2);
                reduce_dyn_z(cur, max_abs);
            }

            size_t r = cur.rank();
            if (r < 23) {
                loc_b23++;
                bool ok = valid_dyn_z(cur);
                lock_guard<mutex> lk(mtx);
                cout << "HISTORIC Z ALERT: rank=" << r << " valid=" << ok << endl;
                disc_out << "{\"alert\":\"z_rank_lt_23\",\"rank\":" << r << ",\"valid\":" << (ok ? "true" : "false") << "}\n";
                disc_out.flush();
                continue;
            }
            if (r != 23) continue;
            loc_red++;

            FixZ m = to_fix(cur);
            // Downhill Z flips
            int cur_d = sum_d_z(m);
            for (int step = 0; step < 32; ++step) {
                DynZ dm = to_dyn(m);
                if (!flip_dyn_z(dm, rng, max_abs, allow_s2)) break;
                FixZ nm = to_fix(dm);
                int nd = sum_d_z(nm);
                if (nd <= cur_d) { m = nm; cur_d = nd; }
            }

            uint64_t zh = hash_fix_z(m);
            bool is_new = false;
            {
                lock_guard<mutex> lk(mtx);
                is_new = seen_z.insert(zh).second;
            }
            if (!is_new) continue;

            auto st = z_stats(m);
            bool is_nonbin = (st.max_abs >= 2);
            auto mi = project_mod2(m);
            int m2_sz = -1;
            int m2_d = 999;
            bool m2_outside = false;
            vector<uint64_t> m2_hs;
            if (mi.reduced_rank == 23) {
                m2_d = 0;
                for (int l = 0; l < 3; ++l) {
                    auto rows = mi.f2[l];
                    sort(rows.begin(), rows.end());
                    int cnt = 1;
                    for (int t = 1; t < 23; ++t) if (rows[t] != rows[t - 1]) ++cnt;
                    m2_d += cnt;
                }
                uint64_t fh = hash_fix_f2(mi.f2);
                bool hit_known = false;
                {
                    lock_guard<mutex> lk(mtx);
                    auto it = f2_size_cache.find(fh);
                    if (it != f2_size_cache.end()) { m2_sz = it->second; hit_known = true; }
                }
                if (!hit_known) {
                    m2_sz = bfs_f2_size(mi.f2, 25000, m2_hs);
                }
                m2_outside = (m2_sz != 4096 && m2_sz != 10560 && m2_sz != 13248);
            }

            // Alignment check on promising states
            int raw_f = std_floor(m);
            int af = raw_f;
            FixZ am = m;
            bool did_align = false;
            if ((is_nonbin && cur_d <= 65) || cur_d <= 60 || raw_f <= 54) {
                auto [bf, bm] = align_std_beam(m, max_abs, 4, 6);
                af = bf; am = bm; did_align = true;
            }

            bool need_verify = (mi.zero_terms > 0 || mi.reduced_rank != 23 || m2_d <= 59 ||
                                (is_nonbin && cur_d <= 60) || af <= 52 ||
                                (m2_outside && cur_d <= 60));
            bool z_ok = false;
            if (need_verify) {
                z_ok = valid_fix_z(m);
                if (!z_ok) {
                    lock_guard<mutex> lk(mtx);
                    cerr << "BUG: invalid Z model detected! mode=" << mode << endl;
                    continue;
                }
            }

            {
                lock_guard<mutex> lk(mtx);
                new_z++;
                if (!m2_hs.empty() && f2_size_cache.size() < 400000) {
                    for (uint64_t ch : m2_hs) f2_size_cache[ch] = m2_sz;
                }
                if (cur_d < min_d_all) min_d_all = cur_d;
                if (m2_d < min_m2_d) min_m2_d = m2_d;
                if (mi.zero_terms > 0) mod2_zero_term_cnt++;
                if (mi.reduced_rank != 23) mod2_rank_ne23++;
                if (m2_outside) mod2_outside_big++;

                if (is_nonbin) {
                    nonbin_z++;
                    d_hist_nonbin[cur_d]++;
                    if (did_align) floor_hist_nonbin[af]++;
                    if (cur_d < min_d_nonbin) min_d_nonbin = cur_d;
                    if (af < min_floor_nonbin) min_floor_nonbin = af;
                    if (cur_d <= 63) nonbin_le63++;
                    if (cur_d <= 60) nonbin_le60++;
                    if (af <= 52) aligned_le52_nonbin++;
                    if (m2_outside) nonbin_mod2_outside_big++;
                    if (mi.reduced_rank == 23) {
                        mod2_comp_hist_nonbin[m2_sz]++;
                        if (!min_d_nonbin_by_mod2size.count(m2_sz) || cur_d < min_d_nonbin_by_mod2size[m2_sz])
                            min_d_nonbin_by_mod2size[m2_sz] = cur_d;
                    }
                    if (cur_d <= 66 || m2_outside) {
                        if (loc_elites.size() < 256) loc_elites.push_back(m);
                        else loc_elites[rng.pick(loc_elites.size())] = m;
                    }
                } else {
                    d_hist_bin[cur_d]++;
                    if (af < min_floor_bin) min_floor_bin = af;
                    if (cur_d <= 60) bin_le60++;
                    if (af <= 52) aligned_le52_bin++;
                    if (mi.reduced_rank == 23) mod2_comp_hist_bin[m2_sz]++;
                    if (cur_d <= 62 || m2_outside) {
                        if (loc_elites.size() < 256) loc_elites.push_back(m);
                        else loc_elites[rng.pick(loc_elites.size())] = m;
                    }
                }

                bool save = false;
                bool alert = (mi.zero_terms > 0 || mi.reduced_rank != 23 || m2_d <= 59 ||
                              (is_nonbin && cur_d <= 59) || (is_nonbin && af <= 52) || af <= 51 ||
                              (m2_outside && cur_d <= 60));
                if (alert) save = true;
                else if (is_nonbin && cur_d <= 60 && saved_d60_nb < 200) { saved_d60_nb++; save = true; }
                else if (is_nonbin && af <= 53 && saved_af53 < 100) { saved_af53++; save = true; }
                else if (af <= 52 && saved_af53 < 100) { saved_af53++; save = true; }
                else if (is_nonbin && m2_outside && cur_d <= 61 && saved_out < 50) { saved_out++; save = true; }
                if (save && saved < 600) {
                    saved++;
                    auto lc = leg_counts_z(m);
                    disc_out << "{\"mode\":\"" << mode
                             << "\",\"z_hash\":" << zh
                             << ",\"valid_z\":" << (z_ok ? "true" : "false")
                             << ",\"d_z\":" << cur_d
                             << ",\"m2_d\":" << m2_d
                             << ",\"profile\":[" << (int)lc[0] << "," << (int)lc[1] << "," << (int)lc[2] << "]"
                             << ",\"max_abs\":" << st.max_abs
                             << ",\"num_abs2\":" << st.num_abs2
                             << ",\"num_abs3\":" << st.num_abs3
                             << ",\"mod2_zero_terms\":" << mi.zero_terms
                             << ",\"mod2_rank\":" << mi.reduced_rank
                             << ",\"mod2_comp_size\":" << m2_sz
                             << ",\"raw_floor\":" << raw_f
                             << ",\"aligned_floor\":" << af
                             << ",\"model\":" << json_z(did_align && af < raw_f ? am : m)
                             << "}\n";
                    disc_out.flush();
                    if (alert) {
                        cout << "ALERT [" << mode << "] d_z=" << cur_d << " m2_d=" << m2_d
                             << " max_abs=" << st.max_abs
                             << " m2_zero=" << mi.zero_terms << " m2_rank=" << mi.reduced_rank
                             << " m2_comp=" << m2_sz << " aligned_floor=" << af
                             << " valid_z=" << z_ok << endl;
                    }
                }
            }
        }
        lock_guard<mutex> lk(mtx);
        attempts += loc_att;
        reduced_23 += loc_red;
        reduced_below23 += loc_b23;
    };

    vector<thread> pool;
    for (int t = 0; t < threads; ++t) pool.emplace_back(worker, t);
    for (auto& th : pool) th.join();

    double elapsed = chrono::duration<double>(chrono::steady_clock::now() - t_start).count();
    ostringstream ss;
    ss << "{\n"
       << "  \"mode\": \"" << mode << "\",\n"
       << "  \"elapsed_s\": " << fixed << setprecision(2) << elapsed << ",\n"
       << "  \"threads\": " << threads << ",\n"
       << "  \"max_abs\": " << max_abs << ",\n"
       << "  \"target_rank\": " << target_rank << ",\n"
       << "  \"attempts\": " << attempts << ",\n"
       << "  \"reduced_23\": " << reduced_23 << ",\n"
       << "  \"reduced_below23\": " << reduced_below23 << ",\n"
       << "  \"new_z\": " << new_z << ",\n"
       << "  \"nonbin_z\": " << nonbin_z << ",\n"
       << "  \"nonbin_le63\": " << nonbin_le63 << ",\n"
       << "  \"nonbin_le60\": " << nonbin_le60 << ",\n"
       << "  \"bin_le60\": " << bin_le60 << ",\n"
       << "  \"mod2_zero_term_cnt\": " << mod2_zero_term_cnt << ",\n"
       << "  \"mod2_rank_ne23\": " << mod2_rank_ne23 << ",\n"
       << "  \"mod2_outside_big\": " << mod2_outside_big << ",\n"
       << "  \"nonbin_mod2_outside_big\": " << nonbin_mod2_outside_big << ",\n"
       << "  \"min_d_all\": " << min_d_all << ",\n"
       << "  \"min_d_nonbin\": " << min_d_nonbin << ",\n"
       << "  \"min_m2_d\": " << min_m2_d << ",\n"
       << "  \"min_floor_bin\": " << min_floor_bin << ",\n"
       << "  \"min_floor_nonbin\": " << min_floor_nonbin << ",\n"
       << "  \"aligned_le52_nonbin\": " << aligned_le52_nonbin << ",\n"
       << "  \"aligned_le52_bin\": " << aligned_le52_bin << ",\n"
       << "  \"saved\": " << saved << ",\n"
       << "  \"d_hist_nonbin\": {";
    bool first = true;
    for (auto& [k, v] : d_hist_nonbin) { if (!first) ss << ","; first = false; ss << "\"" << k << "\":" << v; }
    ss << "},\n  \"d_hist_bin\": {";
    first = true;
    for (auto& [k, v] : d_hist_bin) { if (!first) ss << ","; first = false; ss << "\"" << k << "\":" << v; }
    ss << "},\n  \"floor_hist_nonbin\": {";
    first = true;
    for (auto& [k, v] : floor_hist_nonbin) { if (!first) ss << ","; first = false; ss << "\"" << k << "\":" << v; }
    ss << "},\n  \"mod2_sizes_nonbin\": {";
    first = true;
    for (auto it = mod2_comp_hist_nonbin.rbegin(); it != mod2_comp_hist_nonbin.rend(); ++it) {
        if (!first) ss << ","; first = false;
        ss << "\"" << it->first << "\":{\"cnt\":" << it->second << ",\"min_d\":" << min_d_nonbin_by_mod2size[it->first] << "}";
    }
    ss << "},\n  \"mod2_sizes_bin\": {";
    first = true;
    for (auto it = mod2_comp_hist_bin.rbegin(); it != mod2_comp_hist_bin.rend(); ++it) {
        if (!first) ss << ","; first = false;
        ss << "\"" << it->first << "\":" << it->second;
    }
    ss << "}\n}\n";
    cout << ss.str();
    ofstream out(out_dir + "/" + mode + "_summary.json");
    out << ss.str();
    return 0;
}
