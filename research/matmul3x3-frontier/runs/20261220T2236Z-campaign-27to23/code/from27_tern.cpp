#include <algorithm>
#include <array>
#include <atomic>
#include <chrono>
#include <cstdint>
#include <cstdlib>
#include <fstream>
#include <iomanip>
#include <iostream>
#include <mutex>
#include <sstream>
#include <string>
#include <thread>
#include <vector>

static constexpr int MAX_R = 28;

// Ternary vector in {-1, 0, 1}^9 encoded as disjoint 9-bit masks (pos, neg).
struct Trow {
    uint16_t p = 0, n = 0;
    inline bool zero() const { return (p | n) == 0; }
    inline uint16_t supp() const { return p | n; }
    inline int sign() const {
        uint16_t s = p | n;
        if (!s) return 0;
        uint16_t lsb = s & (uint16_t)(-s);
        return (p & lsb) ? 1 : -1;
    }
    inline Trow canon() const {
        return (sign() < 0) ? Trow{n, p} : *this;
    }
    inline Trow neg() const { return Trow{n, p}; }
};

// Returns +1 if a==b, -1 if a==-b, 0 otherwise (both assumed nonzero).
static inline int prop_sign(Trow a, Trow b) {
    if (a.p == b.p && a.n == b.n) return 1;
    if (a.p == b.n && a.n == b.p) return -1;
    return 0;
}

// Compute a + s*b where s in {+1, -1}. Returns false if any entry has |v| >= 2.
static inline bool add_tern(Trow a, Trow b, int s, Trow& out) {
    uint16_t bp = (s > 0) ? b.p : b.n;
    uint16_t bn = (s > 0) ? b.n : b.p;
    if ((a.p & bp) || (a.n & bn)) return false; // overflow to +2 or -2
    uint16_t np = (a.p | bp) & ~(a.n | bn);
    uint16_t nn = (a.n | bn) & ~(a.p | bp);
    out = Trow{np, nn};
    return true;
}

struct Rng {
    uint64_t s;
    explicit Rng(uint64_t seed) : s(seed ? seed : 0x9e3779b97f4a7c15ULL) {}
    inline uint64_t next() {
        uint64_t x = s; x ^= x >> 12; x ^= x << 25; x ^= x >> 27; s = x;
        return x * 0x2545F4914F6CDD1DULL;
    }
    inline int pick(int n) { return (int)(next() % (uint64_t)n); }
};

struct State {
    int r = 0;
    std::array<std::array<Trow, MAX_R>, 3> m{};
    std::array<std::array<uint32_t, MAX_R>, 3> key{}; // canonical 18-bit packed (p | n<<9)

    inline void upd(int l, int t) {
        Trow c = m[l][t].canon();
        key[l][t] = (uint32_t)c.p | ((uint32_t)c.n << 9);
    }
    inline void upd_all() {
        for (int l = 0; l < 3; ++l)
            for (int t = 0; t < r; ++t)
                upd(l, t);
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

static State trivial_27() {
    State st;
    st.r = 27;
    int t = 0;
    for (int i = 0; i < 3; ++i)
        for (int j = 0; j < 3; ++j)
            for (int k = 0; k < 3; ++k) {
                st.m[0][t] = Trow{(uint16_t)(1u << (3 * i + j)), 0};
                st.m[1][t] = Trow{(uint16_t)(1u << (3 * j + k)), 0};
                st.m[2][t] = Trow{(uint16_t)(1u << (3 * i + k)), 0};
                ++t;
            }
    st.upd_all();
    return st;
}

static bool verify_z(const State& st) {
    int acc[729] = {};
    for (int t = 0; t < st.r; ++t) {
        for (int i = 0; i < 9; ++i) {
            int ui = ((st.m[0][t].p >> i) & 1) - ((st.m[0][t].n >> i) & 1);
            if (!ui) continue;
            for (int j = 0; j < 9; ++j) {
                int vj = ((st.m[1][t].p >> j) & 1) - ((st.m[1][t].n >> j) & 1);
                if (!vj) continue;
                int uv = ui * vj;
                int bij = i * 81 + j * 9;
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
            int tk = 3 * i0 + j1;
            int bij = i * 81 + j * 9;
            for (int k = 0; k < 9; ++k) {
                int tgt = (match && k == tk) ? 1 : 0;
                if (acc[bij + k] != tgt) return false;
            }
        }
    }
    return true;
}

static int reduce_tern(State& st) {
    int red = 0;
    bool changed = true;
    while (changed) {
        changed = false;
        for (int t = st.r - 1; t >= 0; --t) {
            if (st.m[0][t].zero() || st.m[1][t].zero() || st.m[2][t].zero()) {
                st.rem(t);
                ++red;
                changed = true;
            }
        }
        for (int i = 0; i < st.r && !changed; ++i) {
            uint32_t k0 = st.key[0][i], k1 = st.key[1][i], k2 = st.key[2][i];
            for (int j = i + 1; j < st.r; ++j) {
                int mc = (k0 == st.key[0][j]) + (k1 == st.key[1][j]) + (k2 == st.key[2][j]);
                if (mc < 2) continue;
                int sp = 1, ml = 0;
                for (int l = 0; l < 3; ++l) {
                    if (st.key[l][i] == st.key[l][j]) sp *= prop_sign(st.m[l][i], st.m[l][j]);
                    else ml = l;
                }
                Trow nr;
                if (add_tern(st.m[ml][i], st.m[ml][j], sp, nr)) {
                    st.rem(j);
                    if (nr.zero()) {
                        st.rem(i);
                        red += 2;
                    } else {
                        st.m[ml][i] = nr;
                        st.upd(ml, i);
                        ++red;
                    }
                    changed = true;
                    break;
                }
            }
        }
    }
    return red;
}

static bool try_flip_tern(State& st, Rng& rng) {
    int bl = -1, bi = -1, bj = -1, bsg = 0, np = 0;
    for (int l = 0; l < 3; ++l) {
        for (int i = 0; i < st.r; ++i) {
            uint32_t ki = st.key[l][i];
            for (int j = i + 1; j < st.r; ++j) {
                if (ki != st.key[l][j]) continue;
                ++np;
                if (np == 1 || (int)(rng.next() % (uint64_t)np) == 0) {
                    bl = l; bi = i; bj = j;
                }
            }
        }
    }
    if (np == 0) return false;
    bsg = prop_sign(st.m[bl][bi], st.m[bl][bj]);
    int x = bi, y = bj;
    if (rng.next() & 1) std::swap(x, y);
    int a = (bl + 1) % 3, b = (bl + 2) % 3;
    int s = (rng.next() & 1) ? 1 : -1;
    Trow na, nb;
    if (!add_tern(st.m[a][x], st.m[a][y], s, na)) return false;
    if (!add_tern(st.m[b][y], st.m[b][x], -s * bsg, nb)) return false;
    st.m[a][x] = na;
    st.m[b][y] = nb;
    st.upd(a, x);
    st.upd(b, y);
    return true;
}

static bool try_plus_tern(State& st, Rng& rng) {
    if (st.r >= MAX_R) return false;
    int x = rng.pick(st.r);
    int y = rng.pick(st.r);
    if (x == y) return false;
    int a = rng.pick(3), b = (a + 1) % 3, c = (a + 2) % 3;
    int s = (rng.next() & 1) ? 1 : -1;
    Trow u1, v2, w3;
    if (!add_tern(st.m[a][x], st.m[a][y], s, u1) || u1.zero()) return false;
    if (!add_tern(st.m[b][y], st.m[b][x], -s, v2) || v2.zero()) return false;
    if (!add_tern(st.m[c][y], st.m[c][x], -1, w3) || w3.zero()) return false;
    Trow uy = st.m[a][y], vx = st.m[b][x];
    st.m[a][x] = u1;
    st.m[b][y] = v2;
    int t = st.r++;
    st.m[a][t] = uy;
    st.m[b][t] = vx;
    st.m[c][t] = (s > 0) ? w3 : w3.neg();
    st.upd(a, x); st.upd(b, y); st.upd(a, t); st.upd(b, t); st.upd(c, t);
    return true;
}

static int sum_d_z(const State& st) {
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

static std::string hit_json(const State& st, int dz, uint64_t wid, uint64_t wseed, const char* tag) {
    std::ostringstream os;
    os << "{\"source\":\"" << tag << "\",\"walk\":" << wid << ",\"seed\":" << wseed
       << ",\"rank\":" << st.r << ",\"sum_d_z\":" << dz << ",\"f2\":[";
    for (int l = 0; l < 3; ++l) {
        if (l) os << ",";
        os << "[";
        for (int t = 0; t < st.r; ++t) {
            if (t) os << ",";
            os << st.m[l][t].supp();
        }
        os << "]";
    }
    os << "],\"model\":[";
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
    os << "]}";
    return os.str();
}

int main(int argc, char** argv) {
    int seconds = (argc > 1) ? std::atoi(argv[1]) : 140;
    int threads = (argc > 2) ? std::atoi(argv[2]) : 4;
    int max_steps = (argc > 3) ? std::atoi(argv[3]) : 4000;
    int plus_mask = (argc > 4) ? std::atoi(argv[4]) : 127; // 0 disables plus; 127 => p=1/128 at r<=25
    uint64_t base_seed = (argc > 5) ? std::strtoull(argv[5], nullptr, 10) : 2026122077ULL;
    std::string out_path = (argc > 6) ? argv[6] : "/home/user/DEV/rad/research/matmul3x3-frontier/work/swarm-campaign/hits/nonbin.jsonl";
    const char* tag = (argc > 7) ? argv[7] : "from27_tern_v1";

    State t27 = trivial_27();
    if (!verify_z(t27)) { std::cerr << "FAIL trivial_27\n"; return 1; }
    {
        Rng tr(777); State s = t27;
        for (int k = 0; k < 500; ++k) {
            if (plus_mask && s.r <= 25 && (tr.next() & (uint64_t)plus_mask) == 0) try_plus_tern(s, tr);
            else try_flip_tern(s, tr);
            reduce_tern(s);
            if (!verify_z(s)) { std::cerr << "FAIL self-test at " << k << "\n"; return 1; }
        }
    }

    std::atomic<uint64_t> walks{0}, total_steps{0}, hits_24{0}, hits_23{0}, hits_lt23{0};
    std::atomic<uint64_t> rh[29]{};
    std::mutex io_mtx;
    std::ofstream hf(out_path, std::ios::app);
    auto t0 = std::chrono::steady_clock::now();

    std::vector<std::thread> ws;
    for (int tid = 0; tid < threads; ++tid) {
        ws.emplace_back([&, tid]() {
            Rng rng(base_seed + (uint64_t)(tid + 1) * 0x9e3779b97f4a7c15ULL);
            uint64_t lw = 0, ls = 0, lrh[29]{};
            while (true) {
                if ((lw & 15) == 0) {
                    if (std::chrono::duration<double>(std::chrono::steady_clock::now() - t0).count() >= seconds) break;
                }
                State st = t27;
                int br = 27;
                uint64_t wseed = rng.s;
                for (int k = 0; k < max_steps; ++k) {
                    ++ls;
                    bool moved = false;
                    if (plus_mask && st.r <= 25 && (rng.next() & (uint64_t)plus_mask) == 0) moved = try_plus_tern(st, rng);
                    else moved = try_flip_tern(st, rng);
                    if (!moved) continue;
                    if (reduce_tern(st) > 0 && st.r < br) {
                        br = st.r;
                        if (st.r <= 24 && verify_z(st)) {
                            if (st.r == 24) ++hits_24;
                            else if (st.r == 23) ++hits_23;
                            else if (st.r < 23) ++hits_lt23;
                            if (st.r <= 23) {
                                int dz = sum_d_z(st);
                                std::lock_guard<std::mutex> lk(io_mtx);
                                hf << hit_json(st, dz, lw, wseed, tag) << "\n";
                                hf.flush();
                                std::cout << "HIT r=" << st.r << " dZ=" << dz << " tag=" << tag << "\n" << std::flush;
                            }
                        }
                    }
                    if (st.r <= 22) break;
                }
                ++lrh[br];
                ++lw;
            }
            walks += lw;
            total_steps += ls;
            for (int r = 0; r < 29; ++r) rh[r] += lrh[r];
        });
    }
    for (auto& th : ws) th.join();
    double elapsed = std::chrono::duration<double>(std::chrono::steady_clock::now() - t0).count();
    std::ostringstream js;
    js << std::fixed << std::setprecision(2)
       << "{\"tag\":\"" << tag << "\",\"elapsed_s\":" << elapsed
       << ",\"walks\":" << walks.load() << ",\"walks_per_s\":" << (walks.load() / elapsed)
       << ",\"total_steps\":" << total_steps.load()
       << ",\"hits_24\":" << hits_24.load()
       << ",\"hits_23\":" << hits_23.load()
       << ",\"hits_lt23\":" << hits_lt23.load()
       << ",\"best_rank_hist\":{";
    bool first = true;
    for (int r = 0; r < 29; ++r) if (rh[r]) { if (!first) js << ","; js << "\"" << r << "\":" << rh[r].load(); first = false; }
    js << "}}\n";
    std::cout << js.str();
}
