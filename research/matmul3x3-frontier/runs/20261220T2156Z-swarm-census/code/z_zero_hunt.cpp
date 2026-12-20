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

static inline int row_mod2_pop(const Vec9& v) {
    int c = 0;
    for (int i = 0; i < 9; ++i) if (v[i] & 1) ++c;
    return c;
}

static inline bool row_has_even_nz(const Vec9& v) {
    for (int i = 0; i < 9; ++i) if (v[i] != 0 && ((v[i] & 1) == 0)) return true;
    return false;
}

static inline int min_mod2_pop_dyn(const DynZ& m, int& cnt_pop1, int& cnt_pop1_even, int& cnt_pop0) {
    int mn = 99;
    cnt_pop1 = 0; cnt_pop1_even = 0; cnt_pop0 = 0;
    size_t n = m.rank();
    for (int l = 0; l < 3; ++l) {
        for (size_t t = 0; t < n; ++t) {
            int p = row_mod2_pop(m.leg[l][t]);
            if (p < mn) mn = p;
            if (p == 0) cnt_pop0++;
            else if (p == 1) {
                cnt_pop1++;
                if (row_has_even_nz(m.leg[l][t])) cnt_pop1_even++;
            }
        }
    }
    return mn;
}

static inline int eq_sign(const Vec9& a, const Vec9& b) {
    int k = 0;
    for (int i = 0; i < 9; ++i) {
        if (a[i] == 0 && b[i] == 0) continue;
        if (a[i] == b[i]) { if (k == -1) return 0; k = 1; }
        else if (a[i] == -b[i]) { if (k == 1) return 0; k = -1; }
        else return 0;
    }
    return k;
}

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
    for (int a = 0; a < 9; ++a)
        for (int b = 0; b < 9; ++b)
            for (int c = 0; c < 9; ++c) {
                long long s = 0;
                for (size_t t = 0; t < r; ++t)
                    s += (long long)m.leg[0][t][a] * m.leg[1][t][b] * m.leg[2][t][c];
                int rhs = (a % 3 == b / 3 && c == 3 * (a / 3) + b % 3) ? 1 : 0;
                if (s != rhs) return false;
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
        for (int l = 0; l < 3; ++l) { h ^= t[l]; h *= 0x100000001b3ULL; }
    return mix64(h);
}

static int sum_d_z(const FixZ& m) {
    int total = 0;
    for (int l = 0; l < 3; ++l) {
        array<Vec9, 23> rows;
        for (int t = 0; t < 23; ++t) rows[t] = norm_v(m[l][t]);
        sort(rows.begin(), rows.end());
        int cnt = 1;
        for (int t = 1; t < 23; ++t) if (rows[t] != rows[t - 1]) ++cnt;
        total += cnt;
    }
    return total;
}

static int sum_d_f2(const FixF2& m) {
    int total = 0;
    for (int l = 0; l < 3; ++l) {
        auto rows = m[l];
        sort(rows.begin(), rows.end());
        int cnt = 1;
        for (int t = 1; t < 23; ++t) if (rows[t] != rows[t - 1]) ++cnt;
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
            for (int k = 0; k < 9; ++k) if (rows[t][k] != 0) { ++nz; if (rows[t][k] == 1) ++ones; }
            if (!(nz == 1 && ones == 1)) ++total;
        }
    }
    return total;
}

static int bfs_f2_size(const FixF2& seed, size_t limit, vector<uint64_t>& out_hashes) {
    unordered_set<uint64_t> seen;
    seen.reserve(min(limit, size_t(30000)) * 2);
    queue<FixF2> q;
    seen.insert(hash_fix_f2(seed));
    q.push(seed);
    while (!q.empty()) {
        FixF2 m = q.front(); q.pop();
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

static DynZ make_trivial_27() {
    DynZ d;
    for (int i = 0; i < 3; ++i)
        for (int j = 0; j < 3; ++j)
            for (int k = 0; k < 3; ++k) {
                Vec9 a{}, b{}, c{};
                a[3 * i + j] = 1;
                b[3 * j + k] = 1;
                c[3 * i + k] = 1;
                d.leg[0].push_back(a);
                d.leg[1].push_back(b);
                d.leg[2].push_back(c);
            }
    return d;
}

static bool flip_dyn_z(DynZ& m, Rng& rng, int max_abs, bool allow_s2) {
    size_t n = m.rank();
    struct P { uint8_t l, i, j; int8_t sig; };
    P pairs[1536];
    int np = 0;
    for (int l = 0; l < 3; ++l)
        for (size_t i = 0; i < n; ++i)
            for (size_t j = 0; j < i; ++j) {
                int s = eq_sign(m.leg[l][i], m.leg[l][j]);
                if (s != 0 && np < 1536) pairs[np++] = {(uint8_t)l, (uint8_t)i, (uint8_t)j, (int8_t)s};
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
        na[k] = (int8_t)xa; nb[k] = (int8_t)xb;
    }
    if (is_zero(na) || is_zero(nb)) return false;
    m.leg[a][i] = na; m.leg[b][j] = nb;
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

static bool reduce_dyn_z(DynZ& m, int max_abs) {
    bool any = false;
    while (true) {
        size_t n = m.rank();
        bool merged = false;
        for (size_t i = 0; i < n && !merged; ++i)
            for (size_t j = 0; j < i; ++j) {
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
                    merged = true; any = true;
                    break;
                }
                if (merged) break;
            }
        if (!merged) break;
    }
    return any;
}

struct Mod2Res { int zero_terms = 0; int rank = 0; FixF2 f2{}; };
static Mod2Res project_mod2(const FixZ& m) {
    Mod2Res res;
    vector<uint16_t> leg[3];
    for (int t = 0; t < 23; ++t) {
        uint16_t w[3] = {};
        bool any0 = false;
        for (int l = 0; l < 3; ++l) {
            for (int k = 0; k < 9; ++k) if (m[l][t][k] & 1) w[l] |= (uint16_t)(1u << k);
            if (w[l] == 0) any0 = true;
        }
        if (any0) res.zero_terms++;
        else for (int l = 0; l < 3; ++l) leg[l].push_back(w[l]);
    }
    while (true) {
        size_t n = leg[0].size();
        bool merged = false;
        for (size_t i = 0; i < n && !merged; ++i)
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
                    merged = true; break;
                }
            }
        if (!merged) break;
    }
    res.rank = (int)leg[0].size();
    if (res.rank == 23)
        for (int l = 0; l < 3; ++l) for (int t = 0; t < 23; ++t) res.f2[l][t] = leg[l][t];
    return res;
}

static DynZ to_dyn(const FixZ& m) {
    DynZ d;
    for (int l = 0; l < 3; ++l) d.leg[l].assign(m[l].begin(), m[l].end());
    return d;
}
static FixZ to_fix(const DynZ& d) {
    FixZ m;
    for (int l = 0; l < 3; ++l) for (int t = 0; t < 23; ++t) m[l][t] = d.leg[l][t];
    return m;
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
            for (int k = 0; k < 9; ++k) { if (k) oss << ","; oss << (int)m[l][t][k]; }
            oss << "]";
        }
        oss << "]";
    }
    oss << "]";
    return oss.str();
}

static vector<FixZ> load_z_seeds(const string& path) {
    vector<FixZ> out;
    ifstream in(path);
    string name;
    while (in >> name) {
        FixZ m;
        for (int l = 0; l < 3; ++l)
            for (int t = 0; t < 23; ++t)
                for (int k = 0; k < 9; ++k) { int v; in >> v; m[l][t][k] = (int8_t)v; }
        out.push_back(m);
    }
    return out;
}

int main(int argc, char** argv) {
    if (argc < 6) {
        cerr << "Usage: z_zero_hunt <from27_z|mod2_zero_bias> <seconds> <threads> <seed> <seeds_z_file> <out_dir>\n";
        return 1;
    }
    string mode = argv[1];
    int seconds = stoi(argv[2]);
    int threads = min(4, stoi(argv[3]));
    uint64_t base_seed = stoull(argv[4]);
    string seeds_file = argv[5];
    string out_dir = argv[6];

    auto seeds = load_z_seeds(seeds_file);
    DynZ triv = make_trivial_27();
    if (!valid_dyn_z(triv)) { cerr << "Trivial 27 invalid!\n"; return 1; }
    cout << "[" << mode << "] trivial_27 verified 729/729, loaded " << seeds.size()
         << " Z seeds, threads=" << threads << ", seconds=" << seconds << endl;

    // Precompute known big F2 hashes
    unordered_map<uint64_t, int> f2_cache;
    for (auto& s : seeds) {
        auto mr = project_mod2(s);
        if (mr.rank == 23) {
            uint64_t fh = hash_fix_f2(mr.f2);
            if (!f2_cache.count(fh)) {
                vector<uint64_t> hs;
                int sz = bfs_f2_size(mr.f2, 30000, hs);
                for (uint64_t h : hs) f2_cache[h] = sz;
            }
        }
    }

    mutex mtx;
    unordered_set<uint64_t> seen_z;
    uint64_t restarts = 0, hits_23 = 0, hits_lt23 = 0, new_z = 0, nb_z = 0;
    uint64_t m2_zero_r23 = 0, m2_zero_elev = 0, m2_rank_ne23 = 0;
    uint64_t elev_pop1_even_states = 0, r23_pop1_even_states = 0;
    uint64_t d59_m2 = 0, d60_novel = 0, comp_gt_13248 = 0;
    int min_d_z = 999, min_d_f2 = 999, min_af = 999, max_comp = 0;
    map<int, uint64_t> m2_sizes;
    map<int, int> min_dz_by_size;
    map<int, uint64_t> r23_min_pop_hist, elev_min_pop_hist;
    map<int, uint64_t> r23_pop1_even_hist;
    map<int, uint64_t> best_rank_hist;
    ofstream out_jsonl(out_dir + "/" + mode + "_alerts.jsonl");

    auto t_start = chrono::steady_clock::now();

    auto worker = [&](int tid) {
        Rng rng(mix64(base_seed + uint64_t(tid + 1) * 0x9e3779b97f4a7c15ULL));
        int max_abs = (tid % 2 == 0) ? 2 : 3;
        bool allow_s2 = true;

        while (true) {
            if (chrono::duration_cast<chrono::seconds>(chrono::steady_clock::now() - t_start).count() >= seconds) break;

            if (mode == "from27_z") {
                DynZ cur = triv;
                int best_r = 27;
                // Mix pure flip+reduce and occasional plus
                bool use_plus = (rng.pick(3) == 0);
                int steps = 300;
                for (int s = 0; s < steps; ++s) {
                    if (use_plus && rng.pick(25) == 0 && cur.rank() <= 27) {
                        plus_dyn_z(cur, rng, max_abs);
                    } else {
                        flip_dyn_z(cur, rng, max_abs, allow_s2);
                    }
                    if (reduce_dyn_z(cur, max_abs)) {
                        if ((int)cur.rank() < best_r) best_r = (int)cur.rank();
                    }
                    int cp1, cp1e, cp0;
                    int mp = min_mod2_pop_dyn(cur, cp1, cp1e, cp0);
                    if (cp0 > 0 && cur.rank() >= 24) {
                        lock_guard<mutex> lk(mtx);
                        m2_zero_elev++;
                    }
                    if (cur.rank() <= 23) break;
                }
                {
                    lock_guard<mutex> lk(mtx);
                    restarts++;
                    best_rank_hist[best_r]++;
                    if (cur.rank() < 23) {
                        hits_lt23++;
                        bool ok = valid_dyn_z(cur);
                        cout << "HISTORIC Z RANK < 23 from27: rank=" << cur.rank() << " valid=" << ok << endl;
                        out_jsonl << "{\"alert\":\"rank_lt23\",\"rank\":" << cur.rank() << ",\"valid\":" << (ok ? "true" : "false") << "}\n";
                        out_jsonl.flush();
                    }
                }
                if (cur.rank() != 23) continue;
                FixZ m = to_fix(cur);
                uint64_t zh = hash_fix_z(m);
                bool is_new = false;
                { lock_guard<mutex> lk(mtx); hits_23++; is_new = seen_z.insert(zh).second; }
                if (!is_new) continue;

                int cp1, cp1e, cp0;
                int mp = min_mod2_pop_dyn(cur, cp1, cp1e, cp0);
                int ma = 0;
                for (int l = 0; l < 3; ++l) for (int t = 0; t < 23; ++t) for (int k = 0; k < 9; ++k) ma = max(ma, abs((int)m[l][t][k]));
                int dz = sum_d_z(m);
                int af = std_floor(m);
                auto mr = project_mod2(m);
                int csz = -1, m2d = 999;
                vector<uint64_t> hs;
                if (mr.rank == 23) {
                    m2d = sum_d_f2(mr.f2);
                    uint64_t fh = hash_fix_f2(mr.f2);
                    bool found = false;
                    { lock_guard<mutex> lk(mtx); auto it = f2_cache.find(fh); if (it != f2_cache.end()) { csz = it->second; found = true; } }
                    if (!found) csz = bfs_f2_size(mr.f2, 30000, hs);
                }
                bool alert = (mr.zero_terms > 0 || mr.rank != 23 || m2d <= 59 || csz > 13248 ||
                              (m2d == 60 && csz != 4096 && csz != 10560 && csz != 13248));
                bool ok = alert ? valid_dyn_z(cur) : true;
                {
                    lock_guard<mutex> lk(mtx);
                    new_z++;
                    if (ma >= 2) nb_z++;
                    if (!hs.empty() && f2_cache.size() < 400000) for (uint64_t h : hs) f2_cache[h] = csz;
                    r23_min_pop_hist[mp]++;
                    r23_pop1_even_hist[cp1e]++;
                    if (cp1e > 0) r23_pop1_even_states++;
                    if (mr.zero_terms > 0) m2_zero_r23++;
                    if (mr.rank != 23) m2_rank_ne23++;
                    if (dz < min_d_z) min_d_z = dz;
                    if (m2d < min_d_f2) min_d_f2 = m2d;
                    if (af < min_af) min_af = af;
                    if (csz > max_comp) max_comp = csz;
                    if (m2d <= 59) d59_m2++;
                    if (csz > 13248) comp_gt_13248++;
                    if (m2d == 60 && csz != 4096 && csz != 10560 && csz != 13248) d60_novel++;
                    if (mr.rank == 23) {
                        m2_sizes[csz]++;
                        if (!min_dz_by_size.count(csz) || dz < min_dz_by_size[csz]) min_dz_by_size[csz] = dz;
                    }
                    if (alert) {
                        cout << "ALERT [from27_z] dz=" << dz << " m2d=" << m2d << " csz=" << csz
                             << " m2zero=" << mr.zero_terms << " m2r=" << mr.rank << " max=" << ma << " valid=" << ok << endl;
                        out_jsonl << "{\"mode\":\"from27_z\",\"dz\":" << dz << ",\"m2d\":" << m2d
                                  << ",\"comp_size\":" << csz << ",\"m2_zero\":" << mr.zero_terms
                                  << ",\"m2_rank\":" << mr.rank << ",\"max_abs\":" << ma
                                  << ",\"valid\":" << (ok ? "true" : "false") << ",\"model\":" << json_z(m) << "}\n";
                        out_jsonl.flush();
                    }
                }
            } else {
                // mod2_zero_bias: aggressively steer rank 23->24/25->23 toward rows with min_mod2_pop -> 0!
                DynZ cur = to_dyn(seeds[rng.pick(seeds.size())]);
                int tr = (rng.pick(2) == 0) ? 24 : 25;
                // Ascent
                while ((int)cur.rank() < tr) {
                    if (!plus_dyn_z(cur, rng, max_abs)) break;
                    for (int f = 0; f < 6; ++f) flip_dyn_z(cur, rng, max_abs, allow_s2);
                }
                int cp1, cp1e, cp0;
                int mp = min_mod2_pop_dyn(cur, cp1, cp1e, cp0);
                // Guided elevated walk maximizing cnt_pop1_even and minimizing min_mod2_pop!
                int best_elev_mp = mp;
                int best_elev_p1e = cp1e;
                for (int f = 0; f < 64; ++f) {
                    DynZ cand = cur;
                    if (!flip_dyn_z(cand, rng, max_abs, allow_s2)) continue;
                    int np1, np1e, np0;
                    int nmp = min_mod2_pop_dyn(cand, np1, np1e, np0);
                    if (nmp < best_elev_mp) best_elev_mp = nmp;
                    if (np1e > best_elev_p1e) best_elev_p1e = np1e;
                    if (np0 > 0) {
                        lock_guard<mutex> lk(mtx);
                        m2_zero_elev++;
                    }
                    // Accept if reduces min_pop OR increases pop1_even OR increases pop1
                    if (make_tuple(nmp, -np1e, -np1) <= make_tuple(mp, -cp1e, -cp1) || rng.uni() < 0.25) {
                        cur = move(cand); mp = nmp; cp1 = np1; cp1e = np1e; cp0 = np0;
                    }
                }
                {
                    lock_guard<mutex> lk(mtx);
                    restarts++;
                    elev_min_pop_hist[best_elev_mp]++;
                    if (best_elev_p1e > 0) elev_pop1_even_states++;
                }
                // Reduce back to 23
                reduce_dyn_z(cur, max_abs);
                for (int step = 0; step < 220 && cur.rank() > 23; ++step) {
                    DynZ cand = cur;
                    if (flip_dyn_z(cand, rng, max_abs, allow_s2)) {
                        int np1, np1e, np0;
                        int nmp = min_mod2_pop_dyn(cand, np1, np1e, np0);
                        if (nmp == 0 || make_tuple(nmp, -np1e) <= make_tuple(mp, -cp1e) || rng.uni() < 0.5) {
                            cur = move(cand); mp = nmp; cp1 = np1; cp1e = np1e; cp0 = np0;
                        }
                    }
                    reduce_dyn_z(cur, max_abs);
                }
                if (cur.rank() < 23) {
                    lock_guard<mutex> lk(mtx);
                    hits_lt23++;
                    bool ok = valid_dyn_z(cur);
                    cout << "HISTORIC Z RANK < 23 mod2_zero_bias: rank=" << cur.rank() << " valid=" << ok << endl;
                    continue;
                }
                if (cur.rank() != 23) continue;
                // Extra guided rank-23 flips trying to force ANY row -> 0 mod 2!
                mp = min_mod2_pop_dyn(cur, cp1, cp1e, cp0);
                for (int f = 0; f < 40 && cp0 == 0; ++f) {
                    DynZ cand = cur;
                    if (!flip_dyn_z(cand, rng, max_abs, allow_s2)) continue;
                    int np1, np1e, np0;
                    int nmp = min_mod2_pop_dyn(cand, np1, np1e, np0);
                    if (np0 > 0 || make_tuple(nmp, -np1e, -np1) <= make_tuple(mp, -cp1e, -cp1) || rng.uni() < 0.2) {
                        cur = move(cand); mp = nmp; cp1 = np1; cp1e = np1e; cp0 = np0;
                    }
                }
                FixZ m = to_fix(cur);
                uint64_t zh = hash_fix_z(m);
                bool is_new = false;
                { lock_guard<mutex> lk(mtx); hits_23++; is_new = seen_z.insert(zh).second; }
                if (!is_new) continue;

                mp = min_mod2_pop_dyn(cur, cp1, cp1e, cp0);
                int ma = 0;
                for (int l = 0; l < 3; ++l) for (int t = 0; t < 23; ++t) for (int k = 0; k < 9; ++k) ma = max(ma, abs((int)m[l][t][k]));
                auto mr = project_mod2(m);
                int dz = sum_d_z(m);
                int af = std_floor(m);
                int m2d = (mr.rank == 23) ? sum_d_f2(mr.f2) : 999;
                bool alert = (mr.zero_terms > 0 || cp0 > 0 || mr.rank != 23 || m2d <= 59);
                bool ok = alert ? valid_dyn_z(cur) : true;
                {
                    lock_guard<mutex> lk(mtx);
                    new_z++;
                    if (ma >= 2) nb_z++;
                    r23_min_pop_hist[mp]++;
                    r23_pop1_even_hist[cp1e]++;
                    if (cp1e > 0) r23_pop1_even_states++;
                    if (mr.zero_terms > 0 || cp0 > 0) m2_zero_r23++;
                    if (mr.rank != 23) m2_rank_ne23++;
                    if (dz < min_d_z) min_d_z = dz;
                    if (m2d < min_d_f2) min_d_f2 = m2d;
                    if (af < min_af) min_af = af;
                    if (m2d <= 59) d59_m2++;
                    if (alert) {
                        cout << "ALERT [mod2_zero_bias] cp0=" << cp0 << " m2zero=" << mr.zero_terms
                             << " m2r=" << mr.rank << " dz=" << dz << " m2d=" << m2d << " valid=" << ok << endl;
                        out_jsonl << "{\"mode\":\"mod2_zero_bias\",\"cp0\":" << cp0 << ",\"m2_zero\":" << mr.zero_terms
                                  << ",\"m2_rank\":" << mr.rank << ",\"dz\":" << dz << ",\"m2d\":" << m2d
                                  << ",\"valid\":" << (ok ? "true" : "false") << ",\"model\":" << json_z(m) << "}\n";
                        out_jsonl.flush();
                    }
                }
            }
        }
    };

    vector<thread> pool;
    for (int t = 0; t < threads; ++t) pool.emplace_back(worker, t);
    for (auto& th : pool) th.join();

    double elapsed = chrono::duration<double>(chrono::steady_clock::now() - t_start).count();
    ostringstream ss;
    ss << "{\n"
       << "  \"mode\": \"" << mode << "\",\n"
       << "  \"elapsed_s\": " << fixed << setprecision(2) << elapsed << ",\n"
       << "  \"restarts\": " << restarts << ",\n"
       << "  \"hits_23\": " << hits_23 << ",\n"
       << "  \"hits_lt23\": " << hits_lt23 << ",\n"
       << "  \"new_z\": " << new_z << ",\n"
       << "  \"nb_z\": " << nb_z << ",\n"
       << "  \"m2_zero_elev\": " << m2_zero_elev << ",\n"
       << "  \"m2_zero_r23\": " << m2_zero_r23 << ",\n"
       << "  \"m2_rank_ne23\": " << m2_rank_ne23 << ",\n"
       << "  \"elev_pop1_even_states\": " << elev_pop1_even_states << ",\n"
       << "  \"r23_pop1_even_states\": " << r23_pop1_even_states << ",\n"
       << "  \"min_d_z\": " << min_d_z << ",\n"
       << "  \"min_d_f2\": " << min_d_f2 << ",\n"
       << "  \"min_af\": " << min_af << ",\n"
       << "  \"max_comp\": " << max_comp << ",\n"
       << "  \"d59_m2\": " << d59_m2 << ",\n"
       << "  \"d60_novel\": " << d60_novel << ",\n"
       << "  \"comp_gt_13248\": " << comp_gt_13248 << ",\n"
       << "  \"best_rank_hist\": {";
    bool f = true;
    for (auto& [k, v] : best_rank_hist) { if (!f) ss << ","; f = false; ss << "\"" << k << "\":" << v; }
    ss << "},\n  \"elev_min_pop_hist\": {"; f = true;
    for (auto& [k, v] : elev_min_pop_hist) { if (!f) ss << ","; f = false; ss << "\"" << k << "\":" << v; }
    ss << "},\n  \"r23_min_pop_hist\": {"; f = true;
    for (auto& [k, v] : r23_min_pop_hist) { if (!f) ss << ","; f = false; ss << "\"" << k << "\":" << v; }
    ss << "},\n  \"r23_pop1_even_hist\": {"; f = true;
    for (auto& [k, v] : r23_pop1_even_hist) { if (!f) ss << ","; f = false; ss << "\"" << k << "\":" << v; }
    ss << "},\n  \"m2_sizes\": {"; f = true;
    for (auto it = m2_sizes.rbegin(); it != m2_sizes.rend(); ++it) {
        if (!f) ss << ","; f = false;
        ss << "\"" << it->first << "\":{\"cnt\":" << it->second << ",\"min_dz\":" << min_dz_by_size[it->first] << "}";
    }
    ss << "}\n}\n";
    cout << ss.str();
    ofstream out(out_dir + "/" + mode + "_summary.json");
    out << ss.str();
    return 0;
}
