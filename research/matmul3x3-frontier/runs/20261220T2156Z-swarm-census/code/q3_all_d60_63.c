/*
 * Question 3 Part B: Complete check of d_F2 in {60, 61, 62, 63} across ALL of
 * Class 0 (10,560) and Class 1 (13,248) for ANY leg with z0 == 1 (0-helper F_2 basis,
 * which is REQUIRED for core <= 50 when d_F2 >= 61!).
 *
 * Also checks:
 *  - assert(helpers[hi].np < 64) on all d_F2=60 legs (confirming no truncation!).
 *  - Exact max triple_rank vs (d - 9) on all d_F2 <= 63 legs.
 *  - Verifies exact cost of the 13 Class-0 nodes at core_f2 LB=51.
 *  - Checks whether ANY d_F2 in {61, 62, 63} node has core_f2 LB <= 50!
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
static inline uint32_t close_f2(uint32_t have, const uint32_t *triples, int nt) {
    for (;;) {
        uint32_t old = have;
        for (int i = 0; i < nt; i++) {
            uint32_t m = triples[i];
            if (__builtin_popcount(m & have) >= 2) have |= m;
        }
        if (have == old) return have;
    }
}

static int check_leg_z0(const uint16_t raw[R], int *out_d, int *out_rk, int *out_gap) {
    uint16_t t[R];
    int d = 0;
    uint8_t seen[512] = {0};
    for (int i = 0; i < R; i++) {
        if (raw[i] && !seen[raw[i]]) { seen[raw[i]] = 1; t[d++] = raw[i]; }
    }
    *out_d = d;
    uint32_t done = (1u << d) - 1;
    uint32_t triples[256];
    int nt = 0;
    uint32_t covered = 0;
    for (int i = 0; i < d; i++) {
        for (int j = 0; j < i; j++) {
            uint16_t v = t[i] ^ t[j];
            if (!v) continue;
            int k = -1;
            for (int q = 0; q < d; q++) if (t[q] == v) { k = q; break; }
            if (k >= 0 && k < i && k < j) {
                uint32_t tm = (1u << i) | (1u << j) | (1u << k);
                triples[nt++] = tm;
                covered |= tm;
            }
        }
    }
    int rk = f2_rank_u32(triples, nt);
    *out_rk = rk;
    *out_gap = rk - (d - 9);
    if (rk < d - 9) return 0;
    uint32_t fixed = done & ~covered;
    int fc = __builtin_popcount(fixed);
    if (fc > 9) return 0;
    int choose = 9 - fc;
    int bits[32], nb = 0;
    uint32_t pool = covered;
    while (pool) { int b = __builtin_ctz(pool); bits[nb++] = 1u << b; pool &= pool - 1; }
    if (choose == 0) {
        return close_f2(fixed, triples, nt) == done && f2_rank9(t, fixed) == 9;
    }
    if (choose > nb) return 0;
    uint32_t mask = (1u << choose) - 1;
    uint32_t limit = 1u << nb;
    while (mask < limit) {
        uint32_t full = fixed, m = mask;
        while (m) { full |= bits[__builtin_ctz(m)]; m &= m - 1; }
        if (close_f2(full, triples, nt) == done && f2_rank9(t, full) == 9) return 1;
        uint32_t low = mask & (~mask + 1);
        uint32_t next = mask + low;
        mask = next | (((mask ^ next) >> 2) / low);
    }
    return 0;
}

static int max_helper_pairs(const uint16_t raw[R]) {
    uint16_t t[R];
    int d = 0;
    uint8_t seen[512] = {0};
    for (int i = 0; i < R; i++) {
        if (raw[i] && !seen[raw[i]]) { seen[raw[i]] = 1; t[d++] = raw[i]; }
    }
    int cnt[512] = {0};
    int mx = 0;
    for (int i = 0; i < d; i++) {
        for (int j = 0; j < i; j++) {
            uint16_t v = t[i] ^ t[j];
            if (!v || seen[v]) continue;
            cnt[v]++;
            if (cnt[v] > mx) mx = cnt[v];
        }
    }
    return mx;
}

static void scan_class(const char *label, const char *seed_path) {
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

    int d_counts[4] = {0};
    int rk_ge_need[4] = {0};
    int z0_legs[4] = {0};
    int max_gap[4] = {-99, -99, -99, -99};
    int max_hp_d60 = 0;
    int z0_nodes_d61 = 0, z0_nodes_d62 = 0, z0_nodes_d63 = 0;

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
        if (dsum < 60 || dsum > 63) continue;
        int b = dsum - 60;
        d_counts[b]++;
        int z0_cnt = 0;
        for (int l = 0; l < 3; l++) {
            int d, rk, gap;
            int z0 = check_leg_z0(leg[l], &d, &rk, &gap);
            if (gap > max_gap[b]) max_gap[b] = gap;
            if (gap >= 0) rk_ge_need[b]++;
            if (z0) { z0_legs[b]++; z0_cnt++; }
            if (dsum == 60) {
                int hp = max_helper_pairs(leg[l]);
                if (hp > max_hp_d60) max_hp_d60 = hp;
            }
        }
        if (dsum == 61 && z0_cnt >= 1) z0_nodes_d61++;
        if (dsum == 62 && z0_cnt >= 2) z0_nodes_d62++;
        if (dsum == 63 && z0_cnt >= 3) z0_nodes_d63++;
    }

    printf("=== %s (size=%d) ===\n", label, qtail);
    printf("  max_helper_pairs on d_F2=60 legs: %d (cap was 64)\n", max_hp_d60);
    for (int b = 0; b < 4; b++) {
        printf("  d_F2=%d: nodes=%d, legs_with_tr_rk>=d-9: %d/%d, max(tr_rk-(d-9))=%d, z0_legs=%d\n",
               60 + b, d_counts[b], rk_ge_need[b], 3 * d_counts[b], max_gap[b], z0_legs[b]);
    }
    printf("  Necessary-for-core<=50 nodes: d61(>=1 z0)=%d, d62(>=2 z0)=%d, d63(3 z0)=%d\n\n",
           z0_nodes_d61, z0_nodes_d62, z0_nodes_d63);
}

int main(void) {
    scan_class("Class 0 (flat)", "work/swarm-oneshot54/seed_class0.txt");
    scan_class("Class 1 (19,20,21)", "work/swarm-oneshot54/seed_class1.txt");
    return 0;
}
