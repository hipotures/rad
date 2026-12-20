/*
 * C_3-seeded symmetry-breaking 27 ->(C_3)-> 24 ->(free F_2)-> 23 (or <=22) campaign.
 * Uses tr(A B C) coordinates internally; transposes leg C back on output so hits match
 * check.py / screen_f2 coordinates (term-major, verified exact 729/729 over F_2!).
 */
#include <algorithm>
#include <atomic>
#include <chrono>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <fstream>
#include <mutex>
#include <thread>
#include <unordered_set>
#include <vector>

struct Triple { uint16_t a, b, c; };

static inline uint16_t tr3(uint16_t m) {
    uint16_t out = 0;
    for (int i = 0; i < 3; i++)
        for (int j = 0; j < 3; j++)
            if ((m >> (3 * i + j)) & 1)
                out |= (uint16_t)(1u << (3 * j + i));
    return out;
}
static inline uint64_t splitmix64(uint64_t &x) {
    x += 0x9e3779b97f4a7c15ULL;
    uint64_t z = x;
    z = (z ^ (z >> 30)) * 0xbf58476d1ce4e5b9ULL;
    z = (z ^ (z >> 27)) * 0x94d049bb133111ebULL;
    return z ^ (z >> 31);
}
static inline uint64_t rnd_u(uint64_t &rng, uint64_t n) { return splitmix64(rng) % n; }
static inline Triple rot(Triple t, int s) {
    if (s == 0) return t;
    if (s == 1) return {t.b, t.c, t.a};
    return {t.c, t.a, t.b};
}
static inline uint16_t leg_of(const Triple &t, int l) { return l == 0 ? t.a : (l == 1 ? t.b : t.c); }
static inline void set_leg(Triple &t, int l, uint16_t v) {
    if (l == 0) t.a = v; else if (l == 1) t.b = v; else t.c = v;
}

static bool verify_729_tr(const std::vector<Triple> &terms) {
    for (int p = 0; p < 9; p++) {
        int i = p / 3, j = p % 3;
        for (int q = 0; q < 9; q++) {
            int j2 = q / 3, k = q % 3;
            for (int r = 0; r < 9; r++) {
                int ci = r / 3, ck = r % 3;
                int parity = 0;
                for (const auto &t : terms) parity ^= ((t.a >> p) & (t.b >> q) & (t.c >> r) & 1);
                if (parity != ((j == j2 && ci == k && ck == i) ? 1 : 0)) return false;
            }
        }
    }
    return true;
}

static uint64_t hash_terms(const std::vector<Triple> &terms) {
    std::vector<uint32_t> p(terms.size());
    for (size_t i = 0; i < terms.size(); i++)
        p[i] = ((uint32_t)terms[i].a << 18) | ((uint32_t)terms[i].b << 9) | terms[i].c;
    std::sort(p.begin(), p.end());
    uint64_t h = 0xcbf29ce484222325ULL;
    for (uint32_t x : p) { h ^= x; h *= 0x100000001b3ULL; }
    return h;
}

static void reduce_c3(std::vector<uint16_t> &F, std::vector<Triple> &O) {
    bool changed = true;
    while (changed) {
        changed = false;
        for (size_t i = 0; i < O.size(); ) {
            if (!O[i].a || !O[i].b || !O[i].c) { O[i] = O.back(); O.pop_back(); changed = true; continue; }
            if (O[i].a == O[i].b && O[i].b == O[i].c) {
                uint16_t x = O[i].a; O[i] = O.back(); O.pop_back();
                bool found = false;
                for (size_t j = 0; j < F.size(); j++)
                    if (F[j] == x) { F[j] = F.back(); F.pop_back(); found = true; break; }
                if (!found) F.push_back(x);
                changed = true; continue;
            }
            i++;
        }
        for (size_t i = 0; i < F.size() && !changed; i++) {
            if (!F[i]) { F[i] = F.back(); F.pop_back(); changed = true; break; }
            for (size_t j = 0; j < i; j++)
                if (F[i] == F[j]) { F[i] = F.back(); F.pop_back(); F[j] = F.back(); F.pop_back(); changed = true; break; }
        }
        for (size_t i = 0; i < O.size() && !changed; i++) {
            for (size_t j = 0; j < i && !changed; j++) {
                for (int s = 0; s < 3; s++) {
                    Triple q = rot(O[j], s);
                    int eq = (O[i].a == q.a) + (O[i].b == q.b) + (O[i].c == q.c);
                    if (eq == 3) {
                        O[i] = O.back(); O.pop_back(); O[j] = O.back(); O.pop_back(); changed = true; break;
                    } else if (eq == 2) {
                        if (O[i].a != q.a) O[j] = {uint16_t(O[i].a ^ q.a), O[i].b, O[i].c};
                        else if (O[i].b != q.b) O[j] = {O[i].a, uint16_t(O[i].b ^ q.b), O[i].c};
                        else O[j] = {O[i].a, O[i].b, uint16_t(O[i].c ^ q.c)};
                        O[i] = O.back(); O.pop_back(); changed = true; break;
                    }
                }
            }
        }
    }
}

static void reduce_free(std::vector<Triple> &m) {
    bool changed = true;
    while (changed) {
        changed = false;
        for (size_t i = 0; i < m.size(); ) {
            if (!m[i].a || !m[i].b || !m[i].c) { m[i] = m.back(); m.pop_back(); changed = true; continue; }
            i++;
        }
        for (size_t i = 0; i < m.size() && !changed; i++) {
            for (size_t j = 0; j < i; j++) {
                int eq = (m[i].a == m[j].a) + (m[i].b == m[j].b) + (m[i].c == m[j].c);
                if (eq >= 2) {
                    if (eq == 3) {
                        m[i] = m.back(); m.pop_back();
                        m[j] = m.back(); m.pop_back();
                    } else {
                        if (m[i].a != m[j].a) m[j].a ^= m[i].a;
                        else if (m[i].b != m[j].b) m[j].b ^= m[i].b;
                        else m[j].c ^= m[i].c;
                        if (!m[j].a || !m[j].b || !m[j].c) {
                            m[i] = m.back(); m.pop_back();
                            m[j] = m.back(); m.pop_back();
                        } else {
                            m[i] = m.back(); m.pop_back();
                        }
                    }
                    changed = true; break;
                }
            }
        }
    }
}

static std::mutex g_mtx;
static std::ofstream g_out;
static std::unordered_set<uint64_t> g_seen24;
static std::unordered_set<uint64_t> g_seen_hits;
static std::atomic<uint64_t> g_c3_walks{0}, g_r24_gen{0}, g_hits23{0}, g_uniq_hits23{0}, g_hits22{0}, g_free_steps{0};

static void record_hit(const std::vector<Triple> &terms_tr, int r) {
    uint64_t hh = hash_terms(terms_tr);
    {
        std::lock_guard<std::mutex> lk(g_mtx);
        if (r <= 22) g_hits22.fetch_add(1);
        else g_hits23.fetch_add(1);
        if (r >= 23 && !g_seen_hits.insert(hh).second) return;
    }
    if (!verify_729_tr(terms_tr)) {
        std::lock_guard<std::mutex> lk(g_mtx);
        fprintf(stderr, "ERROR: hit r=%d failed 729/729 check!\n", r);
        return;
    }
    std::lock_guard<std::mutex> lk(g_mtx);
    uint64_t id = g_uniq_hits23.fetch_add(1);
    g_out << "{\"lane\":\"c3_break24\",\"id\":" << id << ",\"rank\":" << r << ",\"f2\":[[";
    for (int l = 0; l < 3; l++) {
        if (l) g_out << "],[";
        for (size_t i = 0; i < terms_tr.size(); i++) {
            if (i) g_out << ",";
            uint16_t v = (l == 0) ? terms_tr[i].a : ((l == 1) ? terms_tr[i].b : tr3(terms_tr[i].c));
            g_out << v;
        }
    }
    g_out << "]]}\n";
    g_out.flush();
    if (r <= 22) fprintf(stderr, "URGENT FINDING: c3_break24 REACHED RANK %d!\n", r);
}

static void worker(int tid, double seconds, uint64_t seed) {
    uint64_t rng = seed ^ ((uint64_t)(tid + 1) * 0xd1342543de82ef95ULL);
    auto deadline = std::chrono::steady_clock::now() + std::chrono::duration<double>(seconds);
    bool checked_24 = false;

    struct FC3 { size_t i, j; int s, l; };
    struct FFree { size_t i, j; int l; };
    std::vector<FC3> c3c;
    std::vector<FFree> fc;
    c3c.reserve(256); fc.reserve(256);

    while (std::chrono::steady_clock::now() < deadline) {
        /* Phase 1: exact C_3 descent 27 -> 24 */
        std::vector<uint16_t> F = {1u << 0, 1u << 4, 1u << 8};
        std::vector<Triple> O = {
            {1u << 1, 1u << 5, 1u << 6}, {1u << 2, 1u << 7, 1u << 3},
            {1u << 0, 1u << 1, 1u << 3}, {1u << 0, 1u << 2, 1u << 6},
            {1u << 4, 1u << 3, 1u << 1}, {1u << 4, 1u << 5, 1u << 7},
            {1u << 8, 1u << 6, 1u << 2}, {1u << 8, 1u << 7, 1u << 5},
        };
        g_c3_walks.fetch_add(1, std::memory_order_relaxed);
        bool got24 = false;
        int post24_mix = (int)(20 + rnd_u(rng, 101));
        for (int step = 0; step < 800; step++) {
            int r = (int)(F.size() + 3 * O.size());
            if (r == 24) {
                if (post24_mix <= 0) { got24 = true; break; }
                post24_mix--;
            } else if (r < 24) { got24 = true; break; }
            c3c.clear();
            for (size_t i = 0; i < O.size(); i++)
                for (size_t j = 0; j < i; j++)
                    for (int s = 0; s < 3; s++) {
                        Triple q = rot(O[j], s);
                        if (O[i].a == q.a) c3c.push_back({i, j, s, 0});
                        if (O[i].b == q.b) c3c.push_back({i, j, s, 1});
                        if (O[i].c == q.c) c3c.push_back({i, j, s, 2});
                    }
            if (c3c.empty()) break;
            auto c = c3c[rnd_u(rng, c3c.size())];
            Triple p = O[c.i], q = rot(O[c.j], c.s);
            if (rnd_u(rng, 2)) std::swap(p, q);
            int a = (c.l + 1) % 3, b = (c.l + 2) % 3;
            uint16_t na = leg_of(p, a) ^ leg_of(q, a), nb = leg_of(q, b) ^ leg_of(p, b);
            if (!na || !nb) continue;
            set_leg(p, a, na); set_leg(q, b, nb);
            O[c.i] = p; O[c.j] = q;
            reduce_c3(F, O);
        }
        if (!got24) continue;

        /* Expand to full free terms */
        std::vector<Triple> m;
        m.reserve(F.size() + 3 * O.size());
        for (uint16_t x : F) m.push_back({x, x, x});
        for (Triple o : O) { m.push_back(o); m.push_back(rot(o, 1)); m.push_back(rot(o, 2)); }
        if (!checked_24) {
            if (!verify_729_tr(m)) { fprintf(stderr, "FATAL: r=24 C3 state invalid!\n"); exit(1); }
            checked_24 = true;
        }
        uint64_t h24 = hash_terms(m);
        {
            std::lock_guard<std::mutex> lk(g_mtx);
            g_seen24.insert(h24);
        }
        g_r24_gen.fetch_add(1, std::memory_order_relaxed);
        if (m.size() <= 23) { record_hit(m, (int)m.size()); continue; }

        /* Phase 2: free F_2 symmetry-breaking walk 24 -> 23 (up to 3000 steps, rare plus p=1/96 at r<=25) */
        for (int step = 0; step < 3000; step++) {
            int r = (int)m.size();
            if (r <= 23) { record_hit(m, r); break; }
            if (r >= 27) break;
            if (r <= 25 && rnd_u(rng, 96) == 0 && r >= 2) {
                size_t i = rnd_u(rng, r);
                size_t j = (i + 1 + rnd_u(rng, r - 1)) % r;
                int p0 = (int)rnd_u(rng, 3);
                int p1 = (p0 + 1 + (int)rnd_u(rng, 2)) % 3;
                int p2 = 3 - p0 - p1;
                if (leg_of(m[i], p0) != leg_of(m[j], p0) &&
                    leg_of(m[i], p1) != leg_of(m[j], p1) &&
                    leg_of(m[i], p2) != leg_of(m[j], p2)) {
                    Triple ni = m[i], nj = m[j], nk = m[i];
                    set_leg(ni, p2, uint16_t(leg_of(m[i], p2) ^ leg_of(m[j], p2)));
                    set_leg(nj, p0, uint16_t(leg_of(m[i], p0) ^ leg_of(m[j], p0)));
                    set_leg(nk, p1, uint16_t(leg_of(m[i], p1) ^ leg_of(m[j], p1)));
                    set_leg(nk, p2, leg_of(m[j], p2));
                    m[i] = ni; m[j] = nj; m.push_back(nk);
                    reduce_free(m);
                    g_free_steps.fetch_add(1, std::memory_order_relaxed);
                    continue;
                }
            }
            fc.clear();
            for (size_t i = 0; i < m.size(); i++)
                for (size_t j = 0; j < i; j++) {
                    if (m[i].a == m[j].a) fc.push_back({i, j, 0});
                    if (m[i].b == m[j].b) fc.push_back({i, j, 1});
                    if (m[i].c == m[j].c) fc.push_back({i, j, 2});
                }
            if (fc.empty()) break;
            auto c = fc[rnd_u(rng, fc.size())];
            size_t i = c.i, j = c.j;
            if (rnd_u(rng, 2)) std::swap(i, j);
            int a = (c.l + 1) % 3, b = (c.l + 2) % 3;
            uint16_t na = leg_of(m[i], a) ^ leg_of(m[j], a);
            uint16_t nb = leg_of(m[j], b) ^ leg_of(m[i], b);
            if (!na || !nb) continue;
            set_leg(m[i], a, na);
            set_leg(m[j], b, nb);
            reduce_free(m);
            g_free_steps.fetch_add(1, std::memory_order_relaxed);
        }
    }
}

int main(int argc, char **argv) {
    double seconds = (argc >= 2) ? atof(argv[1]) : 300.0;
    const char *out_path = (argc >= 3) ? argv[2] : "work/swarm-campaign/hits/oneshot54.jsonl";
    uint64_t seed = (argc >= 4) ? strtoull(argv[3], nullptr, 10) : 777001ULL;
    g_out.open(out_path, std::ios::out | std::ios::app);
    if (!g_out) { perror(out_path); return 1; }

    std::vector<std::thread> th;
    for (int i = 0; i < 4; i++) th.emplace_back(worker, i, seconds, seed + i);
    for (auto &t : th) t.join();
    g_out.close();

    printf("c3_walks=%llu r24_gen=%llu unique_r24=%zu free_steps=%llu hits23=%llu uniq_hits23=%llu hits22=%llu elapsed=%.1fs hits_per_min=%.2f\n",
           (unsigned long long)g_c3_walks.load(),
           (unsigned long long)g_r24_gen.load(),
           g_seen24.size(),
           (unsigned long long)g_free_steps.load(),
           (unsigned long long)g_hits23.load(),
           (unsigned long long)g_uniq_hits23.load(),
           (unsigned long long)g_hits22.load(),
           seconds,
           (g_hits23.load() + g_hits22.load()) * 60.0 / seconds);
    return 0;
}
