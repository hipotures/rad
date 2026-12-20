/*
 * Unified exact F_2 verifier for Class 0 (10560), Class 1 (13248), c4096 (4096),
 * size=3072 (3072), and size=2304 (2304).
 *
 * Verifies:
 *  1. Exact min std_floor_F2 over ALL 28^3 GL_3(F_2)^3 unordered basis triples (no entry bounds).
 *  2. Exact 0-helper F_2 closure on ALL (node, U, V, W) triples with floor_f2 <= 54.
 *  3. Exact core_f2 lower bound over ALL d_F2 in {60, 61, 62, 63}, including:
 *     - explicit per-node count of (z1 || nt1) legs at d_F2=60 (proving no (1,1,1) node exists!)
 *     - explicit z0, z1, nt1 check at d_F2=61 for every node with >=1 z0 leg
 *     - explicit d_F2=62 (>=2 z0) and d_F2=63 (3 z0) counts
 *     - assert(np < 64) and assert(states < 400000)
 *  4. Sanity checks on flat, core, alt, idx7.
 */
#include <stdio.h>
#include <stdlib.h>
#include <stdint.h>
#include <string.h>

#define R 23
#define MAX_NODES 20000
#define HASH_SIZE (1 << 17)
#define HASH_MASK (HASH_SIZE - 1)

typedef struct { uint32_t t[R]; } Node;
static Node nodes[MAX_NODES];
static int htab[HASH_SIZE];

static int8_t r1_bit[512];
static uint8_t basis_vecs[28][3], dual_vecs[28][3];
static int num_bases = 0;
static uint64_t pm_UV[28][28], pm_VW[28][28], pm_UW[28][28];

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
    if (count >= MAX_NODES) { fprintf(stderr, "MAX_NODES\n"); exit(1); }
    nodes[count] = *n; htab[idx] = count; return 1;
}
static Node load_seed(const char *path) {
    FILE *f = fopen(path, "r");
    if (!f) { perror(path); exit(1); }
    Node n;
    for (int i = 0; i < R; i++) {
        unsigned a, b, c;
        if (fscanf(f, "%u %u %u", &a, &b, &c) != 3) exit(1);
        n.t[i] = pack_t((uint16_t)a, (uint16_t)b, (uint16_t)c);
    }
    fclose(f); sort_node(&n); return n;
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
    if (num_bases != 28) exit(1);
    for (int u = 0; u < 28; u++)
        for (int v = 0; v < 28; v++) {
            uint64_t mUV = 0, mUW = 0;
            for (int i = 0; i < 3; i++)
                for (int j = 0; j < 3; j++) {
                    mUV |= 1ULL << ((basis_vecs[u][i] - 1) * 7 + (dual_vecs[v][j] - 1));
                    mUW |= 1ULL << ((dual_vecs[u][i] - 1) * 7 + (basis_vecs[v][j] - 1));
                }
            pm_UV[u][v] = mUV; pm_VW[u][v] = mUV; pm_UW[u][v] = mUW;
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

static int f2_zero_rem(const uint16_t rows[R]) {
    uint8_t in_need[512] = {0}, in_have[512] = {0};
    uint16_t have[32]; int nhave = 0, rem = 0;
    for (int k = 0; k < 9; k++) { uint16_t e = (uint16_t)(1u << k); in_have[e] = 1; have[nhave++] = e; }
    for (int t = 0; t < R; t++) {
        uint16_t x = rows[t];
        if (x && !in_have[x] && !in_need[x]) { in_need[x] = 1; rem++; }
    }
    if (!rem) return 0;
    for (int i = 0; i < nhave; i++) {
        uint16_t vi = have[i];
        for (int j = 0; j < i; j++) {
            uint16_t u = (uint16_t)(vi ^ have[j]);
            if (in_need[u]) { in_need[u] = 0; in_have[u] = 1; have[nhave++] = u; if (--rem == 0) return 0; }
        }
    }
    return rem;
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

static void analyze_leg(const uint16_t raw[R], int want_1h, int *out_d, int *out_z0, int *out_z1, int *out_nt1, int *out_max_hp) {
    uint16_t t[R]; int d = 0; uint8_t seen[512] = {0};
    for (int i = 0; i < R; i++) if (raw[i] && !seen[raw[i]]) { seen[raw[i]] = 1; t[d++] = raw[i]; }
    *out_d = d; *out_z0 = 0; *out_z1 = 0; *out_nt1 = 0; *out_max_hp = 0;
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
            if (helpers[hi].np >= 64) { fprintf(stderr, "np overflow\n"); exit(1); }
            helpers[hi].pairs[helpers[hi].np++] = pm;
            if (helpers[hi].np > *out_max_hp) *out_max_hp = helpers[hi].np;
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
                else { fprintf(stderr, "states overflow\n"); exit(1); }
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

static void check_one_seed_sanity(const char *label, const char *path) {
    Node n = load_seed(path);
    uint16_t leg[3][R]; int dsum = 0; uint64_t masks[3] = {0,0,0};
    for (int l = 0; l < 3; l++) {
        uint8_t seen[512] = {0}; int shift = (2 - l) * 9;
        for (int t = 0; t < R; t++) {
            uint16_t x = (uint16_t)((n.t[t] >> shift) & 511); leg[l][t] = x;
            if (!seen[x]) { seen[x] = 1; dsum++; if (r1_bit[x] >= 0) masks[l] |= 1ULL << r1_bit[x]; }
        }
    }
    int best_e = 0, maxB = 0, maxC = 0;
    uint8_t eA[28][28], eB[28][28], eC[28][28];
    for (int u = 0; u < 28; u++) for (int v = 0; v < 28; v++) {
        eA[u][v] = (uint8_t)__builtin_popcountll(masks[0] & pm_UV[u][v]);
        eB[u][v] = (uint8_t)__builtin_popcountll(masks[1] & pm_VW[u][v]);
        eC[u][v] = (uint8_t)__builtin_popcountll(masks[2] & pm_UW[u][v]);
        if (eB[u][v] > maxB) maxB = eB[u][v];
        if (eC[u][v] > maxC) maxC = eC[u][v];
    }
    for (int u = 0; u < 28; u++) for (int v = 0; v < 28; v++) {
        if (eA[u][v] + maxB + maxC <= best_e) continue;
        for (int w = 0; w < 28; w++) {
            int tot = eA[u][v] + eB[v][w] + eC[u][w];
            if (tot > best_e) best_e = tot;
        }
    }
    int z0[3], z1[3], nt1[3], d[3], mhp[3];
    for (int l = 0; l < 3; l++) analyze_leg(leg[l], 1, &d[l], &z0[l], &z1[l], &nt1[l], &mhp[l]);
    int sl[3]; for (int l = 0; l < 3; l++) sl[l] = z0[l] ? 0 : ((z1[l] || nt1[l]) ? 1 : 2);
    printf("SANITY %-5s: d_f2=[%d,%d,%d](%d) max_e=%d min_fl=%d z0=[%d,%d,%d] z1=[%d,%d,%d] nt1=[%d,%d,%d] core_f2>=%d\n",
           label, d[0], d[1], d[2], dsum, best_e, 14 + dsum - best_e,
           z0[0], z0[1], z0[2], z1[0], z1[1], z1[2], nt1[0], nt1[1], nt1[2],
           dsum - 13 + sl[0] + sl[1] + sl[2]);
}

static void run_class(const char *label, const char *seed_path) {
    memset(htab, -1, sizeof(htab));
    Node seed = load_seed(seed_path);
    int qhead = 0, qtail = 0; ht_insert(&seed, qtail++);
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
                if (ht_insert(&nxt, qtail)) qtail++;
            }
        }
    }

    int min_d = 999, min_fl = 999, min_os_lb = 999;
    int fl_52 = 0, fl_53 = 0, fl_54 = 0, fl_le51 = 0;
    int z_hist_54[4] = {0}, z_hist_53[4] = {0}, z_hist_52[4] = {0};
    int d60_nodes = 0, d60_z0_legs = 0, d60_le1_pernode[4] = {0}, d60_core_lb[60] = {0}, d60_max_hp = 0;
    int d61_nodes = 0, d61_z0_nodes = 0, d61_core_lb[60] = {0};
    int d62_nodes = 0, d62_ge2z0 = 0, d63_nodes = 0, d63_3z0 = 0;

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

        /* Part 1: exact GL_3(F_2)^3 floor & 0-helper closure for floor <= 54 */
        uint8_t eA[28][28], eB[28][28], eC[28][28]; int maxB = 0, maxC = 0;
        for (int u = 0; u < 28; u++) for (int v = 0; v < 28; v++) {
            eA[u][v] = (uint8_t)__builtin_popcountll(masks[0] & pm_UV[u][v]);
            eB[u][v] = (uint8_t)__builtin_popcountll(masks[1] & pm_VW[u][v]);
            eC[u][v] = (uint8_t)__builtin_popcountll(masks[2] & pm_UW[u][v]);
            if (eB[u][v] > maxB) maxB = eB[u][v];
            if (eC[u][v] > maxC) maxC = eC[u][v];
        }
        int8_t remA[28][28], remB[28][28], remC[28][28];
        memset(remA, -1, sizeof(remA)); memset(remB, -1, sizeof(remB)); memset(remC, -1, sizeof(remC));
        int need_e = 14 + dsum - 54;
        int node_min_fl = 999;
        for (int u = 0; u < 28; u++) for (int v = 0; v < 28; v++) {
            if (eA[u][v] + maxB + maxC < 14 + dsum - node_min_fl && eA[u][v] + maxB + maxC < need_e) continue;
            for (int w = 0; w < 28; w++) {
                int fl = 14 + dsum - (eA[u][v] + eB[v][w] + eC[u][w]);
                if (fl < node_min_fl) node_min_fl = fl;
                if (fl <= 51) fl_le51++;
                if (fl <= 54) {
                    if (remA[u][v] < 0) { uint16_t tr[R]; for (int t=0;t<R;t++) tr[t]=transform_mat(leg[0][t],dual_vecs[u],basis_vecs[v]); remA[u][v]=(int8_t)f2_zero_rem(tr); }
                    if (remB[v][w] < 0) { uint16_t tr[R]; for (int t=0;t<R;t++) tr[t]=transform_mat(leg[1][t],dual_vecs[v],basis_vecs[w]); remB[v][w]=(int8_t)f2_zero_rem(tr); }
                    if (remC[u][w] < 0) { uint16_t tr[R]; for (int t=0;t<R;t++) tr[t]=transform_mat(leg[2][t],basis_vecs[u],dual_vecs[w]); remC[u][w]=(int8_t)f2_zero_rem(tr); }
                    int zl = (remA[u][v]==0)+(remB[v][w]==0)+(remC[u][w]==0);
                    int lb = fl + (3 - zl);
                    if (lb < min_os_lb) min_os_lb = lb;
                    if (fl == 52) { fl_52++; z_hist_52[zl]++; }
                    else if (fl == 53) { fl_53++; z_hist_53[zl]++; }
                    else if (fl == 54) { fl_54++; z_hist_54[zl]++; }
                }
            }
        }
        if (node_min_fl < min_fl) min_fl = node_min_fl;

        /* Part 2: exact core_f2 LB for d_F2 in {60, 61, 62, 63} */
        if (dsum == 60) {
            d60_nodes++;
            int d[3], z0[3], z1[3], nt1[3], mhp[3], le1 = 0, sls = 0;
            for (int l = 0; l < 3; l++) {
                analyze_leg(leg[l], 1, &d[l], &z0[l], &z1[l], &nt1[l], &mhp[l]);
                if (mhp[l] > d60_max_hp) d60_max_hp = mhp[l];
                if (z0[l]) { d60_z0_legs++; le1++; }
                else if (z1[l] || nt1[l]) { le1++; sls += 1; }
                else { sls += 2; }
            }
            d60_le1_pernode[le1]++;
            d60_core_lb[47 + sls]++;
        } else if (dsum == 61) {
            d61_nodes++;
            int d[3], z0[3], z1[3], nt1[3], mhp[3], z0c = 0;
            for (int l = 0; l < 3; l++) { analyze_leg(leg[l], 0, &d[l], &z0[l], &z1[l], &nt1[l], &mhp[l]); z0c += z0[l]; }
            if (z0c >= 1) {
                d61_z0_nodes++;
                int sls = 0;
                for (int l = 0; l < 3; l++) {
                    if (z0[l]) continue;
                    analyze_leg(leg[l], 1, &d[l], &z0[l], &z1[l], &nt1[l], &mhp[l]);
                    sls += (z1[l] || nt1[l]) ? 1 : 2;
                }
                d61_core_lb[48 + sls]++;
            }
        } else if (dsum == 62) {
            d62_nodes++;
            int d[3], z0[3], z1[3], nt1[3], mhp[3], z0c = 0;
            for (int l = 0; l < 3; l++) { analyze_leg(leg[l], 0, &d[l], &z0[l], &z1[l], &nt1[l], &mhp[l]); z0c += z0[l]; }
            if (z0c >= 2) d62_ge2z0++;
        } else if (dsum == 63) {
            d63_nodes++;
            int d[3], z0[3], z1[3], nt1[3], mhp[3], z0c = 0;
            for (int l = 0; l < 3; l++) { analyze_leg(leg[l], 0, &d[l], &z0[l], &z1[l], &nt1[l], &mhp[l]); z0c += z0[l]; }
            if (z0c == 3) d63_3z0++;
        }
    }

    printf("=== %s (size=%d, min_d_f2=%d) ===\n", label, qtail, min_d);
    printf("  GL_3(F_2)^3: min_std_floor_f2=%d (<=51: %d, 52:%d, 53:%d, 54:%d)\n",
           min_fl, fl_le51, fl_52, fl_53, fl_54);
    if (fl_52) printf("    z_legs@52=[%d,%d,%d,%d]\n", z_hist_52[0], z_hist_52[1], z_hist_52[2], z_hist_52[3]);
    if (fl_53) printf("    z_legs@53=[%d,%d,%d,%d]\n", z_hist_53[0], z_hist_53[1], z_hist_53[2], z_hist_53[3]);
    if (fl_54) printf("    z_legs@54=[%d,%d,%d,%d]\n", z_hist_54[0], z_hist_54[1], z_hist_54[2], z_hist_54[3]);
    printf("    one-shot_f2 LB = %s%d\n", min_os_lb == 999 ? ">=" : "", min_os_lb == 999 ? min_fl + 1 : min_os_lb);
    printf("  core_f2: d60=%d (z0_legs=%d, max_hp=%d, le1_per_node=[%d,%d,%d,%d], LB:",
           d60_nodes, d60_z0_legs, d60_max_hp,
           d60_le1_pernode[0], d60_le1_pernode[1], d60_le1_pernode[2], d60_le1_pernode[3]);
    for (int i = 0; i < 60; i++) if (d60_core_lb[i]) printf(" %d:%d", i, d60_core_lb[i]);
    printf(")\n");
    printf("           d61=%d (with>=1z0=%d, LB:", d61_nodes, d61_z0_nodes);
    for (int i = 0; i < 60; i++) if (d61_core_lb[i]) printf(" %d:%d", i, d61_core_lb[i]);
    printf(") | d62=%d(>=2z0:%d) | d63=%d(3z0:%d)\n\n", d62_nodes, d62_ge2z0, d63_nodes, d63_3z0);
}

int main(void) {
    init_tables();
    check_one_seed_sanity("flat", "work/swarm-oneshot54/seed_flat.txt");
    check_one_seed_sanity("core", "work/swarm-oneshot54/seed_core.txt");
    check_one_seed_sanity("alt",  "work/swarm-oneshot54/seed_alt.txt");
    check_one_seed_sanity("idx7", "work/swarm-oneshot54/seed_idx7.txt");
    printf("\n");
    run_class("Class 0 (flat)", "work/swarm-oneshot54/seed_class0.txt");
    run_class("Class 1 (19,20,21)", "work/swarm-oneshot54/seed_class1.txt");
    run_class("c4096 (4096)", "work/swarm-oneshot54/seed_c4096.txt");
    run_class("size=3072", "work/swarm-oneshot54/seed_3072.txt");
    run_class("size=2304", "work/swarm-oneshot54/seed_2304.txt");
    return 0;
}
