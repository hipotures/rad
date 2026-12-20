#include <algorithm>
#include <array>
#include <atomic>
#include <chrono>
#include <cstdint>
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

using F2Row = array<uint16_t, 3>;
struct DynF2 {
    vector<uint16_t> leg[3];
    size_t rank() const { return leg[0].size(); }
};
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

static inline uint64_t hash_fix(const FixF2& m) {
    array<F2Row, 23> terms;
    for (int i = 0; i < 23; ++i) terms[i] = {m[0][i], m[1][i], m[2][i]};
    sort(terms.begin(), terms.end());
    uint64_t h = 0xcbf29ce484222325ULL ^ uint64_t('F');
    h *= 0x100000001b3ULL;
    for (auto& t : terms) {
        for (int l = 0; l < 3; ++l) {
            h ^= t[l];
            h *= 0x100000001b3ULL;
        }
    }
    return mix64(h);
}

static inline uint64_t hash_dyn(const DynF2& m) {
    size_t n = m.rank();
    vector<F2Row> terms(n);
    for (size_t i = 0; i < n; ++i) terms[i] = {m.leg[0][i], m.leg[1][i], m.leg[2][i]};
    sort(terms.begin(), terms.end());
    uint64_t h = 0xcbf29ce484222325ULL ^ uint64_t('D');
    h *= 0x100000001b3ULL;
    for (auto& t : terms) {
        for (int l = 0; l < 3; ++l) {
            h ^= t[l];
            h *= 0x100000001b3ULL;
        }
    }
    return mix64(h);
}

static bool valid_dyn_f2(const DynF2& m) {
    size_t r = m.rank();
    if (m.leg[1].size() != r || m.leg[2].size() != r) return false;
    for (int a = 0; a < 9; ++a) {
        for (int b = 0; b < 9; ++b) {
            for (int c = 0; c < 9; ++c) {
                uint32_t parity = 0;
                for (size_t t = 0; t < r; ++t) {
                    parity ^= ((m.leg[0][t] >> a) & (m.leg[1][t] >> b) & (m.leg[2][t] >> c) & 1u);
                }
                uint32_t rhs = (a % 3 == b / 3 && c == 3 * (a / 3) + b % 3) ? 1u : 0u;
                if (parity != rhs) return false;
            }
        }
    }
    return true;
}

static array<uint8_t, 3> leg_counts_fix(const FixF2& m) {
    array<uint8_t, 3> res;
    for (int l = 0; l < 3; ++l) {
        auto rows = m[l];
        sort(rows.begin(), rows.end());
        uint8_t cnt = 1;
        for (int i = 1; i < 23; ++i) if (rows[i] != rows[i - 1]) ++cnt;
        res[l] = cnt;
    }
    return res;
}

static int sum_d_fix(const FixF2& m) {
    auto c = leg_counts_fix(m);
    return int(c[0]) + int(c[1]) + int(c[2]);
}

static int leg_distinct_dyn(const DynF2& m) {
    int total = 0;
    uint16_t buf[64];
    size_t n = m.rank();
    for (int l = 0; l < 3; ++l) {
        for (size_t i = 0; i < n; ++i) buf[i] = m.leg[l][i];
        sort(buf, buf + n);
        int cnt = (n > 0) ? 1 : 0;
        for (size_t i = 1; i < n; ++i) if (buf[i] != buf[i - 1]) ++cnt;
        total += cnt;
    }
    return total;
}

static int leg_collisions_dyn(const DynF2& m) {
    int col = 0;
    uint16_t buf[64];
    size_t n = m.rank();
    for (int l = 0; l < 3; ++l) {
        for (size_t i = 0; i < n; ++i) buf[i] = m.leg[l][i];
        sort(buf, buf + n);
        size_t i = 0;
        while (i < n) {
            size_t j = i + 1;
            while (j < n && buf[j] == buf[i]) ++j;
            int k = int(j - i);
            col += k * (k - 1) / 2;
            i = j;
        }
    }
    return col;
}

static int popcount_sum_fix(const FixF2& m) {
    int s = 0;
    for (int l = 0; l < 3; ++l)
        for (int t = 0; t < 23; ++t)
            s += __builtin_popcount(m[l][t]);
    return s;
}

static DynF2 to_dyn(const FixF2& m) {
    DynF2 d;
    for (int l = 0; l < 3; ++l) d.leg[l].assign(m[l].begin(), m[l].end());
    return d;
}

static FixF2 to_fix(const DynF2& d) {
    FixF2 m;
    for (int l = 0; l < 3; ++l)
        for (int t = 0; t < 23; ++t)
            m[l][t] = d.leg[l][t];
    return m;
}

static bool flip_dyn_f2(DynF2& m, Rng& rng) {
    size_t n = m.rank();
    array<uint8_t, 3> ls;
    struct P { uint8_t l, i, j; };
    P pairs[1024];
    int np = 0;
    for (int l = 0; l < 3; ++l) {
        for (size_t i = 0; i < n; ++i) {
            uint16_t v = m.leg[l][i];
            for (size_t j = 0; j < i; ++j) {
                if (m.leg[l][j] == v) {
                    if (np < 1024) pairs[np++] = {(uint8_t)l, (uint8_t)i, (uint8_t)j};
                }
            }
        }
    }
    if (np == 0) return false;
    auto p = pairs[rng.pick(np)];
    int i = p.i, j = p.j;
    if (rng.pick(2) == 0) swap(i, j);
    int a = (p.l + 1) % 3, b = (p.l + 2) % 3;
    uint16_t na = m.leg[a][i] ^ m.leg[a][j];
    uint16_t nb = m.leg[b][j] ^ m.leg[b][i];
    if (na == 0 || nb == 0) return false;
    m.leg[a][i] = na;
    m.leg[b][j] = nb;
    return true;
}

static bool plus_dyn_f2(DynF2& m, Rng& rng) {
    size_t n = m.rank();
    if (n < 2) return false;
    for (int attempt = 0; attempt < 8; ++attempt) {
        size_t i = rng.pick(n);
        size_t j = (i + 1 + rng.pick(n - 1)) % n;
        int p0 = (int)rng.pick(3);
        int p1 = (p0 + 1 + (int)rng.pick(2)) % 3;
        int p2 = 3 - p0 - p1;
        if (m.leg[p0][i] == m.leg[p0][j] || m.leg[p1][i] == m.leg[p1][j] || m.leg[p2][i] == m.leg[p2][j])
            continue;
        uint16_t ai = m.leg[p0][i], aj = m.leg[p0][j];
        uint16_t bi = m.leg[p1][i], bj = m.leg[p1][j];
        uint16_t ci = m.leg[p2][i], cj = m.leg[p2][j];
        m.leg[p0][i] = ai;
        m.leg[p1][i] = bi;
        m.leg[p2][i] = ci ^ cj;
        m.leg[p0][j] = ai ^ aj;
        m.leg[p1][j] = bj;
        m.leg[p2][j] = cj;
        m.leg[p0].push_back(ai);
        m.leg[p1].push_back(bi ^ bj);
        m.leg[p2].push_back(cj);
        return true;
    }
    return false;
}

// Guided plus: sample several candidates and pick best collision/distinct-leg delta
static bool plus_guided_f2(DynF2& m, Rng& rng, bool favor_shared) {
    size_t n = m.rank();
    if (n < 2) return false;
    bool found = false;
    int best_score = -1000000;
    DynF2 best;
    int tries = 10;
    for (int t = 0; t < tries; ++t) {
        size_t i = rng.pick(n);
        size_t j = (i + 1 + rng.pick(n - 1)) % n;
        int p0 = (int)rng.pick(3);
        int p1 = (p0 + 1 + (int)rng.pick(2)) % 3;
        int p2 = 3 - p0 - p1;
        uint16_t ai = m.leg[p0][i], aj = m.leg[p0][j];
        uint16_t bi = m.leg[p1][i], bj = m.leg[p1][j];
        uint16_t ci = m.leg[p2][i], cj = m.leg[p2][j];
        if (ai == aj || bi == bj || ci == cj) continue;
        // Count how many existing vectors match the 3 new vectors
        uint16_t nc = ci ^ cj, na = ai ^ aj, nb = bi ^ bj;
        int hits = 0;
        for (size_t k = 0; k < n; ++k) {
            if (m.leg[p2][k] == nc) hits += 2;
            if (m.leg[p0][k] == na) hits += 2;
            if (m.leg[p1][k] == nb) hits += 2;
        }
        int sc = favor_shared ? hits : -(__builtin_popcount(nc) + __builtin_popcount(na) + __builtin_popcount(nb));
        if (!found || sc > best_score) {
            found = true;
            best_score = sc;
            best = m;
            best.leg[p0][i] = ai; best.leg[p1][i] = bi; best.leg[p2][i] = nc;
            best.leg[p0][j] = na; best.leg[p1][j] = bj; best.leg[p2][j] = cj;
            best.leg[p0].push_back(ai); best.leg[p1].push_back(nb); best.leg[p2].push_back(cj);
        }
    }
    if (!found) return false;
    m = move(best);
    return true;
}

// Split move (r -> r+1): split one term u x v x w on leg l into u1 + u2,
// preferring u1 to match an existing vector in leg l (or sparse split).
static bool split_dyn_f2(DynF2& m, Rng& rng, bool match_existing) {
    size_t n = m.rank();
    if (n >= 40) return false;
    for (int attempt = 0; attempt < 8; ++attempt) {
        size_t i = rng.pick(n);
        int l = (int)rng.pick(3);
        uint16_t u = m.leg[l][i];
        uint16_t u1 = 0, u2 = 0;
        if (match_existing) {
            size_t k = rng.pick(n);
            u1 = m.leg[l][k];
            u2 = u ^ u1;
            if (u1 == 0 || u2 == 0 || u1 == u) continue;
        } else {
            int pc = __builtin_popcount(u);
            if (pc < 2) continue;
            // pick a nonempty proper subset of bits of u
            while (true) {
                uint16_t mask = (uint16_t)(rng.next() & u);
                if (mask != 0 && mask != u) { u1 = mask; u2 = u ^ mask; break; }
            }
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

static void reduce_dyn_f2(DynF2& m) {
    while (true) {
        size_t n = m.rank();
        bool merged = false;
        for (size_t i = 0; i < n && !merged; ++i) {
            for (size_t j = 0; j < i; ++j) {
                int eq = 0, diff = 0;
                for (int l = 0; l < 3; ++l) {
                    if (m.leg[l][i] == m.leg[l][j]) ++eq;
                    else diff = l;
                }
                if (eq >= 2) {
                    if (eq == 3 || (m.leg[diff][i] ^ m.leg[diff][j]) == 0) {
                        for (int l = 0; l < 3; ++l) {
                            m.leg[l][i] = m.leg[l].back(); m.leg[l].pop_back();
                            m.leg[l][j] = m.leg[l].back(); m.leg[l].pop_back();
                        }
                    } else {
                        m.leg[diff][j] ^= m.leg[diff][i];
                        for (int l = 0; l < 3; ++l) {
                            m.leg[l][i] = m.leg[l].back(); m.leg[l].pop_back();
                        }
                    }
                    merged = true;
                    break;
                }
            }
        }
        if (!merged) break;
    }
}

static vector<uint64_t> bfs_component_hashes(const FixF2& seed, size_t limit, bool& capped) {
    unordered_set<uint64_t> seen;
    seen.reserve(min(limit, size_t(25000)) * 2);
    queue<FixF2> q;
    uint64_t sh = hash_fix(seed);
    seen.insert(sh);
    q.push(seed);
    capped = false;
    while (!q.empty()) {
        FixF2 m = q.front();
        q.pop();
        for (int l = 0; l < 3; ++l) {
            int a = (l + 1) % 3, b = (l + 2) % 3;
            for (int i = 0; i < 23; ++i) {
                uint16_t v = m[l][i];
                for (int j = 0; j < i; ++j) {
                    if (m[l][j] != v) continue;
                    int xs[2] = {i, j};
                    int ys[2] = {j, i};
                    for (int d = 0; d < 2; ++d) {
                        int x = xs[d], y = ys[d];
                        uint16_t na = m[a][x] ^ m[a][y];
                        uint16_t nb = m[b][y] ^ m[b][x];
                        if (na == 0 || nb == 0) continue;
                        FixF2 nm = m;
                        nm[a][x] = na;
                        nm[b][y] = nb;
                        uint64_t h = hash_fix(nm);
                        if (seen.insert(h).second) {
                            if (seen.size() >= limit) {
                                capped = true;
                                return vector<uint64_t>(seen.begin(), seen.end());
                            }
                            q.push(nm);
                        }
                    }
                }
            }
        }
    }
    return vector<uint64_t>(seen.begin(), seen.end());
}

// Exact GF(2) mod-4 sign lifter matching ring51/lift.rs
struct Bits10 {
    uint64_t w[10] = {};
    bool get(int i) const { return (w[i >> 6] >> (i & 63)) & 1ULL; }
    void flip(int i) { w[i >> 6] ^= 1ULL << (i & 63); }
    void xor_with(const Bits10& o) { for (int i = 0; i < 10; ++i) w[i] ^= o.w[i]; }
    int pivot() const {
        for (int i = 0; i < 10; ++i) if (w[i]) return (i << 6) + __builtin_ctzll(w[i]);
        return -1;
    }
};

struct LiftResult {
    bool liftable = false;
    int free_bits = -1;
    int min_z_d = 999;
    bool has_valid = false;
    array<array<array<int, 9>, 23>, 3> best_model{};
};

static bool valid_z_model(const array<array<array<int, 9>, 23>, 3>& x) {
    for (int a = 0; a < 9; ++a) {
        for (int b = 0; b < 9; ++b) {
            for (int c = 0; c < 9; ++c) {
                int s = 0;
                for (int m = 0; m < 23; ++m) s += x[0][m][a] * x[1][m][b] * x[2][m][c];
                int rhs = (a % 3 == b / 3 && c == 3 * (a / 3) + b % 3) ? 1 : 0;
                if (s != rhs) return false;
            }
        }
    }
    return true;
}

static int sum_d_z(const array<array<array<int, 9>, 23>, 3>& m) {
    int total = 0;
    for (int l = 0; l < 3; ++l) {
        array<array<int, 9>, 23> rows;
        for (int t = 0; t < 23; ++t) {
            int sgn = 1;
            for (int k = 0; k < 9; ++k) if (m[l][t][k] != 0) { sgn = (m[l][t][k] < 0) ? -1 : 1; break; }
            for (int k = 0; k < 9; ++k) rows[t][k] = m[l][t][k] * sgn;
        }
        sort(rows.begin(), rows.end());
        int cnt = 1;
        for (int t = 1; t < 23; ++t) if (rows[t] != rows[t - 1]) ++cnt;
        total += cnt;
    }
    return total;
}

static bool insert_eq(vector<Bits10>& rows, Bits10 eq) {
    while (true) {
        int p = eq.pivot();
        if (p < 0) return true;
        if (p == 621) return false;
        if (rows[p].pivot() < 0) { rows[p] = eq; return true; }
        eq.xor_with(rows[p]);
    }
}

static LiftResult lift_f2(const FixF2& f2, int max_enum = 4096) {
    LiftResult res;
    vector<int> support;
    uint8_t b[621];
    for (int l = 0; l < 3; ++l)
        for (int t = 0; t < 23; ++t)
            for (int k = 0; k < 9; ++k) {
                int idx = 207 * l + 9 * t + k;
                b[idx] = (f2[l][t] >> k) & 1;
                if (b[idx]) support.push_back(idx);
            }
    vector<Bits10> rows(621);
    int first[2][23] = {};
    for (int l = 0; l < 3; ++l) {
        for (int t = 0; t < 23; ++t) {
            int k = -1;
            for (int j = 0; j < 9; ++j) if (b[207 * l + 9 * t + j]) { k = j; break; }
            if (k < 0) return res;
            if (l < 2) {
                int p = 207 * l + 9 * t + k;
                first[l][t] = p;
                rows[p].flip(p);
            }
        }
    }
    for (int a = 0; a < 9; ++a) {
        for (int bb = 0; bb < 9; ++bb) {
            for (int c = 0; c < 9; ++c) {
                Bits10 eq;
                int n = 0;
                for (int t = 0; t < 23; ++t) {
                    int i0 = 9 * t + a, i1 = 207 + 9 * t + bb, i2 = 414 + 9 * t + c;
                    if (b[i0] && b[i1] && b[i2]) {
                        ++n;
                        eq.flip(i0); eq.flip(i1); eq.flip(i2);
                    }
                }
                int rhs = (a % 3 == bb / 3 && c == 3 * (a / 3) + bb % 3) ? 1 : 0;
                int delta = n - rhs;
                if (delta & 1) return res;
                if ((delta & 3) != 0) eq.flip(621);
                if (!insert_eq(rows, eq)) return res;
            }
        }
    }
    vector<Bits10> basis(621);
    auto flip_axis = [](int i, int axis) {
        int leg = i / 207;
        int u = (leg == 1) ? 3 : 0;
        int v = (leg == 0) ? 3 : 6;
        int r = (i % 9) / 3, col = i % 3;
        return (axis == u + r) || (axis == v + col);
    };
    for (int axis = 0; axis < 9; ++axis) {
        Bits10 g;
        for (int i : support) {
            int leg = i / 207;
            int t = (i % 207) / 9;
            bool val = flip_axis(i, axis)
                ^ (leg != 1 && flip_axis(first[0][t], axis))
                ^ (leg != 0 && flip_axis(first[1][t], axis));
            if (val) g.flip(i);
        }
        insert_eq(basis, g);
    }
    for (int i = 0; i < 621; ++i) {
        int p = basis[i].pivot();
        if (p >= 0) {
            Bits10 eq;
            eq.flip(p);
            insert_eq(rows, eq);
        }
    }
    vector<int> free_vars;
    for (int i : support) if (rows[i].pivot() < 0) free_vars.push_back(i);
    res.liftable = true;
    res.free_bits = (int)free_vars.size();
    if (res.free_bits > 16) return res;
    int limit = min(1 << res.free_bits, max_enum);
    for (int mask = 0; mask < limit; ++mask) {
        Bits10 x;
        x.flip(621);
        for (int j = 0; j < res.free_bits; ++j) if ((mask >> j) & 1) x.flip(free_vars[j]);
        for (int idx = (int)support.size() - 1; idx >= 0; --idx) {
            int i = support[idx];
            int par = 0;
            for (int w = 0; w < 10; ++w) par ^= __builtin_popcountll(rows[i].w[w] & x.w[w]);
            if (par & 1) x.flip(i);
        }
        array<array<array<int, 9>, 23>, 3> m{};
        for (int i : support) m[i / 207][(i % 207) / 9][i % 9] = x.get(i) ? -1 : 1;
        if (valid_z_model(m)) {
            int zd = sum_d_z(m);
            if (!res.has_valid || zd < res.min_z_d) {
                res.has_valid = true;
                res.min_z_d = zd;
                res.best_model = m;
            }
        }
    }
    return res;
}

struct Seed {
    string name;
    FixF2 m;
};

static vector<Seed> load_seeds(const string& path) {
    vector<Seed> out;
    ifstream in(path);
    string name;
    while (in >> name) {
        FixF2 m;
        for (int l = 0; l < 3; ++l)
            for (int t = 0; t < 23; ++t) {
                int v; in >> v; m[l][t] = (uint16_t)v;
            }
        if (!valid_dyn_f2(to_dyn(m))) {
            cerr << "INVALID F2 seed: " << name << endl;
            exit(1);
        }
        out.push_back({name, m});
    }
    return out;
}

static string json_fix(const FixF2& m) {
    ostringstream oss;
    oss << "[";
    for (int l = 0; l < 3; ++l) {
        if (l) oss << ",";
        oss << "[";
        for (int t = 0; t < 23; ++t) {
            if (t) oss << ",";
            oss << m[l][t];
        }
        oss << "]";
    }
    oss << "]";
    return oss.str();
}

int main(int argc, char** argv) {
    if (argc < 2) {
        cerr << "Usage: f2_escape <mode> <seconds> <threads> <seed> <seeds_file> <out_dir>\n";
        cerr << "  or: f2_escape lift_seeds <seeds_file> <out_z_file>\n";
        return 1;
    }
    string mode = argv[1];
    if (mode == "lift_seeds") {
        auto seeds = load_seeds(argv[2]);
        ofstream out(argv[3]);
        for (auto& s : seeds) {
            if (s.name == "c4096_d60" || s.name == "c1_19_0" || s.name == "c1_19_1" || s.name == "novel_3072_d61") {
                bool cap = false;
                auto ch = bfs_component_hashes(s.m, 50000, cap);
                auto lr = lift_f2(s.m, 4096);
                cout << "Seed " << s.name << " comp=" << ch.size() << (cap ? "+" : "")
                     << " f2_d=" << sum_d_fix(s.m)
                     << " liftable=" << lr.liftable << " free=" << lr.free_bits
                     << " has_valid=" << lr.has_valid << " min_z_d=" << lr.min_z_d << endl;
                if (lr.has_valid) {
                    out << s.name;
                    for (int l = 0; l < 3; ++l)
                        for (int t = 0; t < 23; ++t)
                            for (int k = 0; k < 9; ++k)
                                out << " " << lr.best_model[l][t][k];
                    out << "\n";
                }
            }
        }
        return 0;
    }

    int seconds = stoi(argv[2]);
    int threads = min(4, stoi(argv[3]));
    uint64_t base_seed = stoull(argv[4]);
    string seeds_file = argv[5];
    string out_dir = argv[6];

    auto seeds = load_seeds(seeds_file);
    cout << "[" << mode << "] loaded " << seeds.size() << " seeds, threads=" << threads
         << ", seconds=" << seconds << endl;

    // Precompute exact hash sets for Class 0 (10560), Class 1 (13248), Class 4096 (4096)
    unordered_set<uint64_t> known_big;
    unordered_map<uint64_t, int> size_cache;
    for (auto& s : seeds) {
        if (s.name == "flat" || s.name == "c1_19_0" || s.name == "c4096_d60") {
            bool cap = false;
            auto hs = bfs_component_hashes(s.m, 25000, cap);
            cout << "  precomputed " << s.name << " size=" << hs.size() << (cap ? "+" : "") << endl;
            for (uint64_t h : hs) {
                known_big.insert(h);
                size_cache[h] = (int)hs.size();
            }
        }
    }

    // Shared mutable state guarded by mutex
    mutex mtx;
    unordered_set<uint64_t> seen_states;
    seen_states.reserve(500000);
    map<int, uint64_t> comp_hist;
    map<int, int> min_d_by_size;
    map<string, uint64_t> profile_hist;
    map<int, uint64_t> d_hist;
    vector<FixF2> elites;
    for (auto& s : seeds) elites.push_back(s.m);

    uint64_t attempts = 0, reduced = 0, reduced_below23 = 0, new_states = 0, novel_states = 0;
    uint64_t hit_known_big = 0;
    int min_d_seen = 999, min_leg_seen = 999, max_comp_seen = 0;
    int max_novel_comp_seen = 0;
    int saved_novel = 0;
    uint64_t novel_d60_count = 0, d59_count = 0;
    map<int, int> saved_per_size;

    ofstream disc_out(out_dir + "/" + mode + "_discoveries.jsonl");

    auto t_start = chrono::steady_clock::now();
    atomic<bool> stop{false};

    auto worker = [&](int tid) {
        Rng rng(mix64(base_seed + uint64_t(tid + 1) * 0xbf58476d1ce4e5b9ULL));
        uint64_t loc_att = 0, loc_red = 0, loc_b23 = 0, loc_known = 0;
        vector<FixF2> local_elites = elites;

        while (!stop.load(memory_order_relaxed)) {
            auto now = chrono::steady_clock::now();
            if (chrono::duration_cast<chrono::seconds>(now - t_start).count() >= seconds) break;

            // Pick base state
            FixF2 base;
            if (rng.pick(4) == 0 || local_elites.empty()) {
                base = seeds[rng.pick(seeds.size())].m;
            } else {
                base = local_elites[rng.pick(local_elites.size())];
            }

            DynF2 cur = to_dyn(base);
            loc_att++;

            int target_rank = 27;
            int warmup = 36;
            bool use_split = false;
            bool guided_shared = false;
            bool guided_sparse = false;
            bool novelty = false;

            if (mode == "blind28") {
                target_rank = 28; warmup = 48;
            } else if (mode == "blind30_split") {
                target_rank = 30; warmup = 56; use_split = true;
            } else if (mode == "guided_lowd27") {
                target_rank = 27; warmup = 64; guided_shared = true; use_split = true;
            } else if (mode == "novelty27") {
                target_rank = 27; warmup = 56; novelty = true; use_split = true;
            } else if (mode == "sparse_minleg27") {
                target_rank = 27; warmup = 56; guided_sparse = true; use_split = true;
            } else if (mode == "ultra_rank32") {
                target_rank = 32; warmup = 72; use_split = true;
            } else {
                cerr << "Unknown mode: " << mode << endl;
                exit(1);
            }

            // Ascent phase: push rank up to target_rank
            while ((int)cur.rank() < target_rank) {
                bool ok = false;
                if (use_split && rng.pick(4) == 0) {
                    ok = split_dyn_f2(cur, rng, guided_shared || novelty);
                } else if (guided_shared) {
                    ok = plus_guided_f2(cur, rng, true);
                } else if (guided_sparse) {
                    ok = plus_guided_f2(cur, rng, false);
                } else {
                    ok = plus_dyn_f2(cur, rng);
                }
                if (!ok) break;
                int mini_flips = guided_shared ? 12 : 8;
                int cur_col = guided_shared ? leg_collisions_dyn(cur) : 0;
                for (int f = 0; f < mini_flips; ++f) {
                    if (guided_shared) {
                        DynF2 cand = cur;
                        if (flip_dyn_f2(cand, rng)) {
                            int nc = leg_collisions_dyn(cand);
                            if (nc >= cur_col || rng.uni() < 0.25) {
                                cur = move(cand);
                                cur_col = nc;
                            }
                        }
                    } else {
                        flip_dyn_f2(cur, rng);
                    }
                }
            }

            // Elevated-rank warmup
            if (guided_shared) {
                int cur_d = leg_distinct_dyn(cur);
                int cur_col = leg_collisions_dyn(cur);
                for (int f = 0; f < warmup; ++f) {
                    DynF2 cand = cur;
                    if (!flip_dyn_f2(cand, rng)) continue;
                    int nd = leg_distinct_dyn(cand);
                    int nc = leg_collisions_dyn(cand);
                    if (nd <= cur_d || nc >= cur_col || rng.uni() < 0.2) {
                        cur = move(cand); cur_d = nd; cur_col = nc;
                    }
                }
            } else if (guided_sparse) {
                for (int f = 0; f < warmup; ++f) {
                    DynF2 cand = cur;
                    if (!flip_dyn_f2(cand, rng)) continue;
                    // bias toward lower total popcount / lower distinct legs
                    int op = 0, np = 0;
                    for (int l = 0; l < 3; ++l)
                        for (size_t t = 0; t < cur.rank(); ++t) {
                            op += __builtin_popcount(cur.leg[l][t]);
                            np += __builtin_popcount(cand.leg[l][t]);
                        }
                    if (np <= op || rng.uni() < 0.25) cur = move(cand);
                }
            } else {
                for (int f = 0; f < warmup; ++f) flip_dyn_f2(cur, rng);
            }

            // Descent phase: reduce back to <= 23
            reduce_dyn_f2(cur);
            int max_desc = (target_rank >= 30) ? 450 : 320;
            for (int step = 0; step < max_desc && cur.rank() > 23; ++step) {
                if (guided_shared && step % 2 == 0) {
                    DynF2 cand = cur;
                    if (flip_dyn_f2(cand, rng)) {
                        int nc = leg_collisions_dyn(cand);
                        int oc = leg_collisions_dyn(cur);
                        if (nc >= oc || rng.uni() < 0.5) cur = move(cand);
                    }
                } else {
                    flip_dyn_f2(cur, rng);
                }
                reduce_dyn_f2(cur);
            }

            size_t r = cur.rank();
            if (r < 23) {
                loc_b23++;
                bool ok = valid_dyn_f2(cur);
                lock_guard<mutex> lk(mtx);
                cout << "HISTORIC ALERT: rank=" << r << " valid_f2=" << ok << endl;
                disc_out << "{\"alert\":\"rank_lt_23\",\"rank\":" << r << ",\"valid\":" << (ok ? "true" : "false") << "}\n";
                disc_out.flush();
                continue;
            }
            if (r != 23) continue;
            loc_red++;

            FixF2 m = to_fix(cur);
            // Downhill F2 flips
            int cur_d = sum_d_fix(m);
            auto cur_prof = leg_counts_fix(m);
            int cur_minl = min({cur_prof[0], cur_prof[1], cur_prof[2]});
            int cur_pc = guided_sparse ? popcount_sum_fix(m) : 0;
            int polish = guided_sparse ? 64 : 40;
            for (int step = 0; step < polish; ++step) {
                DynF2 dm = to_dyn(m);
                if (!flip_dyn_f2(dm, rng)) break;
                FixF2 nm = to_fix(dm);
                int nd = sum_d_fix(nm);
                auto np = leg_counts_fix(nm);
                int nminl = min({np[0], np[1], np[2]});
                if (guided_sparse) {
                    int npc = popcount_sum_fix(nm);
                    if (make_tuple(nminl, nd, npc) <= make_tuple(cur_minl, cur_d, cur_pc)) {
                        m = nm; cur_d = nd; cur_prof = np; cur_minl = nminl; cur_pc = npc;
                    }
                } else {
                    if (nd <= cur_d) {
                        m = nm; cur_d = nd; cur_prof = np; cur_minl = nminl;
                    }
                }
            }

            uint64_t h = hash_fix(m);
            if (known_big.count(h)) {
                loc_known++;
                if (novelty) continue; // skip storing known big basins in novelty mode
            }

            // Compute component size only for unseen hashes
            bool is_new = false;
            int cached_sz = -1;
            {
                lock_guard<mutex> lk(mtx);
                if (seen_states.insert(h).second) {
                    is_new = true;
                    auto it = size_cache.find(h);
                    if (it != size_cache.end()) cached_sz = it->second;
                }
            }
            if (!is_new) continue;

            int csz = cached_sz;
            bool capped = false;
            vector<uint64_t> comp_hashes;
            if (csz < 0) {
                comp_hashes = bfs_component_hashes(m, 50000, capped);
                csz = (int)comp_hashes.size();
            }
            bool is_novel_comp = capped || (csz != 4096 && csz != 10560 && csz != 13248);

            // Check liftability if interesting
            bool do_lift = (cur_d <= 60 && is_novel_comp) || cur_d <= 59 || csz > 13248 || capped || (is_novel_comp && csz >= 3000);
            LiftResult lr;
            bool valid_ok = false;
            if (do_lift) {
                valid_ok = valid_dyn_f2(to_dyn(m));
                if (valid_ok) lr = lift_f2(m, 1024);
            }

            {
                lock_guard<mutex> lk(mtx);
                new_states++;
                if (is_novel_comp) novel_states++;
                comp_hist[csz]++;
                if (!min_d_by_size.count(csz) || cur_d < min_d_by_size[csz]) min_d_by_size[csz] = cur_d;
                d_hist[cur_d]++;
                auto sp = cur_prof;
                sort(sp.begin(), sp.end());
                string pkey = to_string(sp[0]) + "," + to_string(sp[1]) + "," + to_string(sp[2]);
                profile_hist[pkey]++;

                if (cur_d < min_d_seen) min_d_seen = cur_d;
                if (cur_minl < min_leg_seen) min_leg_seen = cur_minl;
                if (csz > max_comp_seen) max_comp_seen = csz;
                if (is_novel_comp && csz > max_novel_comp_seen) max_novel_comp_seen = csz;
                if (cur_d <= 59) d59_count++;
                if (is_novel_comp && cur_d <= 60) novel_d60_count++;

                if (!comp_hashes.empty() && size_cache.size() < 400000) {
                    for (uint64_t ch : comp_hashes) size_cache[ch] = csz;
                }

                // Update elites
                if (novelty) {
                    if (is_novel_comp && (csz >= 500 || cur_d <= 63)) {
                        if (local_elites.size() < 256) local_elites.push_back(m);
                        else local_elites[rng.pick(local_elites.size())] = m;
                    }
                } else if (guided_sparse) {
                    if (cur_minl <= 19 || cur_d <= 61) {
                        if (local_elites.size() < 256) local_elites.push_back(m);
                        else local_elites[rng.pick(local_elites.size())] = m;
                    }
                } else if (is_novel_comp || cur_d <= 61) {
                    if (local_elites.size() < 256) local_elites.push_back(m);
                    else local_elites[rng.pick(local_elites.size())] = m;
                }

                // Save remarkable finds
                bool save = false;
                if (cur_d <= 59 || csz > 13248 || capped || (is_novel_comp && cur_d <= 60)) save = true;
                else if (is_novel_comp && csz >= 3072 && saved_per_size[csz] < 3) save = true;
                else if (cur_minl <= 18 && saved_per_size[-1] < 10) { saved_per_size[-1]++; save = true; }
                if (save && saved_novel < 200) {
                    saved_novel++;
                    if (is_novel_comp) saved_per_size[csz]++;
                    disc_out << "{\"mode\":\"" << mode
                             << "\",\"hash\":" << h
                             << ",\"comp_size\":" << csz
                             << ",\"capped\":" << (capped ? "true" : "false")
                             << ",\"sum_d_f2\":" << cur_d
                             << ",\"profile\":[" << (int)cur_prof[0] << "," << (int)cur_prof[1] << "," << (int)cur_prof[2] << "]"
                             << ",\"valid_f2\":" << (valid_ok ? "true" : "false")
                             << ",\"liftable\":" << (lr.liftable ? "true" : "false")
                             << ",\"min_z_d\":" << (lr.has_valid ? to_string(lr.min_z_d) : "null")
                             << ",\"f2\":" << json_fix(m) << "}\n";
                    disc_out.flush();
                    if (cur_d <= 59 || csz > 13248 || capped || (is_novel_comp && cur_d <= 60)) {
                        cout << "ALERT [" << mode << "] hash=" << h << " comp=" << csz << (capped ? "+" : "")
                             << " d=" << cur_d << " prof=" << pkey
                             << " liftable=" << lr.liftable << " min_z_d=" << lr.min_z_d << endl;
                    }
                }
            }
        }
        lock_guard<mutex> lk(mtx);
        attempts += loc_att;
        reduced += loc_red;
        reduced_below23 += loc_b23;
        hit_known_big += loc_known;
    };

    vector<thread> pool;
    for (int t = 0; t < threads; ++t) pool.emplace_back(worker, t);
    for (auto& th : pool) th.join();

    double elapsed = chrono::duration<double>(chrono::steady_clock::now() - t_start).count();

    // Print concise JSON summary
    ostringstream summary;
    summary << "{\n"
            << "  \"mode\": \"" << mode << "\",\n"
            << "  \"elapsed_s\": " << fixed << setprecision(2) << elapsed << ",\n"
            << "  \"threads\": " << threads << ",\n"
            << "  \"attempts\": " << attempts << ",\n"
            << "  \"reduced_23\": " << reduced << ",\n"
            << "  \"reduced_below23\": " << reduced_below23 << ",\n"
            << "  \"hit_known_big\": " << hit_known_big << ",\n"
            << "  \"new_states\": " << new_states << ",\n"
            << "  \"novel_states\": " << novel_states << ",\n"
            << "  \"min_d_seen\": " << min_d_seen << ",\n"
            << "  \"min_leg_seen\": " << min_leg_seen << ",\n"
            << "  \"max_comp_seen\": " << max_comp_seen << ",\n"
            << "  \"max_novel_comp_seen\": " << max_novel_comp_seen << ",\n"
            << "  \"d59_count\": " << d59_count << ",\n"
            << "  \"novel_d60_count\": " << novel_d60_count << ",\n"
            << "  \"saved_novel\": " << saved_novel << ",\n"
            << "  \"d_hist\": {";
    bool first = true;
    for (auto& [k, v] : d_hist) { if (!first) summary << ","; first = false; summary << "\"" << k << "\":" << v; }
    summary << "},\n  \"top_sizes\": {";
    first = true;
    for (auto it = comp_hist.rbegin(); it != comp_hist.rend(); ++it) {
        if (!first) summary << ","; first = false;
        summary << "\"" << it->first << "\":{\"cnt\":" << it->second << ",\"min_d\":" << min_d_by_size[it->first] << "}";
    }
    summary << "},\n  \"best_profiles\": {";
    first = true;
    int pc = 0;
    for (auto& [k, v] : profile_hist) {
        if (k.substr(0, 2) == "18" || k.substr(0, 2) == "19" || k == "20,20,20") {
            if (!first) summary << ","; first = false;
            summary << "\"" << k << "\":" << v;
            if (++pc >= 15) break;
        }
    }
    summary << "}\n}\n";
    cout << summary.str();
    ofstream out(out_dir + "/" + mode + "_summary.json");
    out << summary.str();
    return 0;
}
