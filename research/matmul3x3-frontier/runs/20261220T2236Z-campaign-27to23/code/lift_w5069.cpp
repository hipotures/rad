#include <algorithm>
#include <array>
#include <atomic>
#include <chrono>
#include <cstdint>
#include <fstream>
#include <iostream>
#include <map>
#include <mutex>
#include <queue>
#include <sstream>
#include <string>
#include <thread>
#include <unordered_set>
#include <vector>

using namespace std;

using FixF2 = array<array<uint16_t, 23>, 3>;
using ModelZ = array<array<array<int, 9>, 23>, 3>;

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
};

static inline uint64_t hash_f2(const FixF2& m) {
    array<array<uint16_t, 3>, 23> terms;
    for (int i = 0; i < 23; ++i) terms[i] = {m[0][i], m[1][i], m[2][i]};
    sort(terms.begin(), terms.end());
    uint64_t h = 0xcbf29ce484222325ULL ^ uint64_t('F');
    h *= 0x100000001b3ULL;
    for (auto& t : terms)
        for (int l = 0; l < 3; ++l) { h ^= t[l]; h *= 0x100000001b3ULL; }
    return mix64(h);
}

static bool valid_f2(const FixF2& m) {
    for (int a = 0; a < 9; ++a)
        for (int b = 0; b < 9; ++b)
            for (int c = 0; c < 9; ++c) {
                uint32_t par = 0;
                for (int t = 0; t < 23; ++t)
                    par ^= ((m[0][t] >> a) & (m[1][t] >> b) & (m[2][t] >> c) & 1u);
                uint32_t rhs = (a % 3 == b / 3 && c == 3 * (a / 3) + b % 3) ? 1u : 0u;
                if (par != rhs) return false;
            }
    return true;
}

static bool valid_z(const ModelZ& x) {
    for (int a = 0; a < 9; ++a)
        for (int b = 0; b < 9; ++b)
            for (int c = 0; c < 9; ++c) {
                int s = 0;
                for (int m = 0; m < 23; ++m) s += x[0][m][a] * x[1][m][b] * x[2][m][c];
                int rhs = (a % 3 == b / 3 && c == 3 * (a / 3) + b % 3) ? 1 : 0;
                if (s != rhs) return false;
            }
    return true;
}

static int sum_d_f2(const FixF2& m) {
    int total = 0;
    for (int l = 0; l < 3; ++l) {
        auto rows = m[l];
        sort(rows.begin(), rows.end());
        int c = 1;
        for (int i = 1; i < 23; ++i) if (rows[i] != rows[i - 1]) ++c;
        total += c;
    }
    return total;
}

static int sum_d_z(const ModelZ& m) {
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

// Elementary GL_3(F_2) shear
static void shear_f2(FixF2& m, Rng& rng) {
    int axis = (int)rng.pick(3);
    int u = (int)rng.pick(3);
    int v = (u + 1 + (int)rng.pick(2)) % 3;
    if (axis == 0) {
        for (int t = 0; t < 23; ++t) {
            uint16_t a = m[0][t], c = m[2][t];
            m[0][t] = (uint16_t)(a ^ (((a >> (3 * v)) & 7u) << (3 * u)));
            m[2][t] = (uint16_t)(c ^ (((c >> (3 * u)) & 7u) << (3 * v)));
        }
    } else if (axis == 1) {
        for (int t = 0; t < 23; ++t) {
            uint16_t a = m[0][t], b = m[1][t], d = 0;
            for (int i = 0; i < 3; ++i) if ((a >> (3 * i + u)) & 1u) d |= (uint16_t)(1u << (3 * i + v));
            m[0][t] = (uint16_t)(a ^ d);
            m[1][t] = (uint16_t)(b ^ (((b >> (3 * v)) & 7u) << (3 * u)));
        }
    } else {
        for (int t = 0; t < 23; ++t) {
            uint16_t b = m[1][t], c = m[2][t], db = 0, dc = 0;
            for (int i = 0; i < 3; ++i) {
                if ((b >> (3 * i + u)) & 1u) db |= (uint16_t)(1u << (3 * i + v));
                if ((c >> (3 * i + v)) & 1u) dc |= (uint16_t)(1u << (3 * i + u));
            }
            m[1][t] = (uint16_t)(b ^ db);
            m[2][t] = (uint16_t)(c ^ dc);
        }
    }
}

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

static bool insert_eq(vector<Bits10>& rows, Bits10 eq) {
    while (true) {
        int p = eq.pivot();
        if (p < 0) return true;
        if (p == 621) return false;
        if (rows[p].pivot() < 0) { rows[p] = eq; return true; }
        eq.xor_with(rows[p]);
    }
}

struct LiftOut {
    bool mod4_ok = false;
    int free_bits = -1;
    int checked = 0;
    int valid_cnt = 0;
    int min_z_d = 999;
    ModelZ best{};
};

static LiftOut try_lift(const FixF2& f2, int max_enum = 2048) {
    LiftOut out;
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
    for (int l = 0; l < 3; ++l)
        for (int t = 0; t < 23; ++t) {
            int k = -1;
            for (int j = 0; j < 9; ++j) if (b[207 * l + 9 * t + j]) { k = j; break; }
            if (k < 0) return out;
            if (l < 2) {
                int p = 207 * l + 9 * t + k;
                first[l][t] = p;
                rows[p].flip(p);
            }
        }
    for (int a = 0; a < 9; ++a)
        for (int bb = 0; bb < 9; ++bb)
            for (int c = 0; c < 9; ++c) {
                Bits10 eq;
                int n = 0;
                for (int t = 0; t < 23; ++t) {
                    int i0 = 9 * t + a, i1 = 207 + 9 * t + bb, i2 = 414 + 9 * t + c;
                    if (b[i0] && b[i1] && b[i2]) { ++n; eq.flip(i0); eq.flip(i1); eq.flip(i2); }
                }
                int rhs = (a % 3 == bb / 3 && c == 3 * (a / 3) + bb % 3) ? 1 : 0;
                int delta = n - rhs;
                if (delta & 1) return out;
                if ((delta & 3) != 0) eq.flip(621);
                if (!insert_eq(rows, eq)) return out;
            }
    // Gauge elimination (9 diagonal flips)
    vector<Bits10> basis(621);
    auto flip_axis = [](int i, int axis) {
        int leg = i / 207;
        int u = (leg == 1) ? 3 : 0;
        int v = (leg == 0) ? 3 : 6;
        return (axis == u + (i % 9) / 3) || (axis == v + (i % 3));
    };
    for (int axis = 0; axis < 9; ++axis) {
        Bits10 g;
        for (int i : support) {
            int leg = i / 207, t = (i % 207) / 9;
            if (flip_axis(i, axis) ^ (leg != 1 && flip_axis(first[0][t], axis)) ^ (leg != 0 && flip_axis(first[1][t], axis)))
                g.flip(i);
        }
        insert_eq(basis, g);
    }
    for (int i = 0; i < 621; ++i) {
        int p = basis[i].pivot();
        if (p >= 0) { Bits10 eq; eq.flip(p); insert_eq(rows, eq); }
    }
    vector<int> fv;
    for (int i : support) if (rows[i].pivot() < 0) fv.push_back(i);
    out.mod4_ok = true;
    out.free_bits = (int)fv.size();
    int limit = (out.free_bits >= 20) ? max_enum : min(1 << out.free_bits, max_enum);
    for (int mask = 0; mask < limit; ++mask) {
        Bits10 x; x.flip(621);
        for (int j = 0; j < out.free_bits && j < 20; ++j) if ((mask >> j) & 1) x.flip(fv[j]);
        for (int idx = (int)support.size() - 1; idx >= 0; --idx) {
            int i = support[idx], par = 0;
            for (int w = 0; w < 10; ++w) par ^= __builtin_popcountll(rows[i].w[w] & x.w[w]);
            if (par & 1) x.flip(i);
        }
        ModelZ m{};
        for (int i : support) m[i / 207][(i % 207) / 9][i % 9] = x.get(i) ? -1 : 1;
        out.checked++;
        if (valid_z(m)) {
            out.valid_cnt++;
            int zd = sum_d_z(m);
            if (zd < out.min_z_d) { out.min_z_d = zd; out.best = m; }
        }
    }
    return out;
}

static string json_f2(const FixF2& m) {
    ostringstream o; o << "[";
    for (int l = 0; l < 3; ++l) {
        if (l) o << ","; o << "[";
        for (int t = 0; t < 23; ++t) { if (t) o << ","; o << m[l][t]; }
        o << "]";
    }
    o << "]"; return o.str();
}
static string json_z(const ModelZ& m) {
    ostringstream o; o << "[";
    for (int l = 0; l < 3; ++l) {
        if (l) o << ","; o << "[";
        for (int t = 0; t < 23; ++t) {
            if (t) o << ","; o << "[";
            for (int k = 0; k < 9; ++k) { if (k) o << ","; o << m[l][t][k]; }
            o << "]";
        }
        o << "]";
    }
    o << "]"; return o.str();
}

int main(int argc, char** argv) {
    string path = argv[1];
    string out_path = argv[2];
    ifstream in(path);
    string lbl; FixF2 seed{};
    in >> lbl;
    for (int l = 0; l < 3; ++l)
        for (int t = 0; t < 23; ++t) { int v; in >> v; seed[l][t] = (uint16_t)v; }

    bool ok = valid_f2(seed);
    cout << "Seed " << lbl << " valid_f2=" << ok << " sum_d_f2=" << sum_d_f2(seed) << endl;
    if (!ok) return 1;

    // Fast BFS up to 50,000 nodes
    unordered_set<uint64_t> seen;
    seen.reserve(120000);
    queue<FixF2> q;
    seen.insert(hash_f2(seed));
    q.push(seed);
    vector<FixF2> d58, d59, d60, other;
    map<int, int> dhist;
    while (!q.empty() && seen.size() < 50000) {
        FixF2 m = q.front(); q.pop();
        int sd = sum_d_f2(m);
        dhist[sd]++;
        if (sd <= 58) d58.push_back(m);
        else if (sd == 59 && d59.size() < 2000) d59.push_back(m);
        else if (sd == 60 && d60.size() < 2000) d60.push_back(m);
        else if (other.size() < 1000 && (seen.size() % 13 == 0)) other.push_back(m);

        for (int l = 0; l < 3; ++l) {
            int a = (l + 1) % 3, b = (l + 2) % 3;
            for (int i = 0; i < 23; ++i) {
                uint16_t v = m[l][i];
                for (int j = 0; j < i; ++j) {
                    if (m[l][j] != v) continue;
                    int xs[2] = {i, j}, ys[2] = {j, i};
                    for (int dd = 0; dd < 2; ++dd) {
                        int x = xs[dd], y = ys[dd];
                        uint16_t na = m[a][x] ^ m[a][y];
                        uint16_t nb = m[b][y] ^ m[b][x];
                        if (na == 0 || nb == 0) continue;
                        FixF2 nm = m;
                        nm[a][x] = na; nm[b][y] = nb;
                        uint64_t h = hash_f2(nm);
                        if (seen.insert(h).second && seen.size() < 50000) q.push(nm);
                    }
                }
            }
        }
    }
    cout << "BFS nodes=" << seen.size() << " d58=" << d58.size() << " d59=" << d59.size()
         << " d60=" << d60.size() << " other=" << other.size() << endl;
    for (auto& [k, v] : dhist) cout << "  d=" << k << ": " << v << "\n";

    // Build test list: all d58, d59, d60, other + 500 random GL_3(F_2)^3 transforms of seed and d58!
    vector<pair<string, FixF2>> tests;
    tests.push_back({"seed", seed});
    for (size_t i = 0; i < d58.size(); ++i) tests.push_back({"d58", d58[i]});
    for (size_t i = 0; i < d59.size(); ++i) tests.push_back({"d59", d59[i]});
    for (size_t i = 0; i < d60.size(); ++i) tests.push_back({"d60", d60[i]});
    for (size_t i = 0; i < other.size(); ++i) tests.push_back({"other", other[i]});
    Rng rng(0x123456789abcdef0ULL);
    for (int k = 0; k < 500; ++k) {
        FixF2 m = (k % 2 == 0 || d58.empty()) ? seed : d58[k % d58.size()];
        int ns = 1 + (int)rng.pick(8);
        for (int s = 0; s < ns; ++s) shear_f2(m, rng);
        tests.push_back({"gl3_rand", m});
    }
    cout << "Testing exact {-1,0,1} mod-4 lifting on " << tests.size() << " nodes (4 threads)..." << endl;

    mutex mtx;
    atomic<size_t> next_idx{0};
    map<string, int> tested_by, mod4_ok_by, lifted_by;
    int total_mod4_ok = 0, total_lifted = 0;
    ofstream out_j(out_path);

    auto worker = [&]() {
        while (true) {
            size_t idx = next_idx.fetch_add(1);
            if (idx >= tests.size()) break;
            auto& [tag, m] = tests[idx];
            auto lr = try_lift(m, 2048);
            lock_guard<mutex> lk(mtx);
            tested_by[tag]++;
            if (lr.mod4_ok) {
                mod4_ok_by[tag]++;
                total_mod4_ok++;
                if (lr.valid_cnt > 0) {
                    lifted_by[tag]++;
                    total_lifted++;
                    cout << "LIFTED! tag=" << tag << " d_f2=" << sum_d_f2(m)
                         << " free=" << lr.free_bits << " valid_cnt=" << lr.valid_cnt
                         << " min_z_d=" << lr.min_z_d << endl;
                }
                if (total_mod4_ok <= 50 || lr.valid_cnt > 0) {
                    out_j << "{\"tag\":\"" << tag << "\",\"d_f2\":" << sum_d_f2(m)
                          << ",\"free\":" << lr.free_bits
                          << ",\"checked\":" << lr.checked
                          << ",\"valid_cnt\":" << lr.valid_cnt
                          << ",\"min_z_d\":" << lr.min_z_d
                          << ",\"f2\":" << json_f2(m);
                    if (lr.valid_cnt > 0) out_j << ",\"model\":" << json_z(lr.best);
                    out_j << "}\n";
                    out_j.flush();
                }
            }
        }
    };
    vector<thread> pool;
    for (int t = 0; t < 4; ++t) pool.emplace_back(worker);
    for (auto& th : pool) th.join();

    cout << "DONE: total_tested=" << tests.size() << " total_mod4_ok=" << total_mod4_ok
         << " total_lifted_z=" << total_lifted << endl;
    for (auto& [k, v] : tested_by)
        cout << "  " << k << ": tested=" << v << " mod4_ok=" << mod4_ok_by[k] << " lifted_z=" << lifted_by[k] << "\n";
    return 0;
}
