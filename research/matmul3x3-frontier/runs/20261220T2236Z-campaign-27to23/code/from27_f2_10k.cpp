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
    std::array<std::array<uint16_t, MAX_R>, 3> m{};
    inline void rem(int idx) {
        int last = r - 1;
        if (idx != last) {
            m[0][idx] = m[0][last];
            m[1][idx] = m[1][last];
            m[2][idx] = m[2][last];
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
                st.m[0][t] = (uint16_t)(1u << (3 * i + j));
                st.m[1][t] = (uint16_t)(1u << (3 * j + k));
                st.m[2][t] = (uint16_t)(1u << (3 * i + k));
                ++t;
            }
    return st;
}

static bool verify_f2(const State& st) {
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

static inline void apply_shear_f2(State& st, Rng& rng) {
    int axis = rng.pick(3);
    int u = rng.pick(3);
    int v = (u + 1 + rng.pick(2)) % 3;
    for (int t = 0; t < st.r; ++t) {
        if (axis == 0) {
            // A[3*u+j] ^= A[3*v+j], C[3*v+k] ^= C[3*u+k]
            uint16_t a = st.m[0][t], c = st.m[2][t];
            uint16_t av = (a >> (3 * v)) & 7u;
            uint16_t cu = (c >> (3 * u)) & 7u;
            st.m[0][t] = a ^ (av << (3 * u));
            st.m[2][t] = c ^ (cu << (3 * v));
        } else if (axis == 1) {
            // A[3*i+v] ^= A[3*i+u], B[3*u+k] ^= B[3*v+k]
            uint16_t a = st.m[0][t], b = st.m[1][t];
            for (int i = 0; i < 3; ++i) {
                if ((a >> (3 * i + u)) & 1u) a ^= (uint16_t)(1u << (3 * i + v));
            }
            uint16_t bv = (b >> (3 * v)) & 7u;
            st.m[0][t] = a;
            st.m[1][t] = b ^ (bv << (3 * u));
        } else {
            // B[3*j+v] ^= B[3*j+u], C[3*i+u] ^= C[3*i+v]
            uint16_t b = st.m[1][t], c = st.m[2][t];
            for (int j = 0; j < 3; ++j) {
                if ((b >> (3 * j + u)) & 1u) b ^= (uint16_t)(1u << (3 * j + v));
            }
            for (int i = 0; i < 3; ++i) {
                if ((c >> (3 * i + v)) & 1u) c ^= (uint16_t)(1u << (3 * i + u));
            }
            st.m[1][t] = b;
            st.m[2][t] = c;
        }
    }
}

static inline int reduce_f2(State& st) {
    int red = 0;
    bool ch = true;
    while (ch) {
        ch = false;
        for (int t = st.r - 1; t >= 0; --t) {
            if (!st.m[0][t] || !st.m[1][t] || !st.m[2][t]) {
                st.rem(t);
                ++red;
                ch = true;
            }
        }
        for (int i = 0; i < st.r && !ch; ++i) {
            uint16_t a0 = st.m[0][i], a1 = st.m[1][i], a2 = st.m[2][i];
            for (int j = i + 1; j < st.r; ++j) {
                int e0 = (a0 == st.m[0][j]);
                int e1 = (a1 == st.m[1][j]);
                int e2 = (a2 == st.m[2][j]);
                int mc = e0 + e1 + e2;
                if (mc < 2) continue;
                if (mc == 3) {
                    st.rem(j);
                    st.rem(i);
                    red += 2;
                } else {
                    int ml = !e0 ? 0 : (!e1 ? 1 : 2);
                    uint16_t nv = st.m[ml][i] ^ st.m[ml][j];
                    st.rem(j);
                    if (nv == 0) {
                        st.rem(i);
                        red += 2;
                    } else {
                        st.m[ml][i] = nv;
                        ++red;
                    }
                }
                ch = true;
                break;
            }
        }
    }
    return red;
}

static inline bool try_flip_f2(State& st, Rng& rng) {
    int bl = -1, bi = -1, bj = -1, np = 0;
    for (int l = 0; l < 3; ++l) {
        const auto& leg = st.m[l];
        for (int i = 0; i < st.r; ++i) {
            uint16_t li = leg[i];
            for (int j = i + 1; j < st.r; ++j) {
                if (li != leg[j]) continue;
                ++np;
                if (np == 1 || (int)(rng.next() % (uint64_t)np) == 0) {
                    bl = l; bi = i; bj = j;
                }
            }
        }
    }
    if (np == 0) return false;
    int x = bi, y = bj;
    if (rng.next() & 1) std::swap(x, y);
    int a = (bl + 1) % 3, b = (bl + 2) % 3;
    uint16_t na = st.m[a][x] ^ st.m[a][y];
    uint16_t nb = st.m[b][y] ^ st.m[b][x];
    if (!na || !nb) return false;
    st.m[a][x] = na;
    st.m[b][y] = nb;
    return true;
}

static inline bool try_plus_f2(State& st, Rng& rng) {
    if (st.r >= MAX_R) return false;
    int x = rng.pick(st.r);
    int y = rng.pick(st.r);
    if (x == y) return false;
    int a = rng.pick(3), b = (a + 1) % 3, c = (a + 2) % 3;
    uint16_t u1 = st.m[a][x] ^ st.m[a][y];
    uint16_t v2 = st.m[b][y] ^ st.m[b][x];
    uint16_t w3 = st.m[c][y] ^ st.m[c][x];
    if (!u1 || !v2 || !w3) return false;
    uint16_t uy = st.m[a][y], vx = st.m[b][x];
    st.m[a][x] = u1;
    st.m[b][y] = v2;
    int t = st.r++;
    st.m[a][t] = uy;
    st.m[b][t] = vx;
    st.m[c][t] = w3;
    return true;
}

static int sum_d_f2(const State& st) {
    int tot = 0;
    for (int l = 0; l < 3; ++l) {
        std::array<uint16_t, MAX_R> u;
        for (int t = 0; t < st.r; ++t) u[t] = st.m[l][t];
        std::sort(u.begin(), u.begin() + st.r);
        int cnt = (st.r > 0) ? 1 : 0;
        for (int t = 1; t < st.r; ++t) if (u[t] != u[t - 1]) ++cnt;
        tot += cnt;
    }
    return tot;
}

static std::string to_term_major_line(const State& st, const std::string& label) {
    std::ostringstream os;
    os << label;
    for (int t = 0; t < st.r; ++t)
        os << " " << st.m[0][t] << " " << st.m[1][t] << " " << st.m[2][t];
    return os.str();
}

static std::string to_hit_json(const State& st, const std::string& label, const char* mode, uint64_t wid, uint64_t wseed, int df2) {
    std::ostringstream os;
    os << "{\"label\":\"" << label << "\",\"source\":\"" << mode << "\",\"walk\":" << wid
       << ",\"seed\":" << wseed << ",\"rank\":" << st.r << ",\"sum_d_f2\":" << df2
       << ",\"f2_term_major\":[";
    for (int t = 0; t < st.r; ++t) {
        if (t) os << ",";
        os << "[" << st.m[0][t] << "," << st.m[1][t] << "," << st.m[2][t] << "]";
    }
    os << "],\"f2\":[";
    for (int l = 0; l < 3; ++l) {
        if (l) os << ",";
        os << "[";
        for (int t = 0; t < st.r; ++t) {
            if (t) os << ",";
            os << st.m[l][t];
        }
        os << "]";
    }
    os << "]}";
    return os.str();
}

int main(int argc, char** argv) {
    const char* mode = (argc > 1) ? argv[1] : "pure"; // "pure" or "r24shear"
    int seconds = (argc > 2) ? std::atoi(argv[2]) : 60;
    int threads = (argc > 3) ? std::atoi(argv[3]) : 4;
    int max_steps = (argc > 4) ? std::atoi(argv[4]) : 10000;
    uint64_t seed_off = (argc > 5) ? std::strtoull(argv[5], nullptr, 10) : 20261220ULL;
    std::string jsonl_out = (argc > 6) ? argv[6] : "/home/user/DEV/rad/research/matmul3x3-frontier/work/swarm-campaign/hits/nonbin_long.jsonl";
    std::string txt_out = (argc > 7) ? argv[7] : "/home/user/DEV/rad/research/matmul3x3-frontier/work/swarm-campaign/nonbin/f2_10k_tm.txt";
    bool use_plus_shear = (std::string(mode) == "r24shear");

    State t27 = trivial_27();
    if (!verify_f2(t27)) { std::cerr << "FAIL trivial_27\n"; return 1; }
    {
        Rng tr(1337); State s = t27;
        for (int k = 0; k < 200; ++k) {
            apply_shear_f2(s, tr);
            if (!verify_f2(s)) { std::cerr << "FAIL shear self-test at " << k << "\n"; return 1; }
        }
        s = t27;
        for (int k = 0; k < 500; ++k) {
            if (use_plus_shear && s.r <= 24 && (tr.next() % 96) == 0) try_plus_f2(s, tr);
            else try_flip_f2(s, tr);
            if (use_plus_shear && (k & 127) == 127) apply_shear_f2(s, tr);
            reduce_f2(s);
            if (!verify_f2(s)) { std::cerr << "FAIL walk self-test at " << k << "\n"; return 1; }
        }
        std::cerr << "Self-test PASS (" << mode << "): 200 shears + 500 steps exact 729/729 F2\n";
    }

    std::atomic<uint64_t> walks{0}, total_steps{0}, hits_23{0}, hits_lt23{0}, shears{0}, pluses{0};
    std::atomic<uint64_t> rh[29]{};
    std::mutex io_mtx;
    std::ofstream jf(jsonl_out, std::ios::app);
    std::ofstream tf(txt_out, std::ios::app);
    auto t0 = std::chrono::steady_clock::now();

    std::vector<std::thread> ws;
    for (int tid = 0; tid < threads; ++tid) {
        ws.emplace_back([&, tid]() {
            Rng rng(seed_off + (use_plus_shear ? 777777ULL : 0ULL) + (uint64_t)(tid + 1) * 0x9e3779b97f4a7c15ULL);
            uint64_t lw = 0, ls = 0, lsh = 0, lpl = 0, lrh[29]{};
            while (true) {
                if ((lw & 31) == 0) {
                    if (std::chrono::duration<double>(std::chrono::steady_clock::now() - t0).count() >= seconds) break;
                }
                State st = t27;
                int br = 27;
                uint64_t wseed = rng.s;
                for (int k = 0; k < max_steps; ++k) {
                    ++ls;
                    bool moved = false;
                    if (use_plus_shear && st.r <= 24 && (rng.next() % 96) == 0) {
                        moved = try_plus_f2(st, rng);
                        if (moved) ++lpl;
                    } else {
                        moved = try_flip_f2(st, rng);
                    }
                    if (use_plus_shear && (k & 127) == 127) {
                        apply_shear_f2(st, rng);
                        ++lsh;
                    }
                    if (!moved) continue;
                    if (reduce_f2(st) > 0 && st.r < br) {
                        br = st.r;
                        if (st.r <= 23) {
                            if (!verify_f2(st)) {
                                std::lock_guard<std::mutex> lk(io_mtx);
                                std::cerr << "ERROR: invalid F2 hit at r=" << st.r << "!\n";
                                break;
                            }
                            int df2 = sum_d_f2(st);
                            std::string lbl = std::string(mode) + "_t" + std::to_string(tid) + "_w" + std::to_string(lw);
                            if (st.r == 23) ++hits_23;
                            else ++hits_lt23;
                            std::lock_guard<std::mutex> lk(io_mtx);
                            jf << to_hit_json(st, lbl, mode, lw, wseed, df2) << "\n";
                            jf.flush();
                            if (st.r == 23) {
                                tf << to_term_major_line(st, lbl) << "\n";
                                tf.flush();
                            }
                            if (st.r < 23) {
                                std::cout << "HISTORIC HIT r=" << st.r << " label=" << lbl << "\n" << std::flush;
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
            shears += lsh;
            pluses += lpl;
            for (int r = 0; r < 29; ++r) rh[r] += lrh[r];
        });
    }
    for (auto& th : ws) th.join();
    double elapsed = std::chrono::duration<double>(std::chrono::steady_clock::now() - t0).count();
    std::ostringstream js;
    js << std::fixed << std::setprecision(2)
       << "{\"mode\":\"" << mode << "\",\"elapsed_s\":" << elapsed
       << ",\"max_steps\":" << max_steps
       << ",\"walks\":" << walks.load()
       << ",\"walks_per_s\":" << (walks.load() / elapsed)
       << ",\"total_steps\":" << total_steps.load()
       << ",\"shears\":" << shears.load()
       << ",\"pluses\":" << pluses.load()
       << ",\"hits_23\":" << hits_23.load()
       << ",\"hits_per_min\":" << (hits_23.load() * 60.0 / elapsed)
       << ",\"hits_lt23\":" << hits_lt23.load()
       << ",\"best_rank_hist\":{";
    bool first = true;
    for (int r = 0; r < 29; ++r) if (rh[r]) { if (!first) js << ","; js << "\"" << r << "\":" << rh[r].load(); first = false; }
    js << "}}\n";
    std::cout << js.str();
}
