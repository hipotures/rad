#include <algorithm>
#include <array>
#include <atomic>
#include <chrono>
#include <cstdint>
#include <cstdio>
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
#include <unordered_set>
#include <vector>

using namespace std;

static inline uint64_t mix64(uint64_t z) {
    z = (z ^ (z >> 30)) * 0xbf58476d1ce4e5b9ULL;
    z = (z ^ (z >> 27)) * 0x94d049bb133111ebULL;
    return z ^ (z >> 31);
}

struct Rng {
    uint64_t s;
    explicit Rng(uint64_t seed) : s(seed) {}
    inline uint64_t next() { s += 0x9e3779b97f4a7c15ULL; return mix64(s); }
    inline size_t pick(size_t n) { return (size_t)(next() % n); }
    inline bool chance(uint32_t denom) { return (uint32_t)(next() & 0xffffffffu) < (0xffffffffu / denom); }
};

struct State {
    uint16_t leg[3][40];
    int r;

    void set_trivial_27() {
        r = 0;
        for (int i = 0; i < 3; ++i)
            for (int j = 0; j < 3; ++j)
                for (int k = 0; k < 3; ++k) {
                    leg[0][r] = (uint16_t)(1u << (3 * i + j));
                    leg[1][r] = (uint16_t)(1u << (3 * j + k));
                    leg[2][r] = (uint16_t)(1u << (3 * i + k));
                    ++r;
                }
    }
};

static bool valid_f2(const State& st) {
    for (int a = 0; a < 9; ++a)
        for (int b = 0; b < 9; ++b)
            for (int c = 0; c < 9; ++c) {
                uint32_t par = 0;
                for (int t = 0; t < st.r; ++t)
                    par ^= ((st.leg[0][t] >> a) & (st.leg[1][t] >> b) & (st.leg[2][t] >> c) & 1u);
                uint32_t rhs = (a % 3 == b / 3 && c == 3 * (a / 3) + b % 3) ? 1u : 0u;
                if (par != rhs) return false;
            }
    return true;
}

static inline uint64_t hash_r23(const State& st) {
    array<array<uint16_t, 3>, 23> terms;
    for (int i = 0; i < 23; ++i) terms[i] = {st.leg[0][i], st.leg[1][i], st.leg[2][i]};
    sort(terms.begin(), terms.end());
    uint64_t h = 0xcbf29ce484222325ULL ^ uint64_t('F');
    h *= 0x100000001b3ULL;
    for (auto& t : terms)
        for (int l = 0; l < 3; ++l) { h ^= t[l]; h *= 0x100000001b3ULL; }
    return mix64(h);
}

static inline int sum_d(const State& st) {
    int total = 0;
    uint16_t buf[40];
    for (int l = 0; l < 3; ++l) {
        for (int i = 0; i < st.r; ++i) buf[i] = st.leg[l][i];
        sort(buf, buf + st.r);
        int c = (st.r > 0) ? 1 : 0;
        for (int i = 1; i < st.r; ++i) if (buf[i] != buf[i - 1]) ++c;
        total += c;
    }
    return total;
}

static inline void apply_shear_f2(State& st, Rng& rng) {
    int axis = (int)rng.pick(3);
    int u = (int)rng.pick(3);
    int v = (u + 1 + (int)rng.pick(2)) % 3;
    if (axis == 0) {
        for (int t = 0; t < st.r; ++t) {
            uint16_t a = st.leg[0][t], c = st.leg[2][t];
            st.leg[0][t] = (uint16_t)(a ^ (((a >> (3 * v)) & 7u) << (3 * u)));
            st.leg[2][t] = (uint16_t)(c ^ (((c >> (3 * u)) & 7u) << (3 * v)));
        }
    } else if (axis == 1) {
        for (int t = 0; t < st.r; ++t) {
            uint16_t a = st.leg[0][t], b = st.leg[1][t], d = 0;
            for (int i = 0; i < 3; ++i) if ((a >> (3 * i + u)) & 1u) d |= (uint16_t)(1u << (3 * i + v));
            st.leg[0][t] = (uint16_t)(a ^ d);
            st.leg[1][t] = (uint16_t)(b ^ (((b >> (3 * v)) & 7u) << (3 * u)));
        }
    } else {
        for (int t = 0; t < st.r; ++t) {
            uint16_t b = st.leg[1][t], c = st.leg[2][t], db = 0, dc = 0;
            for (int i = 0; i < 3; ++i) {
                if ((b >> (3 * i + u)) & 1u) db |= (uint16_t)(1u << (3 * i + v));
                if ((c >> (3 * i + v)) & 1u) dc |= (uint16_t)(1u << (3 * i + u));
            }
            st.leg[1][t] = (uint16_t)(b ^ db);
            st.leg[2][t] = (uint16_t)(c ^ dc);
        }
    }
}

static inline bool reduce_f2(State& st) {
    bool any = false;
    while (true) {
        bool merged = false;
        int n = st.r;
        for (int i = 0; i < n && !merged; ++i) {
            for (int j = 0; j < i; ++j) {
                int eq = 0, diff = 0;
                if (st.leg[0][i] == st.leg[0][j]) ++eq; else diff = 0;
                if (st.leg[1][i] == st.leg[1][j]) ++eq; else diff = 1;
                if (st.leg[2][i] == st.leg[2][j]) ++eq; else diff = 2;
                if (eq >= 2) {
                    if (eq == 3 || (st.leg[diff][i] ^ st.leg[diff][j]) == 0) {
                        --n;
                        for (int l = 0; l < 3; ++l) st.leg[l][i] = st.leg[l][n];
                        --n;
                        for (int l = 0; l < 3; ++l) st.leg[l][j] = st.leg[l][n];
                    } else {
                        st.leg[diff][j] ^= st.leg[diff][i];
                        --n;
                        for (int l = 0; l < 3; ++l) st.leg[l][i] = st.leg[l][n];
                    }
                    st.r = n;
                    merged = true;
                    any = true;
                    break;
                }
            }
        }
        if (!merged) break;
    }
    return any;
}

static inline bool do_flip(State& st, Rng& rng) {
    struct P { uint8_t l, i, j; };
    P pairs[1024];
    int np = 0, n = st.r;
    for (int l = 0; l < 3; ++l)
        for (int i = 0; i < n; ++i) {
            uint16_t v = st.leg[l][i];
            for (int j = 0; j < i; ++j)
                if (st.leg[l][j] == v && np < 1024) pairs[np++] = {(uint8_t)l, (uint8_t)i, (uint8_t)j};
        }
    if (np == 0) return false;
    auto p = pairs[rng.pick(np)];
    int i = p.i, j = p.j;
    if (rng.pick(2) == 0) swap(i, j);
    int a = (p.l + 1) % 3, b = (p.l + 2) % 3;
    uint16_t na = st.leg[a][i] ^ st.leg[a][j];
    uint16_t nb = st.leg[b][j] ^ st.leg[b][i];
    if (na == 0 || nb == 0) return false;
    if (rng.pick(5) == 0) {
        bool shares = false;
        for (int k = 0; k < n; ++k) if (st.leg[a][k] == na || st.leg[b][k] == nb) { shares = true; break; }
        if (!shares) return false;
    }
    st.leg[a][i] = na; st.leg[b][j] = nb;
    return true;
}

static inline bool do_plus(State& st, Rng& rng) {
    int n = st.r;
    if (n < 2 || n >= 39) return false;
    for (int att = 0; att < 4; ++att) {
        int i = (int)rng.pick(n);
        int j = (i + 1 + (int)rng.pick(n - 1)) % n;
        int p0 = (int)rng.pick(3);
        int p1 = (p0 + 1 + (int)rng.pick(2)) % 3;
        int p2 = 3 - p0 - p1;
        uint16_t ai = st.leg[p0][i], aj = st.leg[p0][j];
        uint16_t bi = st.leg[p1][i], bj = st.leg[p1][j];
        uint16_t ci = st.leg[p2][i], cj = st.leg[p2][j];
        if (ai == aj || bi == bj || ci == cj) continue;
        st.leg[p2][i] = ci ^ cj; st.leg[p0][j] = ai ^ aj;
        st.leg[p0][n] = ai; st.leg[p1][n] = bi ^ bj; st.leg[p2][n] = cj;
        st.r = n + 1;
        return true;
    }
    return false;
}

static inline bool do_split_match(State& st, Rng& rng) {
    int n = st.r;
    if (n >= 39) return false;
    for (int att = 0; att < 4; ++att) {
        int i = (int)rng.pick(n), k = (int)rng.pick(n), l = (int)rng.pick(3);
        uint16_t u = st.leg[l][i], u1 = st.leg[l][k], u2 = u ^ u1;
        if (u1 == 0 || u2 == 0 || u1 == u) continue;
        st.leg[0][n] = st.leg[0][i]; st.leg[1][n] = st.leg[1][i]; st.leg[2][n] = st.leg[2][i];
        st.leg[l][i] = u1; st.leg[l][n] = u2;
        st.r = n + 1;
        return true;
    }
    return false;
}

int main(int argc, char** argv) {
    if (argc < 7) {
        cerr << "Usage: from27_horizon <horizon> <seconds> <threads> <seed> <hits_jsonl> <hits_69_txt>\n";
        return 1;
    }
    int horizon = stoi(argv[1]);
    int seconds = stoi(argv[2]);
    int threads = min(4, stoi(argv[3]));
    uint64_t base_seed = stoull(argv[4]);
    string hits_jsonl = argv[5];
    string hits_69 = argv[6];
    bool write_files = (hits_jsonl != "-");

    State triv;
    triv.set_trivial_27();
    if (!valid_f2(triv)) { cerr << "Trivial 27 invalid!\n"; return 1; }

    mutex mtx;
    uint64_t walks = 0, hits_23 = 0, hits_lt23 = 0, distinct_23 = 0;
    uint64_t rank_hist[32] = {};
    unordered_set<uint64_t> seen_hashes;
    ofstream fj, f69;
    if (write_files) { fj.open(hits_jsonl, ios::app); f69.open(hits_69, ios::app); }

    auto t_start = chrono::steady_clock::now();

    auto worker = [&](int tid) {
        Rng rng(mix64(base_seed + uint64_t(tid + 1) * 0xd1342543de82ef95ULL));
        uint64_t loc_walks = 0, loc_hist[32] = {};

        while (true) {
            if (chrono::duration_cast<chrono::seconds>(chrono::steady_clock::now() - t_start).count() >= seconds) break;
            State st = triv;
            int min_r = 27;
            loc_walks++;

            for (int step = 0; step < horizon; ++step) {
                if (step > 0 && (step % 400) == 0) apply_shear_f2(st, rng);
                if (st.r <= 24 && rng.chance(96)) do_plus(st, rng);
                else if (st.r <= 26 && rng.chance(256)) do_split_match(st, rng);
                else do_flip(st, rng);
                if (reduce_f2(st)) {
                    if (st.r < min_r) min_r = st.r;
                    if (st.r <= 23) break;
                }
            }
            if (min_r >= 0 && min_r < 32) loc_hist[min_r]++;

            if (st.r <= 23) {
                bool ok = valid_f2(st);
                if (!ok) {
                    lock_guard<mutex> lk(mtx);
                    cerr << "INVALID F2 HIT DETECTED! ABORTING.\n";
                    exit(2);
                }
                uint64_t h = (st.r == 23) ? hash_r23(st) : 0;
                int sd = sum_d(st);
                lock_guard<mutex> lk(mtx);
                if (st.r < 23) {
                    hits_lt23++;
                    cout << "HISTORIC ALERT r=" << st.r << " valid_f2=1\n";
                } else {
                    hits_23++;
                    if (seen_hashes.insert(h).second) {
                        distinct_23++;
                        if (write_files) {
                            fj << "{\"src\":\"rank23-plus_long\",\"horizon\":" << horizon
                               << ",\"rank\":23,\"valid_f2\":true,\"hash\":" << h
                               << ",\"sum_d_f2\":" << sd << ",\"f2\":[";
                            for (int l = 0; l < 3; ++l) {
                                if (l) fj << ","; fj << "[";
                                for (int t = 0; t < 23; ++t) { if (t) fj << ","; fj << st.leg[l][t]; }
                                fj << "]";
                            }
                            fj << "]}\n";
                            fj.flush();
                            // TERM-MAJOR for screen_f2!
                            f69 << "r23pl_" << distinct_23 << "_h" << horizon;
                            for (int t = 0; t < 23; ++t)
                                for (int l = 0; l < 3; ++l)
                                    f69 << " " << st.leg[l][t];
                            f69 << "\n";
                            f69.flush();
                        }
                    }
                }
            }
        }
        lock_guard<mutex> lk(mtx);
        walks += loc_walks;
        for (int r = 0; r < 32; ++r) rank_hist[r] += loc_hist[r];
    };

    vector<thread> pool;
    for (int t = 0; t < threads; ++t) pool.emplace_back(worker, t);
    for (auto& th : pool) th.join();

    double elapsed = chrono::duration<double>(chrono::steady_clock::now() - t_start).count();
    cout << fixed << setprecision(2)
         << "{\"horizon\":" << horizon
         << ",\"elapsed_s\":" << elapsed
         << ",\"walks\":" << walks
         << ",\"hits_23\":" << hits_23
         << ",\"distinct_23\":" << distinct_23
         << ",\"hits_lt23\":" << hits_lt23
         << ",\"hits_per_min\":" << (hits_23 * 60.0 / max(elapsed, 1e-6))
         << ",\"distinct_per_min\":" << (distinct_23 * 60.0 / max(elapsed, 1e-6))
         << ",\"hit_pct\":" << setprecision(4) << (hits_23 * 100.0 / max((double)walks, 1.0))
         << ",\"rank_hist\":{";
    bool f = true;
    for (int r = 0; r < 32; ++r) if (rank_hist[r]) { if (!f) cout << ","; f = false; cout << "\"" << r << "\":" << rank_hist[r]; }
    cout << "}}\n";
    return 0;
}
