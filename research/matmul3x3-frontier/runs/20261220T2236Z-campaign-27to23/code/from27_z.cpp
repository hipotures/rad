#include <algorithm>
#include <array>
#include <atomic>
#include <chrono>
#include <cmath>
#include <cstdint>
#include <cstdlib>
#include <cstring>
#include <fstream>
#include <iomanip>
#include <iostream>
#include <mutex>
#include <numeric>
#include <sstream>
#include <string>
#include <thread>
#include <vector>

static constexpr int MAX_R = 28;
static constexpr int MAX_ABS = 3;

using Row = std::array<int8_t, 9>;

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
    inline int pick(int n) { return (int)(next() % (uint64_t)n); }
};

static inline int row_sign(const Row& r) {
    for (int i = 0; i < 9; ++i) {
        if (r[i] != 0) return r[i] > 0 ? 1 : -1;
    }
    return 0;
}

static inline bool is_zero(const Row& r) {
    for (int i = 0; i < 9; ++i) if (r[i] != 0) return false;
    return true;
}

static inline Row neg_row(const Row& r) {
    Row o;
    for (int i = 0; i < 9; ++i) o[i] = -r[i];
    return o;
}

static inline Row canon_row(const Row& r) {
    int s = row_sign(r);
    if (s >= 0) return r;
    return neg_row(r);
}

static inline bool eq_row(const Row& a, const Row& b) {
    return std::memcmp(a.data(), b.data(), 9) == 0;
}

// Check if a == sign * b for sign in {+1, -1} (non-zero rows)
static inline int prop_sign(const Row& a, const Row& b) {
    int sa = row_sign(a), sb = row_sign(b);
    if (sa == 0 || sb == 0) return 0;
    if (sa == sb) {
        return eq_row(a, b) ? 1 : 0;
    } else {
        for (int i = 0; i < 9; ++i) if (a[i] != -b[i]) return 0;
        return -1;
    }
}

static inline uint64_t hash_canon(const Row& r) {
    int s = row_sign(r);
    uint64_t h = 1469598103934665603ULL;
    for (int i = 0; i < 9; ++i) {
        int8_t v = (s < 0) ? (int8_t)(-r[i]) : r[i];
        h ^= (uint8_t)v;
        h *= 1099511628211ULL;
    }
    return h;
}

struct State {
    int r = 0;
    std::array<std::array<Row, MAX_R>, 3> m{};
    std::array<std::array<uint64_t, MAX_R>, 3> ch{}; // canonical row hashes

    inline void update_hash(int l, int t) {
        ch[l][t] = hash_canon(m[l][t]);
    }
    inline void update_all_hashes() {
        for (int l = 0; l < 3; ++l)
            for (int t = 0; t < r; ++t)
                update_hash(l, t);
    }
    inline void remove_term(int idx) {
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

static State trivial_27() {
    State st;
    st.r = 27;
    int t = 0;
    for (int i = 0; i < 3; ++i) {
        for (int j = 0; j < 3; ++j) {
            for (int k = 0; k < 3; ++k) {
                st.m[0][t].fill(0);
                st.m[1][t].fill(0);
                st.m[2][t].fill(0);
                st.m[0][t][3 * i + j] = 1;
                st.m[1][t][3 * j + k] = 1;
                st.m[2][t][3 * i + k] = 1;
                ++t;
            }
        }
    }
    st.update_all_hashes();
    return st;
}

static bool verify_z(const State& st) {
    int acc[729] = {};
    for (int t = 0; t < st.r; ++t) {
        for (int i = 0; i < 9; ++i) {
            int ui = st.m[0][t][i];
            if (!ui) continue;
            for (int j = 0; j < 9; ++j) {
                int vj = st.m[1][t][j];
                if (!vj) continue;
                int uv = ui * vj;
                int bij = i * 81 + j * 9;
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
            int tk = 3 * i0 + j1;
            bool match = (i1 == j0);
            int bij = i * 81 + j * 9;
            for (int k = 0; k < 9; ++k) {
                int tgt = (match && k == tk) ? 1 : 0;
                if (acc[bij + k] != tgt) return false;
            }
        }
    }
    return true;
}

static inline bool add_bounded(const Row& a, const Row& b, int s, Row& out) {
    bool nz = false;
    for (int i = 0; i < 9; ++i) {
        int v = (int)a[i] + s * (int)b[i];
        if (v > MAX_ABS || v < -MAX_ABS) return false;
        out[i] = (int8_t)v;
        if (v != 0) nz = true;
    }
    return nz;
}

static inline bool add_allow_zero(const Row& a, const Row& b, int s, Row& out, bool& zero_out) {
    bool nz = false;
    for (int i = 0; i < 9; ++i) {
        int v = (int)a[i] + s * (int)b[i];
        if (v > MAX_ABS || v < -MAX_ABS) return false;
        out[i] = (int8_t)v;
        if (v != 0) nz = true;
    }
    zero_out = !nz;
    return true;
}

static int reduce_z(State& st) {
    int reduced = 0;
    bool changed = true;
    while (changed) {
        changed = false;
        // Remove any zero terms
        for (int t = st.r - 1; t >= 0; --t) {
            if (is_zero(st.m[0][t]) || is_zero(st.m[1][t]) || is_zero(st.m[2][t])) {
                st.remove_term(t);
                ++reduced;
                changed = true;
            }
        }
        // Merge proportional pairs in >= 2 legs
        for (int i = 0; i < st.r && !changed; ++i) {
            for (int j = i + 1; j < st.r; ++j) {
                int match_cnt = 0;
                int miss_l = -1;
                int sprod = 1;
                for (int l = 0; l < 3; ++l) {
                    if (st.ch[l][i] != st.ch[l][j]) {
                        miss_l = l;
                        continue;
                    }
                    int sg = prop_sign(st.m[l][i], st.m[l][j]);
                    if (sg != 0) {
                        ++match_cnt;
                        sprod *= sg;
                    } else {
                        miss_l = l;
                    }
                }
                if (match_cnt == 3) {
                    // Identical up to sign -> sum = 2 or 0!
                    int l = 0;
                    Row nr;
                    bool z = false;
                    if (add_allow_zero(st.m[l][i], st.m[l][j], sprod, nr, z)) {
                        st.remove_term(j);
                        if (z) {
                            st.remove_term(i);
                            reduced += 2;
                        } else {
                            st.m[l][i] = nr;
                            st.update_hash(l, i);
                            ++reduced;
                        }
                        changed = true;
                        break;
                    }
                } else if (match_cnt == 2) {
                    Row nr;
                    bool z = false;
                    if (add_allow_zero(st.m[miss_l][i], st.m[miss_l][j], sprod, nr, z)) {
                        st.remove_term(j);
                        if (z) {
                            st.remove_term(i);
                            reduced += 2;
                        } else {
                            st.m[miss_l][i] = nr;
                            st.update_hash(miss_l, i);
                            ++reduced;
                        }
                        changed = true;
                        break;
                    }
                }
            }
        }
    }
    return reduced;
}

static bool try_flip_z(State& st, Rng& rng, int s2_pct, bool& did_zero_drop) {
    did_zero_drop = false;
    // Uniform reservoir sampling across ALL matching pairs (no leg bias)
    int best_l = -1, best_i = -1, best_j = -1, best_sg = 0;
    int np = 0;
    for (int l = 0; l < 3; ++l) {
        for (int i = 0; i < st.r; ++i) {
            uint64_t hi = st.ch[l][i];
            for (int j = i + 1; j < st.r; ++j) {
                if (hi != st.ch[l][j]) continue;
                int sg = prop_sign(st.m[l][i], st.m[l][j]);
                if (sg != 0) {
                    ++np;
                    if (np == 1 || (int)(rng.next() % (uint64_t)np) == 0) {
                        best_l = l; best_i = i; best_j = j; best_sg = sg;
                    }
                }
            }
        }
    }
    if (np == 0) return false;
    int l = best_l;
    int x = best_i, y = best_j;
    int sg = best_sg;
    if (rng.next() & 1) std::swap(x, y);
    int a = (l + 1) % 3, b = (l + 2) % 3;
    int s = ((int)(rng.next() % 100) < s2_pct)
        ? ((rng.next() & 1) ? 2 : -2)
        : ((rng.next() & 1) ? 1 : -1);

    Row na, nb;
    bool za = false, zb = false;
    if (!add_allow_zero(st.m[a][x], st.m[a][y], s, na, za)) return false;
    if (!add_allow_zero(st.m[b][y], st.m[b][x], -s * sg, nb, zb)) return false;
    st.m[a][x] = na;
    st.m[b][y] = nb;
    st.update_hash(a, x);
    st.update_hash(b, y);
    if (za || zb) did_zero_drop = true;
    return true;
}

static bool try_plus_z(State& st, Rng& rng) {
    if (st.r >= MAX_R) return false;
    int x = rng.pick(st.r);
    int y = rng.pick(st.r);
    if (x == y) return false;
    int perm = rng.pick(3);
    int a = perm, b = (perm + 1) % 3, c = (perm + 2) % 3;
    int s = (rng.next() & 1) ? 1 : -1;
    // u_x*v_x*w_x + u_y*v_y*w_y = (u_x + s*u_y)*v_x*w_x + u_y*(v_y - s*v_x)*w_y + s*u_y*v_x*(w_y - w_x)
    Row u1, v2, w3;
    if (!add_bounded(st.m[a][x], st.m[a][y], s, u1)) return false;
    if (!add_bounded(st.m[b][y], st.m[b][x], -s, v2)) return false;
    if (!add_bounded(st.m[c][y], st.m[c][x], -1, w3)) return false;
    Row uy = st.m[a][y];
    Row vx = st.m[b][x];
    st.m[a][x] = u1;
    st.m[b][y] = v2;
    int t = st.r++;
    st.m[a][t] = uy;
    st.m[b][t] = vx;
    st.m[c][t] = (s > 0) ? w3 : neg_row(w3);
    st.update_hash(a, x);
    st.update_hash(b, y);
    st.update_hash(a, t);
    st.update_hash(b, t);
    st.update_hash(c, t);
    return true;
}

static int sum_d_z(const State& st) {
    int tot = 0;
    for (int l = 0; l < 3; ++l) {
        std::vector<Row> u;
        u.reserve(st.r);
        for (int t = 0; t < st.r; ++t) u.push_back(canon_row(st.m[l][t]));
        std::sort(u.begin(), u.end());
        u.erase(std::unique(u.begin(), u.end()), u.end());
        tot += (int)u.size();
    }
    return tot;
}

static int mod2_zero_terms(const State& st) {
    int z = 0;
    for (int t = 0; t < st.r; ++t) {
        bool zero = false;
        for (int l = 0; l < 3; ++l) {
            int pop = 0;
            for (int i = 0; i < 9; ++i) pop += (st.m[l][t][i] & 1);
            if (pop == 0) { zero = true; break; }
        }
        if (zero) ++z;
    }
    return z;
}

static std::string to_json_hit(const State& st, int dz, int m2z, uint64_t walk_id, uint64_t seed) {
    std::ostringstream os;
    os << "{\"source\":\"from27_z\",\"walk\":" << walk_id << ",\"seed\":" << seed
       << ",\"rank\":" << st.r << ",\"sum_d_z\":" << dz << ",\"mod2_zero_terms\":" << m2z
       << ",\"f2\":[";
    for (int l = 0; l < 3; ++l) {
        if (l) os << ",";
        os << "[";
        for (int t = 0; t < st.r; ++t) {
            if (t) os << ",";
            uint16_t mask = 0;
            for (int i = 0; i < 9; ++i) if (st.m[l][t][i] & 1) mask |= (uint16_t)(1u << i);
            os << mask;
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
                os << (int)st.m[l][t][i];
            }
            os << "]";
        }
        os << "]";
    }
    os << "]}";
    return os.str();
}

int main(int argc, char** argv) {
    int seconds = (argc > 1) ? std::atoi(argv[1]) : 180;
    int threads = (argc > 2) ? std::atoi(argv[2]) : 4;
    int max_steps = (argc > 3) ? std::atoi(argv[3]) : 2800;
    uint64_t base_seed = (argc > 4) ? std::strtoull(argv[4], nullptr, 10) : 2026122099ULL;
    std::string out_path = (argc > 5) ? argv[5] : "/home/user/DEV/rad/research/matmul3x3-frontier/work/swarm-campaign/hits/nonbin.jsonl";
    int s2_pct = (argc > 6) ? std::atoi(argv[6]) : 10;

    // Self-test
    State t27 = trivial_27();
    if (!verify_z(t27)) {
        std::cerr << "FAIL: trivial_27 invalid!\n";
        return 1;
    }
    {
        Rng tr(12345);
        State s = t27;
        int flips = 0, pluses = 0;
        for (int k = 0; k < 500; ++k) {
            bool zd = false;
            if (s.r <= 25 && (tr.next() & 127) == 0) {
                if (try_plus_z(s, tr)) ++pluses;
            } else if (try_flip_z(s, tr, s2_pct, zd)) {
                ++flips;
            }
            reduce_z(s);
            if (!verify_z(s)) {
                std::cerr << "FAIL: self-test lost exact Z validity at step " << k << "!\n";
                return 1;
            }
        }
        std::cerr << "Self-test PASS: trivial_27 exact 729/729, 500-step walk ok (flips="
                  << flips << ", pluses=" << pluses << ", end_r=" << s.r << ")\n";
    }

    std::atomic<uint64_t> walks{0}, total_steps{0}, total_flips{0}, total_pluses{0};
    std::atomic<uint64_t> rank_hist[29]{};
    std::atomic<uint64_t> hits_24{0}, hits_23{0}, hits_lt23{0}, m2_zero_hits{0};
    std::mutex io_mtx;
    std::ofstream hits_f(out_path, std::ios::app);
    auto t0 = std::chrono::steady_clock::now();

    std::vector<std::thread> workers;
    for (int tid = 0; tid < threads; ++tid) {
        workers.emplace_back([&, tid]() {
            Rng rng(base_seed + (uint64_t)(tid + 1) * 0x9e3779b97f4a7c15ULL);
            uint64_t lw = 0, ls = 0, lf = 0, lp = 0;
            uint64_t lrh[29]{};
            while (true) {
                if ((lw & 15) == 0) {
                    auto elapsed = std::chrono::duration<double>(std::chrono::steady_clock::now() - t0).count();
                    if (elapsed >= seconds) break;
                }
                State st = t27;
                int best_r = 27;
                int stall = 0;
                uint64_t w_seed = rng.s;
                for (int step = 0; step < max_steps; ++step) {
                    ++ls;
                    bool did_zd = false;
                    bool moved = false;
                    if (st.r <= 25 && (rng.next() & 127) == 0) {
                        moved = try_plus_z(st, rng);
                        if (moved) ++lp;
                    } else {
                        moved = try_flip_z(st, rng, s2_pct, did_zd);
                        if (moved) ++lf;
                    }
                    if (!moved) {
                        ++stall;
                        if (stall > 120) break;
                        continue;
                    }
                    stall = 0;
                    int red = reduce_z(st);
                    if (red > 0 || did_zd) {
                        if (st.r < best_r) {
                            best_r = st.r;
                            if (st.r <= 24) {
                                bool ok = verify_z(st);
                                if (!ok) {
                                    std::lock_guard<std::mutex> lk(io_mtx);
                                    std::cerr << "ERROR: invalid Z hit at r=" << st.r << "!\n";
                                    break;
                                }
                                int dz = sum_d_z(st);
                                int m2z = mod2_zero_terms(st);
                                if (st.r == 24) ++hits_24;
                                if (st.r == 23) ++hits_23;
                                if (st.r < 23) ++hits_lt23;
                                if (m2z > 0) ++m2_zero_hits;
                                std::lock_guard<std::mutex> lk(io_mtx);
                                if (st.r <= 23) {
                                    hits_f << to_json_hit(st, dz, m2z, lw, w_seed) << "\n";
                                    hits_f.flush();
                                    std::cout << "HIT r=" << st.r << " dZ=" << dz << " m2z=" << m2z << "\n" << std::flush;
                                }
                            }
                        }
                    }
                    if (st.r <= 22) break;
                }
                if (best_r >= 0 && best_r < 29) ++lrh[best_r];
                ++lw;
            }
            walks += lw;
            total_steps += ls;
            total_flips += lf;
            total_pluses += lp;
            for (int r = 0; r < 29; ++r) rank_hist[r] += lrh[r];
        });
    }
    for (auto& th : workers) th.join();
    double elapsed = std::chrono::duration<double>(std::chrono::steady_clock::now() - t0).count();

    std::ostringstream js;
    js << std::fixed << std::setprecision(2)
       << "{\n"
       << "  \"elapsed_s\": " << elapsed << ",\n"
       << "  \"threads\": " << threads << ",\n"
       << "  \"max_steps\": " << max_steps << ",\n"
       << "  \"walks\": " << walks.load() << ",\n"
       << "  \"walks_per_s\": " << (walks.load() / elapsed) << ",\n"
       << "  \"total_steps\": " << total_steps.load() << ",\n"
       << "  \"total_flips\": " << total_flips.load() << ",\n"
       << "  \"total_pluses\": " << total_pluses.load() << ",\n"
       << "  \"hits_24\": " << hits_24.load() << ",\n"
       << "  \"hits_23\": " << hits_23.load() << ",\n"
       << "  \"hits_lt23\": " << hits_lt23.load() << ",\n"
       << "  \"m2_zero_hits_r24_or_less\": " << m2_zero_hits.load() << ",\n"
       << "  \"best_rank_hist\": {";
    bool first = true;
    for (int r = 0; r < 29; ++r) {
        uint64_t v = rank_hist[r].load();
        if (v) {
            if (!first) js << ", ";
            js << "\"" << r << "\": " << v;
            first = false;
        }
    }
    js << "}\n}\n";
    std::cout << js.str();
    std::ofstream sf("/home/user/DEV/rad/research/matmul3x3-frontier/work/swarm-campaign/nonbin/summary.json");
    sf << js.str();
    return 0;
}
