/*
 * pure48k_mv: High-throughput pure flip+reduce (27 -> 23 over F_2) searcher
 * with native Machina Visualis protocol v1 live telemetry and exact 729/729
 * off-hot-path BFS / GL_3(F_2)^3 screening.
 *
 * Environment variables:
 *   MV_SPOOL    Path to writable Machina Visualis source spool (required unless --no-telemetry).
 *   A2_SESSION  Optional Agent Angel session ID; when set, attaches session metadata to definition.
 *
 * Usage:
 *   pure48k_mv --seconds 60 --threads 4 --steps 48000 --cadence 10 \
 *              --exp-id <id> --out <dir> [--seed N] [--no-telemetry] [--save-all-hits]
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
    inline int pick(int n) { return static_cast<int>(next() % static_cast<uint64_t>(n)); }
};

/* ---------- F_2 Tensor State ---------- */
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
                st.m[0][t] = static_cast<uint16_t>(1u << (3 * i + j));
                st.m[1][t] = static_cast<uint16_t>(1u << (3 * j + k));
                st.m[2][t] = static_cast<uint16_t>(1u << (3 * i + k));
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
                    uint16_t nv = static_cast<uint16_t>(st.m[ml][i] ^ st.m[ml][j]);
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
                if (np == 1 || (rng.next() % static_cast<uint64_t>(np)) == 0) {
                    bl = l;
                    bi = i;
                    bj = j;
                }
            }
        }
    }
    if (np == 0) return false;
    int x = bi, y = bj;
    if (rng.next() & 1) std::swap(x, y);
    int a = (bl + 1) % 3, b = (bl + 2) % 3;
    uint16_t na = static_cast<uint16_t>(st.m[a][x] ^ st.m[a][y]);
    uint16_t nb = static_cast<uint16_t>(st.m[b][y] ^ st.m[b][x]);
    if (!na || !nb) return false;
    st.m[a][x] = na;
    st.m[b][y] = nb;
    return true;
}

/* ---------- Exact F_2 BFS + GL_3(F_2)^3 std_floor screener ---------- */
struct Node23 {
    uint32_t t[R23];
};

struct ScreenResult {
    bool valid = false;
    uint64_t comp_hash = 0;
    int comp_size = 0;
    bool capped = false;
    int min_d_f2 = 999;
    int min_std_fl_f2 = 999;
    int d60_nodes = 0;
    int d61_nodes = 0;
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
                                if (ok) {
                                    dual_vecs[num_bases][j] = static_cast<uint8_t>(d);
                                    break;
                                }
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
            while (j >= 0 && n.t[j] > k) {
                n.t[j + 1] = n.t[j];
                --j;
            }
            n.t[j + 1] = k;
        }
    }
    static inline uint64_t hash_node(const Node23& n) {
        uint64_t h = 0xcbf29ce484222325ULL;
        for (int i = 0; i < R23; ++i) {
            h ^= n.t[i];
            h *= 0x100000001b3ULL;
        }
        h ^= h >> 30;
        h *= 0xbf58476d1ce4e5b9ULL;
        h ^= h >> 27;
        h *= 0x94d049bb133111ebULL;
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

    ScreenResult screen(const State& st) {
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
            for (int l = 0; l < 3 && !capped; ++l) {
                for (int i = 0; i < R23 && !capped; ++i) {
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
                                {leg[0][x], leg[0][y]},
                                {leg[1][x], leg[1][y]},
                                {leg[2][x], leg[2][y]}
                            };
                            lv[a][0] = na;
                            lv[b][1] = nb;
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
            if (dsum == 60) ++res.d60_nodes;
            if (dsum == 61) ++res.d61_nodes;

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
            for (int u = 0; u < 28; ++u) {
                for (int v = 0; v < 28; ++v) {
                    int base = 14 + dsum - eA[u][v];
                    if (base - (best_eB + best_eC) >= res.min_std_fl_f2) continue;
                    for (int w = 0; w < 28; ++w) {
                        int fl = base - (eB[v][w] + eC[u][w]);
                        if (fl < res.min_std_fl_f2) res.min_std_fl_f2 = fl;
                    }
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
    if (body.size() > 1048576) {
        err = "payload exceeds 1 MiB protocol limit";
        return false;
    }
    std::string final_path = dir + "/" + final_name;
    std::string tmp_path = dir + "/." + final_name + "." + std::to_string(::getpid()) + "." + gen_uuid_v4() + ".tmp";

    int fd = ::open(tmp_path.c_str(), O_WRONLY | O_CREAT | O_EXCL | O_CLOEXEC, 0644);
    if (fd < 0) {
        err = std::string("open tmp failed: ") + std::strerror(errno);
        return false;
    }
    size_t off = 0;
    while (off < body.size()) {
        ssize_t w = ::write(fd, body.data() + off, body.size() - off);
        if (w <= 0) {
            if (w < 0 && errno == EINTR) continue;
            err = std::string("write tmp failed: ") + std::strerror(errno);
            ::close(fd);
            ::unlink(tmp_path.c_str());
            return false;
        }
        off += static_cast<size_t>(w);
    }
    if (::fsync(fd) != 0) {
        err = std::string("fsync tmp failed: ") + std::strerror(errno);
        ::close(fd);
        ::unlink(tmp_path.c_str());
        return false;
    }
    ::close(fd);

    long rc = ::syscall(SYS_renameat2, AT_FDCWD, tmp_path.c_str(), AT_FDCWD, final_path.c_str(), RENAME_NOREPLACE);
    if (rc != 0) {
        err = std::string("renameat2(RENAME_NOREPLACE) failed: ") + std::strerror(errno);
        ::unlink(tmp_path.c_str());
        return false;
    }
    if (!fsync_dir(dir)) {
        err = std::string("fsync dir failed: ") + std::strerror(errno);
        return false;
    }
    return true;
}

static bool valid_id(const std::string& id) {
    if (id.empty() || id.size() > 80) return false;
    for (unsigned char c : id) {
        bool ok = (c >= 'A' && c <= 'Z') || (c >= 'a' && c <= 'z') ||
                  (c >= '0' && c <= '9') || c == '-' || c == '_';
        if (!ok) return false;
    }
    return true;
}

static std::string build_definition_json(const std::string& exp_id, const std::string& session_id) {
    std::ostringstream o;
    o << "{\n"
      << "  \"protocol_version\": 1,\n"
      << "  \"experiment_id\": \"" << json_escape(exp_id) << "\",\n"
      << "  \"version\": 1,\n"
      << "  \"title\": \"T_{3,3,3} pure 48k flip+reduce F_2 frontier\",\n"
      << "  \"description\": \"From-scratch rank-27 to rank-23 pure flip+reduce walks over F_2 with off-hot-path 729/729 BFS and GL_3(F_2)^3 screening. Alerts trigger on r<=22, comp_size>13248, min_d_f2<=59, or min_std_fl_f2<=51.\"";
    if (!session_id.empty() && valid_id(session_id)) {
        o << ",\n  \"session\": {\n"
          << "    \"id\": \"" << json_escape(session_id) << "\",\n"
          << "    \"title\": \"matmul3x3-frontier F_2 pure 48k\",\n"
          << "    \"group_id\": \"pure48k-f2\",\n"
          << "    \"group_title\": \"Pure flip+reduce 27 to 23\"\n"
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
      << "        {\"id\": \"walks\", \"type\": \"integer\", \"domain\": \"discrete\", \"min\": 0, \"max\": null, \"quantization\": 1},\n"
      << "        {\"id\": \"hits_23\", \"type\": \"integer\", \"domain\": \"discrete\", \"min\": 0, \"max\": null, \"quantization\": 1},\n"
      << "        {\"id\": \"hits_lt23\", \"type\": \"integer\", \"domain\": \"discrete\", \"min\": 0, \"max\": null, \"quantization\": 1},\n"
      << "        {\"id\": \"distinct_comps\", \"type\": \"integer\", \"domain\": \"discrete\", \"min\": 0, \"max\": null, \"quantization\": 1},\n"
      << "        {\"id\": \"d60_comps\", \"type\": \"integer\", \"domain\": \"discrete\", \"min\": 0, \"max\": null, \"quantization\": 1},\n"
      << "        {\"id\": \"alerts\", \"type\": \"integer\", \"domain\": \"discrete\", \"min\": 0, \"max\": null, \"quantization\": 1},\n"
      << "        {\"id\": \"min_d_f2\", \"type\": \"integer\", \"domain\": \"discrete\", \"min\": 1, \"max\": 69, \"quantization\": 1, \"nullable\": true},\n"
      << "        {\"id\": \"max_comp_size\", \"type\": \"integer\", \"domain\": \"discrete\", \"min\": 1, \"max\": null, \"quantization\": 1, \"nullable\": true},\n"
      << "        {\"id\": \"walks_per_s\", \"type\": \"number\", \"domain\": \"continuous\", \"min\": 0, \"max\": null, \"unit\": \"walks/s\", \"precision\": 1, \"nullable\": true},\n"
      << "        {\"id\": \"distinct_per_min\", \"type\": \"number\", \"domain\": \"continuous\", \"min\": 0, \"max\": null, \"unit\": \"comps/min\", \"precision\": 1, \"nullable\": true},\n"
      << "        {\"id\": \"hit_pct\", \"type\": \"number\", \"domain\": \"continuous\", \"min\": 0, \"max\": 100, \"unit\": \"%\", \"precision\": 2, \"nullable\": true},\n"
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
      << "        {\"id\": \"walks\", \"type\": \"integer\", \"domain\": \"discrete\", \"min\": 0, \"max\": null, \"quantization\": 1}\n"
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
      << "    {\"id\": \"kpi_distinct\", \"title\": \"Distinct raw comps\", \"kind\": \"kpi\", \"datasets\": [\"progress\"], \"field\": \"distinct_comps\", \"reduce\": \"last\"},\n"
      << "    {\"id\": \"kpi_min_d\", \"title\": \"Best d_F2\", \"kind\": \"kpi\", \"datasets\": [\"progress\"], \"field\": \"min_d_f2\", \"reduce\": \"last\"},\n"
      << "    {\"id\": \"kpi_max_size\", \"title\": \"Max comp size\", \"kind\": \"kpi\", \"datasets\": [\"progress\"], \"field\": \"max_comp_size\", \"reduce\": \"last\"},\n"
      << "    {\"id\": \"kpi_alerts\", \"title\": \"Alerts\", \"kind\": \"kpi\", \"datasets\": [\"progress\"], \"field\": \"alerts\", \"reduce\": \"last\"},\n"
      << "    {\"id\": \"kpi_walks\", \"title\": \"Walks\", \"kind\": \"kpi\", \"datasets\": [\"progress\"], \"field\": \"walks\", \"reduce\": \"last\"},\n"
      << "    {\"id\": \"kpi_hits23\", \"title\": \"Rank-23 hits\", \"kind\": \"kpi\", \"datasets\": [\"progress\"], \"field\": \"hits_23\", \"reduce\": \"last\"},\n"
      << "    {\"id\": \"kpi_d60\", \"title\": \"d_F2=60 comps\", \"kind\": \"kpi\", \"datasets\": [\"progress\"], \"field\": \"d60_comps\", \"reduce\": \"last\"},\n"
      << "    {\"id\": \"kpi_rate\", \"title\": \"Distinct/min\", \"kind\": \"kpi\", \"datasets\": [\"progress\"], \"field\": \"distinct_per_min\", \"reduce\": \"last\"},\n"
      << "    {\n"
      << "      \"id\": \"chart_rates\",\n"
      << "      \"title\": \"Discovery throughput (lifetime cumulative rates)\",\n"
      << "      \"kind\": \"chart\",\n"
      << "      \"datasets\": [\"progress\"],\n"
      << "      \"option\": {\n"
      << "        \"xAxis\": {\"type\": \"time\"},\n"
      << "        \"yAxis\": [\n"
      << "          {\"name\": \"Comps/min\", \"type\": \"value\", \"min\": 0, \"position\": \"left\"},\n"
      << "          {\"name\": \"Walks/s\", \"type\": \"value\", \"min\": 0, \"position\": \"right\"},\n"
      << "          {\"name\": \"Hit %\", \"type\": \"value\", \"min\": 0, \"max\": 100, \"position\": \"right\", \"offset\": 72}\n"
      << "        ],\n"
      << "        \"series\": [\n"
      << "          {\"name\": \"Distinct comps/min\", \"type\": \"line\", \"showSymbol\": false, \"yAxisIndex\": 0, \"encode\": {\"x\": \"time\", \"y\": \"distinct_per_min\"}},\n"
      << "          {\"name\": \"Walks/s\", \"type\": \"line\", \"showSymbol\": false, \"yAxisIndex\": 1, \"encode\": {\"x\": \"time\", \"y\": \"walks_per_s\"}},\n"
      << "          {\"name\": \"Rank-23 hit %\", \"type\": \"line\", \"showSymbol\": false, \"yAxisIndex\": 2, \"encode\": {\"x\": \"time\", \"y\": \"hit_pct\"}}\n"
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
      << "          {\"name\": \"min d_F2\", \"type\": \"value\", \"scale\": true, \"minInterval\": 1, \"position\": \"left\"},\n"
      << "          {\"name\": \"Max comp size\", \"type\": \"log\", \"min\": 1, \"position\": \"right\"}\n"
      << "        ],\n"
      << "        \"series\": [\n"
      << "          {\"name\": \"Best d_F2\", \"type\": \"line\", \"step\": \"end\", \"showSymbol\": false, \"yAxisIndex\": 0, \"encode\": {\"x\": \"time\", \"y\": \"min_d_f2\"}, \"markLine\": {\"data\": [{\"yAxis\": 59, \"name\": \"Target at most 59\"}]}},\n"
      << "          {\"name\": \"Max comp size\", \"type\": \"line\", \"step\": \"end\", \"showSymbol\": false, \"yAxisIndex\": 1, \"encode\": {\"x\": \"time\", \"y\": \"max_comp_size\"}, \"markLine\": {\"data\": [{\"yAxis\": 13248, \"name\": \"Known max\"}]}}\n"
      << "        ]\n"
      << "      }\n"
      << "    },\n"
      << "    {\n"
      << "      \"id\": \"chart_backlog\",\n"
      << "      \"title\": \"Screener queue depth and distinct comps\",\n"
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
      << "          {\"name\": \"Walks\", \"type\": \"bar\", \"encode\": {\"x\": \"rank\", \"y\": \"walks\"}}\n"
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
      << "        {\"title\": \"Frontier status\", \"columns\": 4, \"widgets\": [\"kpi_distinct\", \"kpi_min_d\", \"kpi_max_size\", \"kpi_alerts\"]},\n"
      << "        {\"title\": \"Throughput\", \"columns\": 4, \"widgets\": [\"kpi_walks\", \"kpi_hits23\", \"kpi_d60\", \"kpi_rate\"]},\n"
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

static bool file_exists(const std::string& p) {
    struct stat st{};
    return ::stat(p.c_str(), &st) == 0;
}

static std::string read_file_str(const std::string& p) {
    std::ifstream f(p);
    if (!f) return "";
    std::ostringstream ss;
    ss << f.rdbuf();
    return ss.str();
}

struct HitItem {
    State st;
    int tid = 0;
    uint64_t walk = 0;
    uint64_t wseed = 0;
};

struct SizeAgg {
    int count = 0;
    int min_d = 999;
    int min_fl = 999;
};

static std::string state_json_term_major(const State& st) {
    std::ostringstream os;
    os << "[";
    for (int t = 0; t < st.r; ++t) {
        if (t) os << ",";
        os << "[" << st.m[0][t] << "," << st.m[1][t] << "," << st.m[2][t] << "]";
    }
    os << "]";
    return os.str();
}

int main(int argc, char** argv) {
    int seconds = 60;
    int threads = 4;
    int max_steps = 48000;
    int cadence = 30;
    uint64_t seed_off = 20261221ULL;
    std::string exp_id;
    std::string out_dir;
    bool telemetry_on = true;
    bool save_all_hits = false;
    std::string self_check_c4096;

    for (int i = 1; i < argc; ++i) {
        std::string a = argv[i];
        auto need = [&](const char* name) -> std::string {
            if (i + 1 >= argc) {
                std::cerr << "Missing value for " << name << "\n";
                std::exit(2);
            }
            return argv[++i];
        };
        if (a == "--seconds") seconds = std::atoi(need("--seconds").c_str());
        else if (a == "--threads") threads = std::atoi(need("--threads").c_str());
        else if (a == "--steps") max_steps = std::atoi(need("--steps").c_str());
        else if (a == "--cadence") cadence = std::atoi(need("--cadence").c_str());
        else if (a == "--seed") seed_off = std::strtoull(need("--seed").c_str(), nullptr, 10);
        else if (a == "--exp-id") exp_id = need("--exp-id");
        else if (a == "--out") out_dir = need("--out");
        else if (a == "--no-telemetry") telemetry_on = false;
        else if (a == "--save-all-hits") save_all_hits = true;
        else if (a == "--self-check-c4096") self_check_c4096 = need("--self-check-c4096");
        else {
            std::cerr << "Unknown arg: " << a << "\n";
            return 2;
        }
    }

    if (threads < 1) threads = 1;
    if (cadence < 1) cadence = 1;
    if (out_dir.empty()) {
        std::cerr << "ERROR: --out <dir> is required\n";
        return 2;
    }
    if (!mkdir_p(out_dir)) {
        std::cerr << "ERROR: cannot create --out dir: " << out_dir << "\n";
        return 1;
    }

    std::string mv_spool;
    std::string def_dir;
    std::string pend_dir;
    std::string session_id;
    if (telemetry_on) {
        const char* sp = std::getenv("MV_SPOOL");
        if (!sp || !*sp) {
            std::cerr << "ERROR: MV_SPOOL environment variable is not set (use --no-telemetry to disable)\n";
            return 2;
        }
        mv_spool = sp;
        if (exp_id.empty()) exp_id = "pure48k-" + gen_uuid_v4().substr(0, 18);
        if (!valid_id(exp_id)) {
            std::cerr << "ERROR: invalid --exp-id: " << exp_id << "\n";
            return 2;
        }
        const char* a2s = std::getenv("A2_SESSION");
        if (a2s && *a2s) session_id = a2s;
        def_dir = mv_spool + "/" + exp_id + "/definitions";
        pend_dir = mv_spool + "/" + exp_id + "/pending";
        if (!mkdir_p(def_dir) || !mkdir_p(pend_dir)) {
            std::cerr << "ERROR: cannot create MV_SPOOL directories under " << mv_spool << "\n";
            return 1;
        }
    }

    std::signal(SIGINT, handle_signal);
    std::signal(SIGTERM, handle_signal);

    /* Startup self-test */
    State t27 = trivial_27();
    if (!verify_f2(t27)) {
        std::cerr << "FAIL: trivial_27 verification\n";
        return 1;
    }
    {
        Rng tr(1337);
        State s = t27;
        for (int k = 0; k < 500; ++k) {
            try_flip_f2(s, tr);
            reduce_f2(s);
            if (!verify_f2(s)) {
                std::cerr << "FAIL: pure flip+reduce self-test at step " << k << "\n";
                return 1;
            }
        }
    }
    Screener screener;
    if (!self_check_c4096.empty()) {
        std::ifstream sf(self_check_c4096);
        if (!sf) {
            std::cerr << "FAIL: cannot open --self-check-c4096 file " << self_check_c4096 << "\n";
            return 1;
        }
        State cs;
        cs.r = R23;
        for (int t = 0; t < R23; ++t) {
            unsigned a = 0, b = 0, c = 0;
            if (!(sf >> a >> b >> c)) {
                std::cerr << "FAIL: bad format in --self-check-c4096\n";
                return 1;
            }
            cs.m[0][t] = static_cast<uint16_t>(a);
            cs.m[1][t] = static_cast<uint16_t>(b);
            cs.m[2][t] = static_cast<uint16_t>(c);
        }
        ScreenResult sr = screener.screen(cs);
        if (!sr.valid || sr.comp_size != 4096 || sr.min_d_f2 != 60 || sr.min_std_fl_f2 != 55) {
            std::cerr << "FAIL: self-check c4096 mismatch: valid=" << sr.valid
                      << " size=" << sr.comp_size << " min_d=" << sr.min_d_f2
                      << " min_fl=" << sr.min_std_fl_f2 << "\n";
            return 1;
        }
        std::cerr << "Self-check PASS: c4096 exact match (comp_size=4096, min_d_f2=60, min_std_fl_f2=55)\n";
    } else {
        std::cerr << "Self-check PASS: trivial_27 + 500 pure flip+reduce steps exact 729/729 F2\n";
    }

    /* Publish immutable v1 definition before any measurement */
    if (telemetry_on) {
        std::string def_json = build_definition_json(exp_id, session_id);
        std::string def_path = def_dir + "/00000001.json";
        if (file_exists(def_path)) {
            if (read_file_str(def_path) != def_json) {
                std::cerr << "ERROR: existing definition 00000001.json differs from current definition\n";
                return 1;
            }
        } else {
            std::string err;
            if (!write_immutable_json(def_dir, "00000001.json", def_json, err)) {
                std::cerr << "ERROR: failed to publish definition: " << err << "\n";
                return 1;
            }
        }
        std::cerr << "MV telemetry enabled: exp_id=" << exp_id << " def=" << def_path << "\n";
    }

    std::atomic<uint64_t> walks{0}, hits_23{0}, hits_lt23{0}, queue_drops{0};
    std::atomic<uint64_t> rh[29]{};
    std::atomic<bool> search_done{false};
    std::atomic<bool> stop_a2{false};
    std::atomic<bool> stop_file{false};

    std::mutex q_mtx;
    std::deque<HitItem> hit_q;

    std::atomic<uint64_t> distinct_comps{0}, d60_comps{0}, alerts_cnt{0};
    std::atomic<int> best_d_f2{999}, max_comp_size{0};
    std::atomic<uint64_t> mv_emitted{0}, mv_errors{0};

    std::mutex agg_mtx;
    std::map<int, SizeAgg> size_agg;
    std::unordered_set<uint64_t> seen_comps;

    std::ofstream comps_f(out_dir + "/comps.jsonl", std::ios::app);
    std::ofstream alerts_f(out_dir + "/alerts.jsonl", std::ios::app);
    std::ofstream hits_f(out_dir + "/hits.jsonl", std::ios::app);

    auto t0 = std::chrono::steady_clock::now();

    auto emit_measurement = [&](const char* status) {
        if (!telemetry_on) return;
        double elapsed = std::chrono::duration<double>(std::chrono::steady_clock::now() - t0).count();
        uint64_t w = walks.load(std::memory_order_relaxed);
        uint64_t h23 = hits_23.load(std::memory_order_relaxed);
        uint64_t hlt = hits_lt23.load(std::memory_order_relaxed);
        uint64_t dc = distinct_comps.load(std::memory_order_relaxed);
        uint64_t d60 = d60_comps.load(std::memory_order_relaxed);
        uint64_t al = alerts_cnt.load(std::memory_order_relaxed);
        uint64_t qd_drops = queue_drops.load(std::memory_order_relaxed);
        int bd = best_d_f2.load(std::memory_order_relaxed);
        int mcs = max_comp_size.load(std::memory_order_relaxed);
        size_t qd = 0;
        {
            std::lock_guard<std::mutex> lk(q_mtx);
            qd = hit_q.size();
        }
        std::string now_s = utc_now_rfc3339();
        std::string mid = gen_uuid_v4();

        auto fmt_d = [](double v, int p) {
            char buf[64];
            std::snprintf(buf, sizeof(buf), "%.*f", p, v);
            return std::string(buf);
        };
        std::ostringstream o;
        o << std::fixed;
        o << "{\"protocol_version\":1"
          << ",\"experiment_id\":\"" << json_escape(exp_id) << "\""
          << ",\"measurement_id\":\"" << mid << "\""
          << ",\"definition_version\":1"
          << ",\"observed_at\":\"" << now_s << "\""
          << ",\"status\":\"" << status << "\""
          << ",\"datasets\":{\"progress\":[{\"time\":\"" << now_s << "\""
          << ",\"elapsed_s\":" << std::setprecision(2) << elapsed
          << ",\"walks\":" << w
          << ",\"hits_23\":" << h23
          << ",\"hits_lt23\":" << hlt
          << ",\"distinct_comps\":" << dc
          << ",\"d60_comps\":" << d60
          << ",\"alerts\":" << al
          << ",\"min_d_f2\":" << (bd < 999 ? std::to_string(bd) : "null")
          << ",\"max_comp_size\":" << (mcs > 0 ? std::to_string(mcs) : "null")
          << ",\"walks_per_s\":" << (elapsed > 0.0 ? fmt_d(w / elapsed, 2) : "null")
          << ",\"distinct_per_min\":" << (elapsed > 0.0 ? fmt_d(dc * 60.0 / elapsed, 2) : "null")
          << ",\"hit_pct\":" << (w > 0 ? fmt_d(h23 * 100.0 / w, 4) : "null")
          << ",\"queue_depth\":" << qd
          << ",\"queue_drops\":" << qd_drops
          << "}]";

        /* size_dist snapshot */
        o << ",\"size_dist\":[";
        {
            std::lock_guard<std::mutex> lk(agg_mtx);
            bool first = true;
            for (const auto& kv : size_agg) {
                if (!first) o << ",";
                first = false;
                o << "{\"size_bucket\":\"" << kv.first << "\""
                  << ",\"count\":" << kv.second.count
                  << ",\"min_d_f2\":" << kv.second.min_d
                  << ",\"min_fl_f2\":" << kv.second.min_fl << "}";
            }
        }
        o << "]";

        /* rank_hist snapshot */
        o << ",\"rank_hist\":[";
        {
            bool first = true;
            for (int r = 1; r <= 27; ++r) {
                uint64_t rv = rh[r].load(std::memory_order_relaxed);
                if (rv == 0 && r < 23) continue;
                if (!first) o << ",";
                first = false;
                o << "{\"rank\":" << r << ",\"walks\":" << rv << "}";
            }
        }
        o << "]";

        /* config snapshot */
        o << ",\"config\":["
          << "{\"param\":\"method\",\"value\":\"pure_flip_reduce_f2\"},"
          << "{\"param\":\"max_steps\",\"value\":\"" << max_steps << "\"},"
          << "{\"param\":\"threads\",\"value\":\"" << threads << "\"},"
          << "{\"param\":\"target_seconds\",\"value\":\"" << seconds << "\"},"
          << "{\"param\":\"seed\",\"value\":\"" << seed_off << "\"},"
          << "{\"param\":\"cadence_s\",\"value\":\"" << cadence << "\"},"
          << "{\"param\":\"bfs_cap\",\"value\":\"" << BFS_MAX_NODES << "\"}"
          << "]}}\n";

        std::string err;
        if (!write_immutable_json(pend_dir, mid + ".json", o.str(), err)) {
            ++mv_errors;
            std::cerr << "MV emit error: " << err << "\n";
        } else {
            ++mv_emitted;
        }
    };

    /* Dedicated off-hot-path screener + telemetry thread */
    std::string a2_stop_path = ".a2/stop";
    std::string local_stop_path = out_dir + "/STOP";
    std::thread consumer([&]() {
        auto next_emit = t0 + std::chrono::seconds(cadence);
        while (true) {
            if (file_exists(a2_stop_path)) {
                stop_a2.store(true, std::memory_order_relaxed);
                g_stop_signal.store(true, std::memory_order_relaxed);
            }
            if (file_exists(local_stop_path)) {
                stop_file.store(true, std::memory_order_relaxed);
                g_stop_signal.store(true, std::memory_order_relaxed);
            }

            HitItem item;
            bool got = false;
            {
                std::lock_guard<std::mutex> lk(q_mtx);
                if (!hit_q.empty()) {
                    item = hit_q.front();
                    hit_q.pop_front();
                    got = true;
                }
            }
            if (got) {
                if (item.st.r < R23) {
                    if (verify_f2(item.st)) {
                        ++alerts_cnt;
                        alerts_f << "{\"reason\":\"rank_lt23\",\"rank\":" << item.st.r
                                 << ",\"tid\":" << item.tid << ",\"walk\":" << item.walk
                                 << ",\"seed\":" << item.wseed
                                 << ",\"f2_term_major\":" << state_json_term_major(item.st) << "}\n";
                        alerts_f.flush();
                    }
                } else {
                    ScreenResult sr = screener.screen(item.st);
                    if (sr.valid) {
                        bool is_new = false;
                        {
                            std::lock_guard<std::mutex> lk(agg_mtx);
                            if (seen_comps.insert(sr.comp_hash).second) {
                                is_new = true;
                                auto& a = size_agg[sr.comp_size];
                                ++a.count;
                                if (sr.min_d_f2 < a.min_d) a.min_d = sr.min_d_f2;
                                if (sr.min_std_fl_f2 < a.min_fl) a.min_fl = sr.min_std_fl_f2;
                            }
                        }
                        if (is_new) {
                            ++distinct_comps;
                            if (sr.min_d_f2 <= 60) ++d60_comps;
                            int cur_bd = best_d_f2.load(std::memory_order_relaxed);
                            while (sr.min_d_f2 < cur_bd && !best_d_f2.compare_exchange_weak(cur_bd, sr.min_d_f2)) {}
                            int cur_ms = max_comp_size.load(std::memory_order_relaxed);
                            while (sr.comp_size > cur_ms && !max_comp_size.compare_exchange_weak(cur_ms, sr.comp_size)) {}

                            char hbuf[24];
                            std::snprintf(hbuf, sizeof(hbuf), "%016llx", static_cast<unsigned long long>(sr.comp_hash));
                            bool is_alert = sr.capped || sr.comp_size > 13248 || sr.min_d_f2 <= 59 ||
                                            sr.min_std_fl_f2 <= 51 ||
                                            (sr.min_d_f2 == 60 && sr.comp_size != 4096 &&
                                             sr.comp_size != 10560 && sr.comp_size != 13248);

                            comps_f << "{\"comp_hash\":\"" << hbuf << "\",\"comp_size\":" << sr.comp_size
                                    << ",\"capped\":" << (sr.capped ? "true" : "false")
                                    << ",\"min_d_f2\":" << sr.min_d_f2
                                    << ",\"min_std_fl_f2\":" << sr.min_std_fl_f2
                                    << ",\"d60_nodes\":" << sr.d60_nodes
                                    << ",\"d61_nodes\":" << sr.d61_nodes
                                    << ",\"alert\":" << (is_alert ? "true" : "false") << "}\n";

                            if (is_alert) {
                                ++alerts_cnt;
                                alerts_f << "{\"reason\":\"frontier_alert\",\"comp_hash\":\"" << hbuf
                                         << "\",\"comp_size\":" << sr.comp_size
                                         << ",\"capped\":" << (sr.capped ? "true" : "false")
                                         << ",\"min_d_f2\":" << sr.min_d_f2
                                         << ",\"min_std_fl_f2\":" << sr.min_std_fl_f2
                                         << ",\"f2_term_major\":" << state_json_term_major(item.st) << "}\n";
                                alerts_f.flush();
                            }
                            if (save_all_hits || is_alert) {
                                hits_f << "{\"comp_hash\":\"" << hbuf << "\",\"comp_size\":" << sr.comp_size
                                       << ",\"min_d_f2\":" << sr.min_d_f2
                                       << ",\"min_std_fl_f2\":" << sr.min_std_fl_f2
                                       << ",\"f2_term_major\":" << state_json_term_major(item.st) << "}\n";
                            }
                        }
                    }
                }
            }

            auto now = std::chrono::steady_clock::now();
            if (now >= next_emit) {
                emit_measurement("running");
                next_emit = now + std::chrono::seconds(cadence);
            }
            if (!got) {
                if (search_done.load(std::memory_order_acquire)) break;
                std::this_thread::sleep_for(std::chrono::milliseconds(20));
            }
        }
    });

    /* Pure hot-path worker threads */
    std::vector<std::thread> ws;
    ws.reserve(static_cast<size_t>(threads));
    for (int tid = 0; tid < threads; ++tid) {
        ws.emplace_back([&, tid]() {
            Rng rng(seed_off + static_cast<uint64_t>(tid + 1) * 0x9e3779b97f4a7c15ULL);
            uint64_t lw = 0, lh23 = 0, lhlt = 0;
            uint64_t lrh[29]{};
            while (!g_stop_signal.load(std::memory_order_relaxed)) {
                if (seconds > 0 && (lw & 3ULL) == 0) {
                    if (std::chrono::duration<double>(std::chrono::steady_clock::now() - t0).count() >= seconds) break;
                }
                State st = t27;
                int br = 27;
                uint64_t wseed = rng.s;
                for (int k = 0; k < max_steps; ++k) {
                    if (!try_flip_f2(st, rng)) continue;
                    if (reduce_f2(st) > 0 && st.r < br) {
                        br = st.r;
                        if (st.r <= 23) {
                            if (st.r == 23) ++lh23;
                            else ++lhlt;
                            HitItem item{st, tid, lw, wseed};
                            std::lock_guard<std::mutex> lk(q_mtx);
                            if (hit_q.size() < MAX_QUEUE) {
                                hit_q.push_back(item);
                            } else {
                                queue_drops.fetch_add(1, std::memory_order_relaxed);
                            }
                        }
                    }
                    if (st.r <= 22) break;
                }
                ++lrh[br];
                ++lw;
                if ((lw & 15ULL) == 0) {
                    walks.fetch_add(lw, std::memory_order_relaxed); lw = 0;
                    hits_23.fetch_add(lh23, std::memory_order_relaxed); lh23 = 0;
                    hits_lt23.fetch_add(lhlt, std::memory_order_relaxed); lhlt = 0;
                    for (int r = 1; r <= 27; ++r) {
                        if (lrh[r]) { rh[r].fetch_add(lrh[r], std::memory_order_relaxed); lrh[r] = 0; }
                    }
                }
            }
            walks.fetch_add(lw, std::memory_order_relaxed);
            hits_23.fetch_add(lh23, std::memory_order_relaxed);
            hits_lt23.fetch_add(lhlt, std::memory_order_relaxed);
            for (int r = 1; r <= 27; ++r) {
                if (lrh[r]) rh[r].fetch_add(lrh[r], std::memory_order_relaxed);
            }
        });
    }

    for (auto& th : ws) th.join();
    search_done.store(true, std::memory_order_release);
    consumer.join();

    comps_f.flush();
    alerts_f.flush();
    hits_f.flush();

    bool interrupted = g_stop_signal.load(std::memory_order_relaxed);
    emit_measurement(interrupted ? "interrupted" : "completed");

    double elapsed = std::chrono::duration<double>(std::chrono::steady_clock::now() - t0).count();
    uint64_t w = walks.load();
    uint64_t h23 = hits_23.load();
    uint64_t dc = distinct_comps.load();

    std::ostringstream sum;
    sum << std::fixed << std::setprecision(2)
        << "{\"status\":\"" << (interrupted ? "interrupted" : "completed") << "\""
        << ",\"exp_id\":\"" << json_escape(exp_id) << "\""
        << ",\"telemetry_on\":" << (telemetry_on ? "true" : "false")
        << ",\"elapsed_s\":" << elapsed
        << ",\"threads\":" << threads
        << ",\"max_steps\":" << max_steps
        << ",\"seed\":" << seed_off
        << ",\"walks\":" << w
        << ",\"walks_per_s\":" << (elapsed > 0.0 ? w / elapsed : 0.0)
        << ",\"hits_23\":" << h23
        << ",\"hits_lt23\":" << hits_lt23.load()
        << ",\"hit_pct\":" << (w > 0 ? h23 * 100.0 / w : 0.0)
        << ",\"distinct_comps\":" << dc
        << ",\"distinct_per_min\":" << (elapsed > 0.0 ? dc * 60.0 / elapsed : 0.0)
        << ",\"d60_comps\":" << d60_comps.load()
        << ",\"alerts\":" << alerts_cnt.load()
        << ",\"min_d_f2\":" << (best_d_f2.load() < 999 ? std::to_string(best_d_f2.load()) : "null")
        << ",\"max_comp_size\":" << (max_comp_size.load() > 0 ? std::to_string(max_comp_size.load()) : "null")
        << ",\"queue_drops\":" << queue_drops.load()
        << ",\"mv_emitted\":" << mv_emitted.load()
        << ",\"mv_errors\":" << mv_errors.load()
        << "}\n";

    std::ofstream sf(out_dir + "/summary.json");
    sf << sum.str();
    sf.close();
    std::cout << sum.str();

    if (stop_a2.load()) return 75;
    return (mv_errors.load() == 0) ? 0 : 1;
}
