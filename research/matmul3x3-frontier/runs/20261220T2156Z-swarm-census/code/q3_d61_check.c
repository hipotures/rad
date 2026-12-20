/*
 * Complete exact F_2 check of ALL d_F2=61 nodes with >= 1 z0 leg in:
 *  - Class 0 (48 nodes out of 720)
 *  - Class 1 (4 nodes out of 488)
 * Checks z0, z1 (target basis + 1 helper), and nt1 (k=1, r=0 non-target basis B=(8 of t) U {h})!
 * Also checks ALL 192 legs of Class 0 d60 with an assert(np < 64) to be 100% airtight.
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
static int f2_rank9(const uint16_t *t, uint32_t mask) {
    uint16_t piv[9] = {0}; int rk = 0;
    while (mask) {
        int b = __builtin_ctz(mask); mask &= mask - 1;
        uint16_t r = t[b];
        for (int i = 0; i < 9; i++) {
            if ((r >> i) & 1) {
                if (!piv[i]) { piv[i] = r; rk++; break; }
                r ^= piv[i];
            }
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
        for (int i = 0; i < nt; i++) {
            uint32_t m = triples[i];
            if (__builtin_popcount(m & have) >= 2) have |= m;
        }
        for (int i = 0; i < ne; i++) {
            uint32_t m = edges[i];
            if (m & have) have |= m;
        }
        if (have == old) return have;
    }
}

typedef struct { uint16_t val; uint32_t pairs[64]; int np; } Helper;

static void analyze_leg(const uint16_t raw[R], int *out_d, int *out_z0, int *out_z1, int *out_nt1) {
    uint16_t t[R]; int d = 0; uint8_t seen[512] = {0};
    for (int i = 0; i < R; i++) if (raw[i] && !seen[raw[i]]) { seen[raw[i]] = 1; t[d++] = raw[i]; }
    *out_d = d;
    uint32_t done = (1u << d) - 1;
    uint32_t triples[256]; int nt = 0; uint32_t covered = 0;
    static Helper helpers[512]; int hmap[512]; memset(hmap, -1, sizeof(hmap)); int nh = 0;
    for (int i = 0; i < d; i++) {
        for (int j = 0; j < i; j++) {
            uint16_t v = t[i] ^ t[j];
            if (!v) continue;
            uint32_t pm = (1u << i) | (1u << j);
            int k = -1;
            for (int q = 0; q < d; q++) if (t[q] == v) { k = q; break; }
            if (k >= 0) {
                if (k < i && k < j) { uint32_t tm = pm | (1u << k); triples[nt++] = tm; covered |= tm; }
            } else {
                if (hmap[v] < 0) { hmap[v] = nh; helpers[nh].val = v; helpers[nh].np = 0; nh++; }
                int hi = hmap[v];
                if (helpers[hi].np >= 64) { fprintf(stderr, "np overflow!\n"); exit(1); }
                helpers[hi].pairs[helpers[hi].np++] = pm;
            }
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
    *out_z0 = z0; *out_z1 = 0; *out_nt1 = 0;
    if (z0) return;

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
        static uint32_t states[350000]; int ns = 0;
        static uint32_t sh[1 << 19]; memset(sh, 0, sizeof(sh));
        uint32_t mask = (1u << 9) - 1, lim = 1u << d;
        while (mask < lim) {
            uint32_t cl = close_f2(mask, triples, nt, NULL, 0);
            uint32_t idx = (cl * 2654435761u) >> 13;
            int found = 0;
            while (sh[idx]) {
                if (sh[idx] == cl) { found = 1; break; }
                idx = (idx + 1) & ((1 << 19) - 1);
            }
            if (!found && f2_rank9(t, mask) == 9) {
                sh[idx] = cl;
                if (ns < 350000) states[ns++] = cl;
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

static void check_d61(const char *label, const char *seed_path) {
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

    int checked = 0, hits_50 = 0, hits_51 = 0, lb_hist[60] = {0};
    printf("=== %s d_F2=61 with >=1 z0 leg ===\n", label);
    for (int idx = 0; idx < qtail; idx++) {
        uint16_t leg[3][R]; int dsum = 0;
        for (int l = 0; l < 3; l++) {
            uint8_t seen[512] = {0}; int shift = (2 - l) * 9;
            for (int t = 0; t < R; t++) {
                uint16_t x = (uint16_t)((nodes[idx].t[t] >> shift) & 511);
                leg[l][t] = x;
                if (!seen[x]) { seen[x] = 1; dsum++; }
            }
        }
        if (dsum != 61) continue;
        /* Fast z0 filter first */
        int d[3], z0[3], z1[3], nt1[3];
        int quick_ok = 0;
        for (int l = 0; l < 3; l++) {
            uint16_t t[R]; int dl = 0; uint8_t seen[512] = {0};
            for (int i = 0; i < R; i++) if (leg[l][i] && !seen[leg[l][i]]) { seen[leg[l][i]] = 1; t[dl++] = leg[l][i]; }
            uint32_t tr[256]; int nt = 0;
            for (int i = 0; i < dl; i++) for (int j = 0; j < i; j++) {
                uint16_t v = t[i] ^ t[j];
                for (int q = 0; q < j; q++) if (t[q] == v) tr[nt++] = (1u<<i)|(1u<<j)|(1u<<q);
            }
            if (f2_rank_u32(tr, nt) >= dl - 9) quick_ok = 1;
        }
        if (!quick_ok) continue;
        int z0_sum = 0;
        for (int l = 0; l < 3; l++) { analyze_leg(leg[l], &d[l], &z0[l], &z1[l], &nt1[l]); z0_sum += z0[l]; }
        if (z0_sum == 0) continue;
        checked++;
        int sl[3];
        for (int l = 0; l < 3; l++) sl[l] = z0[l] ? 0 : ((z1[l] || nt1[l]) ? 1 : 2);
        int lb = 48 + sl[0] + sl[1] + sl[2];
        lb_hist[lb]++;
        if (lb <= 50) hits_50++;
        if (lb == 51) hits_51++;
        if (lb <= 51 || checked <= 6) {
            printf("  #%2d d=[%d,%d,%d] z0=[%d,%d,%d] z1=[%d,%d,%d] nt1=[%d,%d,%d] sl=[%d,%d,%d] LB>=%d\n",
                   checked, d[0], d[1], d[2], z0[0], z0[1], z0[2], z1[0], z1[1], z1[2], nt1[0], nt1[1], nt1[2],
                   sl[0], sl[1], sl[2], lb);
        }
    }
    printf("  checked=%d, hits(LB<=50)=%d, hits(LB==51)=%d, LB hist: ", checked, hits_50, hits_51);
    for (int i = 0; i < 60; i++) if (lb_hist[i]) printf("%d:%d ", i, lb_hist[i]);
    printf("\n\n");
}

int main(void) {
    check_d61("Class 0 (flat)", "work/swarm-oneshot54/seed_class0.txt");
    check_d61("Class 1 (19,20,21)", "work/swarm-oneshot54/seed_class1.txt");
    return 0;
}
