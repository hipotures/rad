/*
 * Question 3 Part A: Exact F_2 core lower-bound audit on ALL 64 d_F2=60 nodes of Class 0
 * (and ALL 32 d_F2=60 nodes of Class 1!).
 *
 * Also checks:
 *  - Exact 0-helper F_2 basis (B subset t, rank(B)==9, XOR-closes t).
 *  - Exact 1-helper F_2 basis (B subset t, rank(B)==9, 1 helper h from B-closure XOR-closes t).
 *  - Exact k=1, r=0 non-target F_2 basis (B = (8 of t) U {h}, rank(B)==9, XOR-closes t).
 *  - Saves all 64 d_F2=60 nodes of Class 0 to class0_d60.jsonl for exact Z lifting & audit!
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
        uint32_t k = n->t[i];
        int j = i - 1;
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
    nodes[count] = *n;
    htab[idx] = count;
    return 1;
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
    fclose(f);
    sort_node(&n);
    return n;
}

static int f2_rank9(const uint16_t *t, uint32_t mask) {
    uint16_t piv[9] = {0};
    int rk = 0;
    while (mask) {
        int b = __builtin_ctz(mask);
        mask &= mask - 1;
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
    uint32_t piv[32] = {0};
    int rk = 0;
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

typedef struct {
    uint16_t val;
    uint32_t pairs[64];
    int np;
} Helper;

static int analyze_leg_f2(const uint16_t raw[R], int *out_d, int *out_tr_rk, int *out_fixed, int *out_n_h, int *out_z0, int *out_z1, int *out_nt1) {
    uint16_t t[R];
    int d = 0;
    uint8_t seen[512] = {0};
    for (int i = 0; i < R; i++) {
        if (raw[i] && !seen[raw[i]]) {
            seen[raw[i]] = 1;
            t[d++] = raw[i];
        }
    }
    *out_d = d;
    if (d < 9) return -1;
    uint32_t done = (1u << d) - 1;

    uint32_t triples[256];
    int nt = 0;
    uint32_t covered = 0;
    Helper helpers[512];
    int hmap[512];
    memset(hmap, -1, sizeof(hmap));
    int nh = 0;

    for (int i = 0; i < d; i++) {
        for (int j = 0; j < i; j++) {
            uint16_t v = t[i] ^ t[j];
            if (!v) continue;
            uint32_t pm = (1u << i) | (1u << j);
            int k = -1;
            for (int q = 0; q < d; q++) if (t[q] == v) { k = q; break; }
            if (k >= 0) {
                if (k < i && k < j) {
                    uint32_t tm = pm | (1u << k);
                    triples[nt++] = tm;
                    covered |= tm;
                }
            } else {
                if (hmap[v] < 0) {
                    hmap[v] = nh;
                    helpers[nh].val = v;
                    helpers[nh].np = 0;
                    nh++;
                }
                int hi = hmap[v];
                if (helpers[hi].np < 64) helpers[hi].pairs[helpers[hi].np++] = pm;
            }
        }
    }
    int tr_rk = f2_rank_u32(triples, nt);
    uint32_t fixed = done & ~covered;
    int fc = __builtin_popcount(fixed);
    *out_tr_rk = tr_rk;
    *out_fixed = fc;
    *out_n_h = nh;

    /* Exact 0-helper check (Wait: check rank(B)==9 too!) */
    int z0 = 0;
    if (tr_rk >= d - 9 && fc <= 9) {
        int choose = 9 - fc;
        int bits[32], nb = 0;
        uint32_t pool = covered;
        while (pool) { int b = __builtin_ctz(pool); bits[nb++] = 1u << b; pool &= pool - 1; }
        if (choose == 0) {
            if (close_f2(fixed, triples, nt, NULL, 0) == done && f2_rank9(t, fixed) == 9) z0 = 1;
        } else if (choose <= nb) {
            uint32_t mask = (1u << choose) - 1;
            uint32_t limit = 1u << nb;
            while (mask < limit) {
                uint32_t full = fixed, m = mask;
                while (m) { full |= bits[__builtin_ctz(m)]; m &= m - 1; }
                if (close_f2(full, triples, nt, NULL, 0) == done && f2_rank9(t, full) == 9) { z0 = 1; break; }
                uint32_t low = mask & (~mask + 1);
                uint32_t next = mask + low;
                mask = next | (((mask ^ next) >> 2) / low);
            }
        }
    }
    *out_z0 = z0;

    /* Exact 1-helper (target basis) and k=1,r=0 (non-target basis) check over F_2! */
    int z1 = 0, nt1 = 0;
    if (!z0) {
        /* Filter viable helpers with >= 2 pairs and extended rank >= d - 8 */
        int viable[512], nv = 0;
        int need_ext = d - 8;
        uint32_t hbit = 1u << d;
        for (int hi = 0; hi < nh; hi++) {
            if (helpers[hi].np < 2 || tr_rk + helpers[hi].np < need_ext) continue;
            uint32_t ext[320];
            memcpy(ext, triples, nt * sizeof(uint32_t));
            int ne = nt;
            for (int p = 0; p < helpers[hi].np; p++) ext[ne++] = helpers[hi].pairs[p] | hbit;
            if (f2_rank_u32(ext, ne) >= need_ext) viable[nv++] = hi;
        }
        /* For nt1 (non-target basis B = (8 of t) U {h}):
         * h is FREE in B, so h is NOT required to be built from close(8 of t).
         * Wait: h needs >= 1 pair to unlock something (actually >= 1 edge, and rank of triples + h-edges >= d - 8!).
         * Enumerate all viable h first with target basis (for z1) and with 8-of-t basis (for nt1). */
        if (nv > 0) {
            /* Build states map (dedup closed masks) - fast linear scan for C(20,9) or simple bitmask */
            uint32_t lim = 1u << d;
            uint32_t mask = (1u << 9) - 1;
            /* Collect unique full-rank closures? Even simpler: just check all viable h on each unique closure! */
            static uint32_t states[200000];
            int ns = 0;
            /* Use small hash set for dedup */
            static uint32_t sh[1 << 18];
            memset(sh, 0, sizeof(sh));
            while (mask < lim) {
                uint32_t cl = close_f2(mask, triples, nt, NULL, 0);
                uint32_t idx = (cl * 2654435761u) >> 14;
                int found = 0;
                while (sh[idx]) {
                    if (sh[idx] == cl) { found = 1; break; }
                    idx = (idx + 1) & ((1 << 18) - 1);
                }
                if (!found && f2_rank9(t, mask) == 9) {
                    sh[idx] = cl;
                    if (ns < 200000) states[ns++] = cl;
                }
                uint32_t low = mask & (~mask + 1);
                uint32_t next = mask + low;
                mask = next | (((mask ^ next) >> 2) / low);
            }
            for (int vi = 0; vi < nv && !z1; vi++) {
                Helper *hp = &helpers[viable[vi]];
                for (int si = 0; si < ns; si++) {
                    uint32_t cl = states[si];
                    int can_build = 0;
                    for (int p = 0; p < hp->np; p++) {
                        if ((cl & hp->pairs[p]) == hp->pairs[p]) { can_build = 1; break; }
                    }
                    if (can_build && close_f2(cl, triples, nt, hp->pairs, hp->np) == done) {
                        z1 = 1;
                        break;
                    }
                }
            }
        }
        /* Check k=1, r=0 non-target basis B = (8 of t) U {h}:
         * In ext = t U {h}, h is a MANDATORY basis element! Check if 8 of t + h closes ext! */
        uint32_t nt_hbit = 1u << d;
        for (int hi = 0; hi < nh && !nt1; hi++) {
            Helper *hp = &helpers[hi];
            if (hp->np < 1) continue;
            uint32_t ext[320];
            memcpy(ext, triples, nt * sizeof(uint32_t));
            int ne = nt;
            uint32_t cov_ext = covered;
            for (int p = 0; p < hp->np; p++) {
                ext[ne++] = hp->pairs[p] | nt_hbit;
                cov_ext |= hp->pairs[p] | nt_hbit;
            }
            if (f2_rank_u32(ext, ne) < d - 8) continue;
            uint32_t fixed_e = done & ~cov_ext; /* must be in the 8 of t */
            int fc_e = __builtin_popcount(fixed_e);
            if (fc_e > 8) continue;
            int choose = 8 - fc_e;
            uint32_t pool = covered & ~fixed_e;
            int bits[32], nb = 0;
            while (pool) { int b = __builtin_ctz(pool); bits[nb++] = 1u << b; pool &= pool - 1; }
            if (choose > nb) continue;
            uint16_t ext_t[R + 1];
            memcpy(ext_t, t, d * sizeof(uint16_t));
            ext_t[d] = hp->val;
            uint32_t lim = 1u << nb;
            uint32_t mask = choose ? ((1u << choose) - 1) : 0;
            uint32_t done_ext = done | nt_hbit;
            while (mask < lim) {
                uint32_t full = fixed_e | nt_hbit, m = mask;
                while (m) { full |= bits[__builtin_ctz(m)]; m &= m - 1; }
                if (close_f2(full, ext, ne, NULL, 0) == done_ext && f2_rank9(ext_t, full) == 9) {
                    nt1 = 1;
                    break;
                }
                if (choose == 0) break;
                uint32_t low = mask & (~mask + 1);
                uint32_t next = mask + low;
                mask = next | (((mask ^ next) >> 2) / low);
            }
        }
    }
    *out_z1 = z1;
    *out_nt1 = nt1;
    return 0;
}

static void run_class(const char *label, const char *seed_path, const char *save_path) {
    memset(htab, -1, sizeof(htab));
    Node seed = load_seed(seed_path);
    int qhead = 0, qtail = 0;
    ht_insert(&seed, qtail++);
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
            for (int i = 0; i < R; i++) {
                for (int j = 0; j < R; j++) {
                    if (i == j || leg[l][i] != leg[l][j]) continue;
                    uint16_t na = leg[a][i] ^ leg[a][j];
                    uint16_t nb = leg[b][j] ^ leg[b][i];
                    if (na == 0 || nb == 0) continue;
                    Node nxt;
                    for (int t = 0; t < R; t++) {
                        uint16_t x[3] = {leg[0][t], leg[1][t], leg[2][t]};
                        if (t == i) x[a] = na;
                        if (t == j) x[b] = nb;
                        nxt.t[t] = pack_t(x[0], x[1], x[2]);
                    }
                    sort_node(&nxt);
                    if (ht_insert(&nxt, qtail)) qtail++;
                }
            }
        }
    }

    FILE *sf = save_path ? fopen(save_path, "w") : NULL;
    int n_d60 = 0;
    int prof_hist[4] = {0}; /* 0=z0, 1=z1, 2=nt1_only, 3=>=2 */
    int node_lb_hist[60] = {0};
    int nt_better = 0;

    printf("=== %s (size=%d) ===\n", label, qtail);
    for (int idx = 0; idx < qtail; idx++) {
        uint16_t leg[3][R];
        int dsum = 0;
        for (int l = 0; l < 3; l++) {
            uint8_t seen[512] = {0};
            int shift = (2 - l) * 9;
            for (int t = 0; t < R; t++) {
                uint16_t x = (uint16_t)((nodes[idx].t[t] >> shift) & 511);
                leg[l][t] = x;
                if (!seen[x]) { seen[x] = 1; dsum++; }
            }
        }
        if (dsum != 60) continue;
        n_d60++;
        int d[3], rk[3], fc[3], nh[3], z0[3], z1[3], nt1[3];
        int sl_t[3], sl_nt[3];
        for (int l = 0; l < 3; l++) {
            analyze_leg_f2(leg[l], &d[l], &rk[l], &fc[l], &nh[l], &z0[l], &z1[l], &nt1[l]);
            if (z0[l]) { sl_t[l] = 0; sl_nt[l] = 0; prof_hist[0]++; }
            else if (z1[l]) { sl_t[l] = 1; sl_nt[l] = 1; prof_hist[1]++; }
            else if (nt1[l]) { sl_t[l] = 2; sl_nt[l] = 1; prof_hist[2]++; nt_better++; }
            else { sl_t[l] = 2; sl_nt[l] = 2; prof_hist[3]++; }
        }
        int lb_t = 47 + sl_t[0] + sl_t[1] + sl_t[2];
        int lb_nt = 47 + sl_nt[0] + sl_nt[1] + sl_nt[2];
        node_lb_hist[lb_nt]++;
        if (n_d60 <= 12 || lb_nt <= 50) {
            printf("  d60#%2d d=[%d,%d,%d] z0=[%d,%d,%d] z1=[%d,%d,%d] nt1=[%d,%d,%d] rk=[%d,%d,%d] fc=[%d,%d,%d] lb_t>=%d lb_nt>=%d\n",
                   n_d60, d[0], d[1], d[2], z0[0], z0[1], z0[2], z1[0], z1[1], z1[2], nt1[0], nt1[1], nt1[2],
                   rk[0], rk[1], rk[2], fc[0], fc[1], fc[2], lb_t, lb_nt);
        }
        if (sf) {
            fprintf(sf, "{\"d\":[%d,%d,%d],\"z0\":[%d,%d,%d],\"z1\":[%d,%d,%d],\"nt1\":[%d,%d,%d],\"f2\":[[",
                    d[0], d[1], d[2], z0[0], z0[1], z0[2], z1[0], z1[1], z1[2], nt1[0], nt1[1], nt1[2]);
            for (int l = 0; l < 3; l++) {
                if (l) fprintf(sf, "],[");
                for (int t = 0; t < R; t++) {
                    if (t) fprintf(sf, ",");
                    fprintf(sf, "%u", leg[l][t]);
                }
            }
            fprintf(sf, "]]}\n");
        }
    }
    if (sf) fclose(sf);
    printf("  n_d60 = %d\n", n_d60);
    printf("  leg cost slack hist: z0=%d, z1=%d, nt1_ONLY=%d, >=2=%d\n",
           prof_hist[0], prof_hist[1], prof_hist[2], prof_hist[3]);
    printf("  node core_f2 LB (incl. nt1) hist: ");
    for (int i = 0; i < 60; i++) if (node_lb_hist[i]) printf("%d:%d ", i, node_lb_hist[i]);
    printf("\n  nt1 strictly beat z1 on %d legs!\n\n", nt_better);
}

int main(void) {
    run_class("Class 0 (flat)", "work/swarm-oneshot54/seed_class0.txt", "work/swarm-oneshot54/class0_d60.jsonl");
    run_class("Class 1 (19,20,21)", "work/swarm-oneshot54/seed_class1.txt", "work/swarm-oneshot54/class1_d60.jsonl");
    return 0;
}
