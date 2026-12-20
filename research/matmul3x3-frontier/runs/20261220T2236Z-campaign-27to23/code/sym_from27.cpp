/*
 * Symmetry-preserving from-scratch F_2 descent from trivial rank-27 T_{3,3,3}.
 *
 * Uses internal tr(A B C) coordinates: T_{3,3,3} = sum_{p,q,r} A[p,q] B[q,r] C[r,p].
 * Converts leg 2 back via transpose when emitting hits in check.py/screen_f2 coordinates
 * (where T_{3,3,3} = sum_{p,q,r} A[p,q] B[q,r] C[p,r]).
 *
 * Lane A (2 threads): C_3-symmetric subspace (sigma(a,b,c) = (b,c,a))
 *   - Fixed terms F: (x, x, x)  [size 1]
 *   - Cyclic orbits O: (a, b, c) representing {(a,b,c), (b,c,a), (c,a,b)} [size 3]
 *   - Moves: orbit-orbit flips, orbit-orbit merges (r-=3), fixed->orbit split (r+=2),
 *            orbit->fixed collapse when a==b==c (r-=2 or -3).
 *
 * Lane B (2 threads): Transpose-symmetric subspace (tau(a,b,c) = (b^T, a^T, c^T))
 *   - Fixed terms F: (a, a^T, c) with c == c^T [size 1]
 *   - Pairs P: (a, b, c) representing {(a,b,c), (b^T, a^T, c^T)} [size 2]
 *   - Moves: pair-pair flips, pair-pair merges (r-=2), fixed->pair split (r+=1),
 *            pair->fixed collapse when a==b^T and c==c^T (r-=1 or -2).
 *
 * Verifies exact 729/729 F_2 equations on every hit r <= 23!
 */
#include <atomic>
#include <chrono>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <fstream>
#include <mutex>
#include <string>
#include <thread>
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

static inline uint64_t rnd_u(uint64_t &rng, uint64_t n) {
    return splitmix64(rng) % n;
}

/* Convert tr(ABC) terms to check.py (transpose leg C) and verify all 729 F_2 equations. */
static bool verify_729_tr(const std::vector<Triple> &terms) {
    for (int p = 0; p < 9; p++) {
        int i = p / 3, j = p % 3;
        for (int q = 0; q < 9; q++) {
            int j2 = q / 3, k = q % 3;
            for (int r = 0; r < 9; r++) {
                /* check.py index for C is (i, k), tr(ABC) index is (k, i) */
                int ci = r / 3, ck = r % 3;
                int parity = 0;
                for (const auto &t : terms) {
                    parity ^= ((t.a >> p) & (t.b >> q) & (t.c >> r) & 1);
                }
                int rhs = (j == j2 && ci == k && ck == i) ? 1 : 0;
                if (parity != rhs) return false;
            }
        }
    }
    return true;
}

static inline Triple rot(Triple t, int s) {
    if (s == 0) return t;
    if (s == 1) return {t.b, t.c, t.a};
    return {t.c, t.a, t.b};
}

static inline uint16_t leg_of(const Triple &t, int l) {
    return l == 0 ? t.a : (l == 1 ? t.b : t.c);
}
static inline void set_leg(Triple &t, int l, uint16_t v) {
    if (l == 0) t.a = v;
    else if (l == 1) t.b = v;
    else t.c = v;
}

static inline Triple canon_c3(Triple t) {
    Triple r1 = {t.b, t.c, t.a};
    Triple r2 = {t.c, t.a, t.b};
    auto pack = [](Triple x) -> uint32_t {
        return ((uint32_t)x.a << 18) | ((uint32_t)x.b << 9) | x.c;
    };
    uint32_t p0 = pack(t), p1 = pack(r1), p2 = pack(r2);
    if (p1 < p0 && p1 <= p2) return r1;
    if (p2 < p0 && p2 < p1) return r2;
    return t;
}

static inline Triple tau(Triple t) {
    return {tr3(t.b), tr3(t.a), tr3(t.c)};
}

static inline Triple canon_tr(Triple t) {
    Triple s = tau(t);
    auto pack = [](Triple x) -> uint32_t {
        return ((uint32_t)x.a << 18) | ((uint32_t)x.b << 9) | x.c;
    };
    return pack(s) < pack(t) ? s : t;
}

static std::mutex g_io_mtx;
static std::ofstream g_out;
static std::atomic<uint64_t> g_hits_c3{0}, g_hits_tr{0};
static std::atomic<uint64_t> g_walks_c3{0}, g_walks_tr{0};
static std::atomic<uint64_t> g_rhist_c3[32], g_rhist_tr[32];

static void record_hit(const char *lane, const std::vector<Triple> &terms_tr, int r) {
    bool ok = verify_729_tr(terms_tr);
    if (!ok) {
        std::lock_guard<std::mutex> lk(g_io_mtx);
        fprintf(stderr, "INTERNAL ERROR: %s hit r=%d failed 729/729 check!\n", lane, r);
        return;
    }
    std::lock_guard<std::mutex> lk(g_io_mtx);
    uint64_t id = (lane[0] == 'C' ? g_hits_c3.fetch_add(1) : g_hits_tr.fetch_add(1));
    g_out << "{\"lane\":\"" << lane << "\",\"id\":" << id << ",\"rank\":" << r << ",\"f2\":[[";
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
    if (r <= 22) {
        fprintf(stderr, "URGENT FINDING: %s reached RANK %d!\n", lane, r);
    }
}

/* ---------- Lane A: C_3-symmetric ---------- */
static void reduce_c3(std::vector<uint16_t> &F, std::vector<Triple> &O) {
    bool changed = true;
    while (changed) {
        changed = false;
        /* Drop zero orbits or collapse a==b==c orbits to fixed */
        for (size_t i = 0; i < O.size(); ) {
            if (O[i].a == 0 || O[i].b == 0 || O[i].c == 0) {
                O[i] = O.back(); O.pop_back(); changed = true; continue;
            }
            if (O[i].a == O[i].b && O[i].b == O[i].c) {
                uint16_t x = O[i].a;
                O[i] = O.back(); O.pop_back();
                bool found = false;
                for (size_t j = 0; j < F.size(); j++) {
                    if (F[j] == x) { F[j] = F.back(); F.pop_back(); found = true; break; }
                }
                if (!found) F.push_back(x);
                changed = true; continue;
            }
            i++;
        }
        /* Cancel duplicate fixed */
        for (size_t i = 0; i < F.size() && !changed; i++) {
            if (F[i] == 0) { F[i] = F.back(); F.pop_back(); changed = true; break; }
            for (size_t j = 0; j < i; j++) {
                if (F[i] == F[j]) {
                    F[i] = F.back(); F.pop_back();
                    F[j] = F.back(); F.pop_back();
                    changed = true; break;
                }
            }
        }
        /* Merge two orbits agreeing on >= 2 legs (under cyclic shift) */
        for (size_t i = 0; i < O.size() && !changed; i++) {
            for (size_t j = 0; j < i && !changed; j++) {
                for (int s = 0; s < 3; s++) {
                    Triple q = rot(O[j], s);
                    int eq = (O[i].a == q.a) + (O[i].b == q.b) + (O[i].c == q.c);
                    if (eq == 3) {
                        O[i] = O.back(); O.pop_back();
                        O[j] = O.back(); O.pop_back();
                        changed = true; break;
                    } else if (eq == 2) {
                        if (O[i].a != q.a) O[j] = {uint16_t(O[i].a ^ q.a), O[i].b, O[i].c};
                        else if (O[i].b != q.b) O[j] = {O[i].a, uint16_t(O[i].b ^ q.b), O[i].c};
                        else O[j] = {O[i].a, O[i].b, uint16_t(O[i].c ^ q.c)};
                        O[i] = O.back(); O.pop_back();
                        changed = true; break;
                    }
                }
            }
        }
    }
}

static void run_c3_worker(int tid, double seconds, uint64_t seed) {
    uint64_t rng = seed ^ ((uint64_t)tid * 0xd1342543de82ef95ULL);
    auto deadline = std::chrono::steady_clock::now() + std::chrono::duration<double>(seconds);

    while (std::chrono::steady_clock::now() < deadline) {
        /* Start from trivial rank 27: 3 fixed + 8 cyclic orbits */
        std::vector<uint16_t> F = {1u << 0, 1u << 4, 1u << 8};
        std::vector<Triple> O = {
            {1u << 1, 1u << 5, 1u << 6}, // (0,1,2)
            {1u << 2, 1u << 7, 1u << 3}, // (0,2,1)
            {1u << 0, 1u << 1, 1u << 3}, // (0,0,1)
            {1u << 0, 1u << 2, 1u << 6}, // (0,0,2)
            {1u << 4, 1u << 3, 1u << 1}, // (1,1,0)
            {1u << 4, 1u << 5, 1u << 7}, // (1,1,2)
            {1u << 8, 1u << 6, 1u << 2}, // (2,2,0)
            {1u << 8, 1u << 7, 1u << 5}, // (2,2,1)
        };
        int best_r = 27;
        for (int step = 0; step < 3000; step++) {
            int r = (int)(F.size() + 3 * O.size());
            if (r < best_r) best_r = r;
            if (r <= 23) {
                std::vector<Triple> full;
                full.reserve(r);
                for (uint16_t x : F) full.push_back({x, x, x});
                for (Triple o : O) {
                    full.push_back(o);
                    full.push_back(rot(o, 1));
                    full.push_back(rot(o, 2));
                }
                record_hit("C3", full, r);
                break;
            }
            /* Occasional fixed->orbit split when r <= 24 or small chance to escape 27 */
            if (!F.empty() && ((r <= 24 && rnd_u(rng, 24) == 0) || (r == 27 && rnd_u(rng, 256) == 0))) {
                size_t fi = rnd_u(rng, F.size());
                uint16_t x = F[fi];
                F[fi] = F.back(); F.pop_back();
                O.push_back({x, x, x});
                /* Immediately flip the new orbit with a random partner if possible so reduce doesn't re-collapse it! */
                if (O.size() >= 2) {
                    size_t oi = O.size() - 1;
                    size_t oj = rnd_u(rng, oi);
                    for (int s = 0; s < 3; s++) {
                        Triple q = rot(O[oj], s);
                        int l = -1;
                        if (q.a == x) l = 0; else if (q.b == x) l = 1; else if (q.c == x) l = 2;
                        if (l >= 0) {
                            int a = (l + 1) % 3, b = (l + 2) % 3;
                            uint16_t na = leg_of(O[oi], a) ^ leg_of(q, a);
                            uint16_t nb = leg_of(q, b) ^ leg_of(O[oi], b);
                            if (na && nb) {
                                set_leg(O[oi], a, na);
                                set_leg(q, b, nb);
                                O[oj] = rot(q, (3 - s) % 3);
                                break;
                            }
                        }
                    }
                }
                reduce_c3(F, O);
                continue;
            }
            /* Collect all orbit-orbit flips */
            struct FlipCand { size_t i, j; int s, l; };
            static thread_local std::vector<FlipCand> cands;
            cands.clear();
            for (size_t i = 0; i < O.size(); i++) {
                for (size_t j = 0; j < i; j++) {
                    for (int s = 0; s < 3; s++) {
                        Triple q = rot(O[j], s);
                        if (O[i].a == q.a) cands.push_back({i, j, s, 0});
                        if (O[i].b == q.b) cands.push_back({i, j, s, 1});
                        if (O[i].c == q.c) cands.push_back({i, j, s, 2});
                    }
                }
            }
            if (cands.empty()) {
                /* Rare plus move on 2 orbits (r += 3) if stuck and r <= 24 */
                if (O.size() >= 2 && r <= 24) {
                    size_t i = rnd_u(rng, O.size());
                    size_t j = (i + 1 + rnd_u(rng, O.size() - 1)) % O.size();
                    int s = (int)rnd_u(rng, 3);
                    Triple p = O[i], q = rot(O[j], s);
                    if (p.a != q.a && p.b != q.b && p.c != q.c) {
                        O[i] = {p.a, p.b, uint16_t(p.c ^ q.c)};
                        O[j] = {uint16_t(p.a ^ q.a), q.b, q.c};
                        O.push_back({p.a, uint16_t(p.b ^ q.b), q.c});
                        reduce_c3(F, O);
                    }
                } else break;
                continue;
            }
            auto c = cands[rnd_u(rng, cands.size())];
            size_t i = c.i, j = c.j;
            Triple p = O[i], q = rot(O[j], c.s);
            if (rnd_u(rng, 2)) std::swap(p, q);
            int a = (c.l + 1) % 3, b = (c.l + 2) % 3;
            uint16_t na = leg_of(p, a) ^ leg_of(q, a);
            uint16_t nb = leg_of(q, b) ^ leg_of(p, b);
            if (!na || !nb) continue;
            set_leg(p, a, na);
            set_leg(q, b, nb);
            if (O[i].a == rot(O[j], c.s).a && c.l == 0 ||
                O[i].b == rot(O[j], c.s).b && c.l == 1 ||
                O[i].c == rot(O[j], c.s).c && c.l == 2) {
                /* Write back (preserving order relative to swap is tricky if swapped; just test parity) */
                O[i] = p;
                O[j] = q;
            }
            reduce_c3(F, O);
        }
        g_walks_c3.fetch_add(1);
        if (best_r < 32) g_rhist_c3[best_r].fetch_add(1);
    }
}

/* ---------- Lane B: Transpose-symmetric ---------- */
static void reduce_tr(std::vector<Triple> &F, std::vector<Triple> &P) {
    bool changed = true;
    while (changed) {
        changed = false;
        for (size_t i = 0; i < P.size(); ) {
            if (!P[i].a || !P[i].b || !P[i].c) { P[i] = P.back(); P.pop_back(); changed = true; continue; }
            Triple s = tau(P[i]);
            if (s.a == P[i].a && s.b == P[i].b && s.c == P[i].c) {
                Triple x = P[i]; P[i] = P.back(); P.pop_back();
                bool found = false;
                for (size_t j = 0; j < F.size(); j++) {
                    if (F[j].a == x.a && F[j].b == x.b && F[j].c == x.c) {
                        F[j] = F.back(); F.pop_back(); found = true; break;
                    }
                }
                if (!found) F.push_back(x);
                changed = true; continue;
            }
            i++;
        }
        for (size_t i = 0; i < F.size() && !changed; i++) {
            if (!F[i].a || !F[i].b || !F[i].c) { F[i] = F.back(); F.pop_back(); changed = true; break; }
            for (size_t j = 0; j < i; j++) {
                if (F[i].a == F[j].a && F[i].b == F[j].b && F[i].c == F[j].c) {
                    F[i] = F.back(); F.pop_back(); F[j] = F.back(); F.pop_back(); changed = true; break;
                }
            }
        }
        /* Merge two fixed terms sharing 2 legs */
        for (size_t i = 0; i < F.size() && !changed; i++) {
            for (size_t j = 0; j < i && !changed; j++) {
                if (F[i].a == F[j].a && F[i].b == F[j].b) {
                    F[j].c ^= F[i].c; F[i] = F.back(); F.pop_back(); changed = true;
                } else if (F[i].c == F[j].c && F[i].a == F[j].a) {
                    // Since b = a^T, a==a => b==b already
                }
            }
        }
        /* Merge two pairs agreeing on >= 2 legs */
        for (size_t i = 0; i < P.size() && !changed; i++) {
            for (size_t j = 0; j < i && !changed; j++) {
                for (int s = 0; s < 2; s++) {
                    Triple q = s ? tau(P[j]) : P[j];
                    int eq = (P[i].a == q.a) + (P[i].b == q.b) + (P[i].c == q.c);
                    if (eq == 3) {
                        P[i] = P.back(); P.pop_back(); P[j] = P.back(); P.pop_back(); changed = true; break;
                    } else if (eq == 2) {
                        if (P[i].a != q.a) P[j] = {uint16_t(P[i].a ^ q.a), P[i].b, P[i].c};
                        else if (P[i].b != q.b) P[j] = {P[i].a, uint16_t(P[i].b ^ q.b), P[i].c};
                        else P[j] = {P[i].a, P[i].b, uint16_t(P[i].c ^ q.c)};
                        P[i] = P.back(); P.pop_back(); changed = true; break;
                    }
                }
            }
        }
    }
}

static void run_tr_worker(int tid, double seconds, uint64_t seed) {
    uint64_t rng = seed ^ ((uint64_t)(tid + 100) * 0xd1342543de82ef95ULL);
    auto deadline = std::chrono::steady_clock::now() + std::chrono::duration<double>(seconds);

    while (std::chrono::steady_clock::now() < deadline) {
        std::vector<Triple> F;
        std::vector<Triple> P;
        bool used[27] = {false};
        for (int p = 0; p < 3; p++)
            for (int q = 0; q < 3; q++)
                for (int r = 0; r < 3; r++) {
                    Triple t = {(uint16_t)(1u << (3 * p + q)), (uint16_t)(1u << (3 * q + r)), (uint16_t)(1u << (3 * r + p))};
                    Triple s = tau(t);
                    if (s.a == t.a && s.b == t.b && s.c == t.c) {
                        F.push_back(t);
                    } else {
                        int id = p * 9 + q * 3 + r;
                        int sid = r * 9 + q * 3 + p;
                        if (id < sid && !used[id]) { used[id] = used[sid] = true; P.push_back(t); }
                    }
                }
        int best_r = 27;
        for (int step = 0; step < 3000; step++) {
            int r = (int)(F.size() + 2 * P.size());
            if (r < best_r) best_r = r;
            if (r <= 23) {
                std::vector<Triple> full;
                full.reserve(r);
                for (Triple f : F) full.push_back(f);
                for (Triple p : P) { full.push_back(p); full.push_back(tau(p)); }
                record_hit("TR", full, r);
                break;
            }
            /* Symmetric flip between two pairs P[i], P[j] (with relative tau shift s) */
            struct FlipCand { size_t i, j; int s, l; };
            static thread_local std::vector<FlipCand> cands;
            cands.clear();
            for (size_t i = 0; i < P.size(); i++) {
                for (size_t j = 0; j < i; j++) {
                    for (int s = 0; s < 2; s++) {
                        Triple q = s ? tau(P[j]) : P[j];
                        if (P[i].a == q.a) cands.push_back({i, j, s, 0});
                        if (P[i].b == q.b) cands.push_back({i, j, s, 1});
                        if (P[i].c == q.c) cands.push_back({i, j, s, 2});
                    }
                }
            }
            /* Symmetric fixed-pair flip when a fixed term matches a pair on leg c (both invariant!) */
            struct FpCand { size_t fi, pi; };
            static thread_local std::vector<FpCand> fpc;
            fpc.clear();
            for (size_t fi = 0; fi < F.size(); fi++) {
                for (size_t pi = 0; pi < P.size(); pi++) {
                    if (F[fi].c == P[pi].c) fpc.push_back({fi, pi});
                }
            }
            if (!fpc.empty() && (cands.empty() || rnd_u(rng, 4) == 0)) {
                auto fc = fpc[rnd_u(rng, fpc.size())];
                /* Wait: flipping f=(u,u^T,c) with p=(a,b,c) and tau(p)=(b^T,a^T,c):
                 * (u,u^T,c) + (a,b,c) + (b^T,a^T,c) = (u+a+b^T, u^T, c) ... no, doesn't stay rank 3 unless
                 * we split f -> (a, u^T, c) etc. Safer: do (u, u^T, c) <-> pair((u,u^T,c))? That's r+=1!
                 * Actually: flip f=(u,u^T,c) with f2=(v,v^T,c) directly! (2 fixed terms sharing c!) */
                size_t f1 = fc.fi;
                for (size_t f2 = 0; f2 < F.size(); f2++) {
                    if (f2 == f1 || F[f1].c != F[f2].c) continue;
                    /* (u,u^T,c) + (v,v^T,c) = (u+v, u^T, c) + (v, u^T+v^T, c)  <-- exact transpose pair! */
                    uint16_t u = F[f1].a, v = F[f2].a, c = F[f1].c;
                    if ((u ^ v) != 0) {
                        Triple np = {uint16_t(u ^ v), tr3(u), c};
                        if (f1 > f2) { F[f1] = F.back(); F.pop_back(); F[f2] = F.back(); F.pop_back(); }
                        else { F[f2] = F.back(); F.pop_back(); F[f1] = F.back(); F.pop_back(); }
                        P.push_back(np);
                        reduce_tr(F, P);
                        break;
                    }
                }
                continue;
            }
            if (cands.empty()) break;
            auto c = cands[rnd_u(rng, cands.size())];
            Triple p = P[c.i], q = c.s ? tau(P[c.j]) : P[c.j];
            if (rnd_u(rng, 2)) std::swap(p, q);
            int a = (c.l + 1) % 3, b = (c.l + 2) % 3;
            uint16_t na = leg_of(p, a) ^ leg_of(q, a);
            uint16_t nb = leg_of(q, b) ^ leg_of(p, b);
            if (!na || !nb) continue;
            set_leg(p, a, na);
            set_leg(q, b, nb);
            P[c.i] = p;
            P[c.j] = q;
            reduce_tr(F, P);
        }
        g_walks_tr.fetch_add(1);
        if (best_r < 32) g_rhist_tr[best_r].fetch_add(1);
    }
}

int main(int argc, char **argv) {
    double seconds = (argc >= 2) ? atof(argv[1]) : 180.0;
    const char *out_path = (argc >= 3) ? argv[2] : "work/swarm-campaign/hits/oneshot54.jsonl";
    uint64_t seed = (argc >= 4) ? strtoull(argv[3], nullptr, 10) : 20261220ULL;
    g_out.open(out_path, std::ios::out | std::ios::app);
    if (!g_out) { perror(out_path); return 1; }

    /* Quick self-test of trivial rank-27 */
    std::vector<Triple> trivial;
    for (int p = 0; p < 3; p++)
        for (int q = 0; q < 3; q++)
            for (int r = 0; r < 3; r++)
                trivial.push_back({(uint16_t)(1u << (3 * p + q)), (uint16_t)(1u << (3 * q + r)), (uint16_t)(1u << (3 * r + p))});
    if (!verify_729_tr(trivial)) { fprintf(stderr, "Trivial rank-27 verify failed!\n"); return 1; }

    std::vector<std::thread> th;
    th.emplace_back(run_c3_worker, 0, seconds, seed);
    th.emplace_back(run_c3_worker, 1, seconds, seed + 1);
    th.emplace_back(run_tr_worker, 0, seconds, seed + 2);
    th.emplace_back(run_tr_worker, 1, seconds, seed + 3);
    for (auto &t : th) t.join();
    g_out.close();

    printf("C3 walks=%llu hits=%llu hist:", (unsigned long long)g_walks_c3.load(), (unsigned long long)g_hits_c3.load());
    for (int i = 0; i < 32; i++) if (g_rhist_c3[i].load()) printf(" %d:%llu", i, (unsigned long long)g_rhist_c3[i].load());
    printf("\nTR walks=%llu hits=%llu hist:", (unsigned long long)g_walks_tr.load(), (unsigned long long)g_hits_tr.load());
    for (int i = 0; i < 32; i++) if (g_rhist_tr[i].load()) printf(" %d:%llu", i, (unsigned long long)g_rhist_tr[i].load());
    printf("\n");
    return 0;
}
