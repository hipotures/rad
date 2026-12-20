/*
 * screen_f2: Reusable exact F_2 flip-graph screener for rank-23 T_{3,3,3} classes.
 *
 * Input: stdin or file argument containing lines of the form:
 *   <label> <69 integers: a0 b0 c0 ... a22 b22 c22>
 * (or raw 23x3 file when called with `--raw <label> <path>`).
 *
 * Output: JSONL, one line per DISTINCT raw F_2 component (deduped across inputs by
 * canonical min-node hash), with exact:
 *   comp_size, capped, min_d_f2, min_std_fl_f2, oneshot_f2_lb, core_f2_lb,
 *   z_legs_at_min_fl, d60_nodes, d61_nodes, d61_z0_nodes, d61_le1_hist, ...
 *
 * Usage:
 *   ./screen_f2 < seeds.txt
 *   ./screen_f2 --raw myclass seed.txt
 *   ./screen_f2 --detail3072 seed_3072.txt
 */
#include <stdio.h>
#include <stdlib.h>
#include <stdint.h>
#include <string.h>

#define R 23
#define MAX_NODES 45000
#define HASH_SIZE (1 << 18)
#define HASH_MASK (HASH_SIZE - 1)

typedef struct { uint32_t t[R]; } Node;
static Node nodes[MAX_NODES];
static int htab[HASH_SIZE];

/* Seen component canonical hashes (min node hash) across a batch run */
#define SEEN_CAP 8192
static uint64_t seen_comps[SEEN_CAP];
static int n_seen_comps = 0;

static int8_t r1_bit[512];
static uint8_t basis_vecs[28][3], dual_vecs[28][3];
static int num_bases = 0;
static uint64_t pm_UV[28][28], pm_UW[28][28];

static inline uint32_t pack_t(uint16_t a, uint16_t b, uint16_t c) {
    return ((uint32_t)a << 18) | ((uint32_t)b << 9) | (uint32_t)c;
}
static inline void sort_node(Node *n) {
    for (int i = 1; i < R; i++) {
        uint32_t k = n->t[i]; int j = i - 1;
        while (j >= 0 && n->t[j] > k) { n->t[j + 1] = n->t[j]; j--; }
        n->t[j + 1] = k;
    }
}
static inline uint64_t hash_node(const Node *n) {
    uint64_t h = 0xcbf29ce484222325ULL;
    for (int i = 0; i < R; i++) { h ^= n->t[i]; h *= 0x100000001b3ULL; }
    h ^= h >> 30; h *= 0xbf58476d1ce4e5b9ULL;
    h ^= h >> 27; h *= 0x94d049bb133111ebULL;
    h ^= h >> 31;
    return h;
}
static int ht_insert(const Node *n, int count) {
    uint64_t h = hash_node(n);
    size_t idx = (size_t)h & HASH_MASK;
    while (htab[idx] != -1) {
        if (memcmp(nodes[htab[idx]].t, n->t, sizeof(n->t)) == 0) return 0;
        idx = (idx + 1) & HASH_MASK;
    }
    if (count >= MAX_NODES) return -1;
    nodes[count] = *n; htab[idx] = count; return 1;
}

static void init_tables(void) {
    memset(r1_bit, -1, sizeof(r1_bit));
    for (int r = 1; r <= 7; r++)
        for (int c = 1; c <= 7; c++) {
            uint16_t m = 0;
            for (int i = 0; i < 3; i++) if ((r >> i) & 1)
                for (int j = 0; j < 3; j++) if ((c >> j) & 1)
                    m |= (uint16_t)(1u << (3 * i + j));
            r1_bit[m] = (int8_t)((r - 1) * 7 + (c - 1));
        }
    for (int a = 1; a <= 7; a++)
        for (int b = a + 1; b <= 7; b++)
            for (int c = b + 1; c <= 7; c++)
                if ((a ^ b) != c) {
                    basis_vecs[num_bases][0] = (uint8_t)a;
                    basis_vecs[num_bases][1] = (uint8_t)b;
                    basis_vecs[num_bases][2] = (uint8_t)c;
                    for (int j = 0; j < 3; j++)
                        for (int d = 1; d <= 7; d++) {
                            int ok = 1;
                            for (int i = 0; i < 3; i++)
                                if ((__builtin_popcount(basis_vecs[num_bases][i] & d) & 1) != (i == j)) { ok = 0; break; }
                            if (ok) { dual_vecs[num_bases][j] = (uint8_t)d; break; }
                        }
                    num_bases++;
                }
    for (int u = 0; u < 28; u++)
        for (int v = 0; v < 28; v++) {
            uint64_t mUV = 0, mUW = 0;
            for (int i = 0; i < 3; i++)
                for (int j = 0; j < 3; j++) {
                    mUV |= 1ULL << ((basis_vecs[u][i] - 1) * 7 + (dual_vecs[v][j] - 1));
                    mUW |= 1ULL << ((dual_vecs[u][i] - 1) * 7 + (basis_vecs[v][j] - 1));
                }
            pm_UV[u][v] = mUV; pm_UW[u][v] = mUW;
        }
}

static inline uint16_t transform_mat(uint16_t m, const uint8_t l_rows[3], const uint8_t r_cols[3]) {
    uint16_t out = 0;
    for (int a = 0; a < 3; a++) {
        uint8_t row = 0;
        if (l_rows[a] & 1) row ^= (uint8_t)(m & 7);
        if (l_rows[a] & 2) row ^= (uint8_t)((m >> 3) & 7);
        if (l_rows[a] & 4) row ^= (uint8_t)((m >> 6) & 7);
        for (int b = 0; b < 3; b++)
            if (__builtin_popcount(row & r_cols[b]) & 1)
                out |= (uint16_t)(1u << (3 * a + b));
    }
    return out;
}

static int f2_zero_rem_vec(const uint16_t rows[R], uint16_t out_have[32], int *out_nhave, uint16_t out_rem[32]) {
    uint8_t in_need[512] = {0}, in_have[512] = {0};
    int nhave = 0, rem = 0;
    for (int k = 0; k < 9; k++) { uint16_t e = (uint16_t)(1u << k); in_have[e] = 1; out_have[nhave++] = e; }
    for (int t = 0; t < R; t++) {
        uint16_t x = rows[t];
        if (x && !in_have[x] && !in_need[x]) { in_need[x] = 1; rem++; }
    }
    if (!rem) { *out_nhave = nhave; return 0; }
    for (int i = 0; i < nhave; i++) {
        uint16_t vi = out_have[i];
        for (int j = 0; j < i; j++) {
            uint16_t u = (uint16_t)(vi ^ out_have[j]);
            if (in_need[u]) { in_need[u] = 0; in_have[u] = 1; out_have[nhave++] = u; if (--rem == 0) { *out_nhave = nhave; return 0; } }
        }
    }
    int rcnt = 0;
    for (int v = 1; v < 512; v++) if (in_need[v]) out_rem[rcnt++] = (uint16_t)v;
    *out_nhave = nhave;
    return rcnt;
}

static int f2_zero_rem(const uint16_t rows[R]) {
    uint16_t h[32], r[32]; int nh;
    return f2_zero_rem_vec(rows, h, &nh, r);
}

/* Exact 1-helper F_2 std-basis check (does 1 XOR step from closed_0 close all remaining targets?) */
static int f2_std_one_helper(const uint16_t rows[R]) {
    uint16_t h0[32], rem0[32]; int nh0;
    int nr0 = f2_zero_rem_vec(rows, h0, &nh0, rem0);
    if (nr0 == 0) return 0;
    uint8_t in_h0[512] = {0}, in_r0[512] = {0};
    for (int i = 0; i < nh0; i++) in_h0[h0[i]] = 1;
    for (int i = 0; i < nr0; i++) in_r0[rem0[i]] = 1;
    uint8_t tried[512] = {0};
    for (int i = 0; i < nh0; i++) for (int j = 0; j < i; j++) {
        uint16_t h = (uint16_t)(h0[i] ^ h0[j]);
        if (!h || in_h0[h] || in_r0[h] || tried[h]) continue;
        tried[h] = 1;
        uint16_t have[32]; int nh = nh0;
        memcpy(have, h0, nh0 * sizeof(uint16_t));
        uint8_t in_need[512]; memcpy(in_need, in_r0, 512);
        int rem = nr0;
        have[nh++] = h;
        for (int a = 0; a < nh && rem; a++) {
            int jlim = (a == nh0) ? a : a;
            for (int b = 0; b < jlim && rem; b++) {
                uint16_t u = (uint16_t)(have[a] ^ have[b]);
                if (in_need[u]) { in_need[u] = 0; have[nh++] = u; rem--; }
            }
        }
        if (rem == 0) return 1;
    }
    return 2;
}

static int f2_rank9(const uint16_t *t, uint32_t mask) {
    uint16_t piv[9] = {0}; int rk = 0;
    while (mask) {
        int b = __builtin_ctz(mask); mask &= mask - 1;
        uint16_t r = t[b];
        for (int i = 0; i < 9; i++) if ((r >> i) & 1) {
            if (!piv[i]) { piv[i] = r; rk++; break; }
            r ^= piv[i];
        }
    }
    return rk;
}
static int f2_rank_u32(const uint32_t *rows, int n) {
    uint32_t piv[32] = {0}; int rk = 0;
    for (int i = 0; i < n; i++) {
        uint32_t r = rows[i];
        while (r) {
            int b = __builtin_ctz(r);
            if (!piv[b]) { piv[b] = r; rk++; break; }
            r ^= piv[b];
        }
    }
    return rk;
}
static inline uint32_t close_f2(uint32_t have, const uint32_t *triples, int nt, const uint32_t *edges, int ne) {
    for (;;) {
        uint32_t old = have;
        for (int i = 0; i < nt; i++) { uint32_t m = triples[i]; if (__builtin_popcount(m & have) >= 2) have |= m; }
        for (int i = 0; i < ne; i++) { uint32_t m = edges[i]; if (m & have) have |= m; }
        if (have == old) return have;
    }
}
typedef struct { uint16_t val; uint32_t pairs[64]; int np; } Helper;

static void analyze_leg(const uint16_t raw[R], int want_1h, int *out_z0, int *out_z1, int *out_nt1) {
    uint16_t t[R]; int d = 0; uint8_t seen[512] = {0};
    for (int i = 0; i < R; i++) if (raw[i] && !seen[raw[i]]) { seen[raw[i]] = 1; t[d++] = raw[i]; }
    *out_z0 = 0; *out_z1 = 0; *out_nt1 = 0;
    if (d < 9 || d >= 30) return;
    uint32_t done = (1u << d) - 1;
    uint32_t triples[256]; int nt = 0; uint32_t covered = 0;
    static Helper helpers[512]; int hmap[512]; memset(hmap, -1, sizeof(hmap)); int nh = 0;
    for (int i = 0; i < d; i++) for (int j = 0; j < i; j++) {
        uint16_t v = t[i] ^ t[j]; if (!v) continue;
        uint32_t pm = (1u << i) | (1u << j);
        int k = -1; for (int q = 0; q < d; q++) if (t[q] == v) { k = q; break; }
        if (k >= 0) {
            if (k < i && k < j) { uint32_t tm = pm | (1u << k); triples[nt++] = tm; covered |= tm; }
        } else {
            if (hmap[v] < 0) { hmap[v] = nh; helpers[nh].val = v; helpers[nh].np = 0; nh++; }
            int hi = hmap[v];
            if (helpers[hi].np < 64) helpers[hi].pairs[helpers[hi].np++] = pm;
        }
    }
    int tr_rk = f2_rank_u32(triples, nt);
    uint32_t fixed = done & ~covered; int fc = __builtin_popcount(fixed);
    int z0 = 0;
    if (tr_rk >= d - 9 && fc <= 9) {
        int choose = 9 - fc; int bits[32], nb = 0; uint32_t pool = covered;
        while (pool) { bits[nb++] = 1u << __builtin_ctz(pool); pool &= pool - 1; }
        if (choose == 0) {
            if (close_f2(fixed, triples, nt, NULL, 0) == done && f2_rank9(t, fixed) == 9) z0 = 1;
        } else if (choose <= nb) {
            uint32_t mask = (1u << choose) - 1, lim = 1u << nb;
            while (mask < lim) {
                uint32_t full = fixed, m = mask;
                while (m) { full |= bits[__builtin_ctz(m)]; m &= m - 1; }
                if (close_f2(full, triples, nt, NULL, 0) == done && f2_rank9(t, full) == 9) { z0 = 1; break; }
                uint32_t low = mask & (~mask + 1), nxt = mask + low;
                mask = nxt | (((mask ^ nxt) >> 2) / low);
            }
        }
    }
    *out_z0 = z0;
    if (z0 || !want_1h) return;

    int need_ext = d - 8; uint32_t hbit = 1u << d;
    int viable[512], nv = 0;
    for (int hi = 0; hi < nh; hi++) {
        if (helpers[hi].np < 2 || tr_rk + helpers[hi].np < need_ext) continue;
        uint32_t ext[320]; memcpy(ext, triples, nt * sizeof(uint32_t)); int ne = nt;
        for (int p = 0; p < helpers[hi].np; p++) ext[ne++] = helpers[hi].pairs[p] | hbit;
        if (f2_rank_u32(ext, ne) >= need_ext) viable[nv++] = hi;
    }
    int z1 = 0, nt1 = 0;
    if (nv > 0) {
        static uint32_t states[400000]; int ns = 0;
        static uint32_t sh[1 << 20]; memset(sh, 0, sizeof(sh));
        uint32_t mask = (1u << 9) - 1, lim = 1u << d;
        while (mask < lim) {
            uint32_t cl = close_f2(mask, triples, nt, NULL, 0);
            uint32_t idx = (cl * 2654435761u) >> 12;
            int found = 0;
            while (sh[idx]) {
                if (sh[idx] == cl) { found = 1; break; }
                idx = (idx + 1) & ((1 << 20) - 1);
            }
            if (!found && f2_rank9(t, mask) == 9) {
                sh[idx] = cl;
                if (ns < 400000) states[ns++] = cl;
                else break;
            }
            uint32_t low = mask & (~mask + 1), nxt = mask + low;
            mask = nxt | (((mask ^ nxt) >> 2) / low);
        }
        for (int vi = 0; vi < nv && !z1; vi++) {
            Helper *hp = &helpers[viable[vi]];
            for (int si = 0; si < ns; si++) {
                uint32_t cl = states[si];
                int ok = 0;
                for (int p = 0; p < hp->np; p++) if ((cl & hp->pairs[p]) == hp->pairs[p]) { ok = 1; break; }
                if (ok && close_f2(cl, triples, nt, hp->pairs, hp->np) == done) { z1 = 1; break; }
            }
        }
    }
    for (int hi = 0; hi < nh && !nt1; hi++) {
        Helper *hp = &helpers[hi];
        if (hp->np < 1 || tr_rk + hp->np < need_ext) continue;
        uint32_t ext[320]; memcpy(ext, triples, nt * sizeof(uint32_t)); int ne = nt;
        uint32_t cov_ext = covered;
        for (int p = 0; p < hp->np; p++) { ext[ne++] = hp->pairs[p] | hbit; cov_ext |= hp->pairs[p] | hbit; }
        if (f2_rank_u32(ext, ne) < need_ext) continue;
        uint32_t fixed_e = done & ~cov_ext; int fc_e = __builtin_popcount(fixed_e);
        if (fc_e > 8) continue;
        int choose = 8 - fc_e; uint32_t pool = covered & ~fixed_e;
        int bits[32], nb = 0;
        while (pool) { bits[nb++] = 1u << __builtin_ctz(pool); pool &= pool - 1; }
        if (choose > nb) continue;
        uint16_t ext_t[R + 1]; memcpy(ext_t, t, d * sizeof(uint16_t)); ext_t[d] = hp->val;
        uint32_t lim = 1u << nb, mask = choose ? ((1u << choose) - 1) : 0;
        uint32_t done_ext = done | hbit;
        while (mask < lim) {
            uint32_t full = fixed_e | hbit, m = mask;
            while (m) { full |= bits[__builtin_ctz(m)]; m &= m - 1; }
            if (close_f2(full, ext, ne, NULL, 0) == done_ext && f2_rank9(ext_t, full) == 9) { nt1 = 1; break; }
            if (choose == 0) break;
            uint32_t low = mask & (~mask + 1), nxt = mask + low;
            mask = nxt | (((mask ^ nxt) >> 2) / low);
        }
    }
    *out_z1 = z1; *out_nt1 = nt1;
}

static int verify_729_f2(const Node *n) {
    uint16_t a[R], b[R], c[R];
    for (int t = 0; t < R; t++) {
        a[t] = (uint16_t)((n->t[t] >> 18) & 511);
        b[t] = (uint16_t)((n->t[t] >> 9) & 511);
        c[t] = (uint16_t)(n->t[t] & 511);
    }
    for (int i = 0; i < 9; i++)
        for (int j = 0; j < 9; j++)
            for (int k = 0; k < 9; k++) {
                int p = 0;
                for (int t = 0; t < R; t++) p ^= ((a[t] >> i) & (b[t] >> j) & (c[t] >> k) & 1);
                int rhs = (i % 3 == j / 3 && k == 3 * (i / 3) + j % 3) ? 1 : 0;
                if (p != rhs) return 0;
            }
    return 1;
}

static void screen_one(const char *label, const Node *seed_in, int detail_3072) {
    if (!verify_729_f2(seed_in)) {
        fprintf(stderr, "ERROR: screen_f2 rejected invalid T_{3,3,3} F_2 tensor for label '%s' (expected term-major: a0 b0 c0 ... a22 b22 c22)\n", label);
        return;
    }
    memset(htab, -1, sizeof(htab));
    Node seed = *seed_in;
    sort_node(&seed);
    int qhead = 0, qtail = 0, capped = 0;
    ht_insert(&seed, qtail++);
    uint64_t comp_min_h = hash_node(&seed);

    while (qhead < qtail) {
        Node cur = nodes[qhead++];
        uint16_t leg[3][R];
        for (int t = 0; t < R; t++) {
            leg[0][t] = (uint16_t)((cur.t[t] >> 18) & 511);
            leg[1][t] = (uint16_t)((cur.t[t] >> 9) & 511);
            leg[2][t] = (uint16_t)(cur.t[t] & 511);
        }
        for (int l = 0; l < 3; l++) {
            int a = (l + 1) % 3, b = (l + 2) % 3;
            for (int i = 0; i < R; i++) for (int j = 0; j < R; j++) {
                if (i == j || leg[l][i] != leg[l][j]) continue;
                uint16_t na = leg[a][i] ^ leg[a][j], nb = leg[b][j] ^ leg[b][i];
                if (!na || !nb) continue;
                Node nxt;
                for (int t = 0; t < R; t++) {
                    uint16_t x[3] = {leg[0][t], leg[1][t], leg[2][t]};
                    if (t == i) x[a] = na; if (t == j) x[b] = nb;
                    nxt.t[t] = pack_t(x[0], x[1], x[2]);
                }
                sort_node(&nxt);
                int ins = ht_insert(&nxt, qtail);
                if (ins < 0) { capped = 1; break; }
                if (ins > 0) {
                    qtail++;
                    uint64_t hh = hash_node(&nxt);
                    if (hh < comp_min_h) comp_min_h = hh;
                }
            }
            if (capped) break;
        }
        if (capped) break;
    }

    for (int i = 0; i < n_seen_comps; i++) if (seen_comps[i] == comp_min_h) return;
    if (n_seen_comps < SEEN_CAP) seen_comps[n_seen_comps++] = comp_min_h;

    int min_d = 999, min_fl = 999, min_os_lb = 999;
    int z_best_fl = 0;
    int d60_n = 0, d61_n = 0, d61_z0 = 0, d61_le1[4] = {0};
    int core_lb = 999;

    for (int idx = 0; idx < qtail; idx++) {
        uint16_t leg[3][R]; int dsum = 0; uint64_t masks[3] = {0,0,0};
        for (int l = 0; l < 3; l++) {
            uint8_t seen[512] = {0}; int shift = (2 - l) * 9;
            for (int t = 0; t < R; t++) {
                uint16_t x = (uint16_t)((nodes[idx].t[t] >> shift) & 511); leg[l][t] = x;
                if (!seen[x]) { seen[x] = 1; dsum++; if (r1_bit[x] >= 0) masks[l] |= 1ULL << r1_bit[x]; }
            }
        }
        if (dsum < min_d) min_d = dsum;

        uint8_t eA[28][28], eB[28][28], eC[28][28]; int maxB = 0, maxC = 0;
        for (int u = 0; u < 28; u++) for (int v = 0; v < 28; v++) {
            eA[u][v] = (uint8_t)__builtin_popcountll(masks[0] & pm_UV[u][v]);
            eB[u][v] = (uint8_t)__builtin_popcountll(masks[1] & pm_UV[u][v]);
            eC[u][v] = (uint8_t)__builtin_popcountll(masks[2] & pm_UW[u][v]);
            if (eB[u][v] > maxB) maxB = eB[u][v];
            if (eC[u][v] > maxC) maxC = eC[u][v];
        }
        int8_t remA[28][28], remB[28][28], remC[28][28];
        memset(remA, -1, sizeof(remA)); memset(remB, -1, sizeof(remB)); memset(remC, -1, sizeof(remC));
        int node_min_fl = 999;
        for (int u = 0; u < 28; u++) for (int v = 0; v < 28; v++) {
            int max_possible_e = eA[u][v] + maxB + maxC;
            if (14 + dsum - max_possible_e > node_min_fl && 14 + dsum - max_possible_e > 55) continue;
            for (int w = 0; w < 28; w++) {
                int fl = 14 + dsum - (eA[u][v] + eB[v][w] + eC[u][w]);
                if (fl < node_min_fl) node_min_fl = fl;
                if (fl <= 55) {
                    uint16_t tr0[R], tr1[R], tr2[R];
                    int need_tr = (remA[u][v] < 0) || (remB[v][w] < 0) || (remC[u][w] < 0) || (detail_3072 && fl == 53);
                    if (need_tr) {
                        for (int t = 0; t < R; t++) {
                            tr0[t] = transform_mat(leg[0][t], dual_vecs[u], basis_vecs[v]);
                            tr1[t] = transform_mat(leg[1][t], dual_vecs[v], basis_vecs[w]);
                            tr2[t] = transform_mat(leg[2][t], basis_vecs[u], dual_vecs[w]);
                        }
                    }
                    if (remA[u][v] < 0) remA[u][v] = (int8_t)f2_zero_rem(tr0);
                    if (remB[v][w] < 0) remB[v][w] = (int8_t)f2_zero_rem(tr1);
                    if (remC[u][w] < 0) remC[u][w] = (int8_t)f2_zero_rem(tr2);
                    int zl = (remA[u][v]==0)+(remB[v][w]==0)+(remC[u][w]==0);
                    int lb = fl + (3 - zl);
                    if (lb < min_os_lb) min_os_lb = lb;
                    if (fl < min_fl || (fl == min_fl && zl > z_best_fl)) z_best_fl = zl;
                    if (detail_3072 && fl == 53 && zl >= 1) {
                        int h0 = remA[u][v]==0 ? 0 : f2_std_one_helper(tr0);
                        int h1 = remB[v][w]==0 ? 0 : f2_std_one_helper(tr1);
                        int h2 = remC[u][w]==0 ? 0 : f2_std_one_helper(tr2);
                        printf("DETAIL3072 idx=%d d=%d fl=53 e=[%d,%d,%d] rem=[%d,%d,%d] f2_h=[%d,%d,%d] f2_cost=%d\n",
                               idx, dsum, eA[u][v], eB[v][w], eC[u][w],
                               remA[u][v], remB[v][w], remC[u][w], h0, h1, h2, 53 + h0 + h1 + h2);
                    }
                }
            }
        }
        if (node_min_fl < min_fl) min_fl = node_min_fl;

        if (dsum == 60) {
            d60_n++;
            int z0, z1, nt1, sl = 0;
            for (int l = 0; l < 3; l++) {
                analyze_leg(leg[l], 1, &z0, &z1, &nt1);
                sl += z0 ? 0 : ((z1 || nt1) ? 1 : 2);
            }
            if (47 + sl < core_lb) core_lb = 47 + sl;
        } else if (dsum == 61) {
            d61_n++;
            int z0[3], z1[3], nt1[3], z0c = 0;
            for (int l = 0; l < 3; l++) { analyze_leg(leg[l], detail_3072, &z0[l], &z1[l], &nt1[l]); z0c += z0[l]; }
            if (z0c >= 1) {
                d61_z0++;
                int sl = 0;
                for (int l = 0; l < 3; l++) {
                    if (z0[l]) continue;
                    if (!detail_3072) analyze_leg(leg[l], 1, &z0[l], &z1[l], &nt1[l]);
                    sl += (z1[l] || nt1[l]) ? 1 : 2;
                }
                if (48 + sl < core_lb) core_lb = 48 + sl;
            } else if (detail_3072) {
                int le1 = 0;
                for (int l = 0; l < 3; l++) if (z1[l] || nt1[l]) le1++;
                d61_le1[le1]++;
                if (le1 == 3 && 51 < core_lb) core_lb = 51;
            } else {
                if (51 < core_lb) core_lb = 51;
            }
        } else if (dsum == 62) {
            int z0[3], z1[3], nt1[3], z0c = 0;
            for (int l = 0; l < 3; l++) { analyze_leg(leg[l], 0, &z0[l], &z1[l], &nt1[l]); z0c += z0[l]; }
            int lb = 49 + (3 - z0c); /* exact lower bound */
            if (lb < core_lb) core_lb = lb;
        } else if (dsum == 63) {
            int z0[3], z1[3], nt1[3], z0c = 0;
            for (int l = 0; l < 3; l++) { analyze_leg(leg[l], 0, &z0[l], &z1[l], &nt1[l]); z0c += z0[l]; }
            int lb = 50 + (3 - z0c);
            if (lb < core_lb) core_lb = lb;
        }
    }
    if (core_lb == 999) core_lb = min_d - 13;
    if (min_os_lb == 999) min_os_lb = min_fl + 1;

    printf("{\"label\":\"%s\",\"comp_hash\":\"%016llx\",\"comp_size\":%d,\"capped\":%d,\"min_d_f2\":%d,\"min_std_fl_f2\":%d,\"oneshot_f2_lb\":%d,\"core_f2_lb\":%d,\"d60\":%d,\"d61\":%d,\"d61_z0\":%d,\"d61_le1\":[%d,%d,%d,%d]}\n",
           label, (unsigned long long)comp_min_h, qtail, capped, min_d, min_fl, min_os_lb, core_lb,
           d60_n, d61_n, d61_z0, d61_le1[0], d61_le1[1], d61_le1[2], d61_le1[3]);
}

int main(int argc, char **argv) {
    init_tables();
    if (argc >= 3 && (strcmp(argv[1], "--raw") == 0 || strcmp(argv[1], "--detail3072") == 0)) {
        int det = strcmp(argv[1], "--detail3072") == 0;
        const char *path = det ? argv[2] : argv[3];
        const char *label = det ? "detail3072" : argv[2];
        FILE *f = fopen(path, "r"); if (!f) { perror(path); return 1; }
        Node n;
        for (int i = 0; i < R; i++) {
            unsigned a, b, c;
            if (fscanf(f, "%u %u %u", &a, &b, &c) != 3) return 1;
            n.t[i] = pack_t((uint16_t)a, (uint16_t)b, (uint16_t)c);
        }
        fclose(f);
        screen_one(label, &n, det);
        return 0;
    }
    char label[256];
    while (scanf("%255s", label) == 1) {
        Node n;
        for (int i = 0; i < R; i++) {
            unsigned a, b, c;
            if (scanf("%u %u %u", &a, &b, &c) != 3) return 1;
            n.t[i] = pack_t((uint16_t)a, (uint16_t)b, (uint16_t)c);
        }
        screen_one(label, &n, 0);
    }
    return 0;
}
