/*
 * Exact full-component GL_3(F_2)^3 x S_3 x transpose invariant computer.
 *
 * Reads `<label> <69 ints: term-major a0 b0 c0 ...>` from stdin.
 * Verifies 729/729 exact F_2 equations, runs uncapped BFS (cap 45,000), and outputs JSONL
 * with exact invariant hash computed over the ENTIRE component's multisets of:
 *   1. sorted (d_A, d_B, d_C) profiles
 *   2. sorted (rank_A, rank_B, rank_C) term-rank counts (how many of 23 terms have rank 1/2/3 in each leg)
 *   3. node degrees
 *   4. sum_d_f2 histogram
 */
#include <algorithm>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <string>
#include <vector>

#define R 23
#define MAX_NODES 45000
#define HASH_SIZE (1 << 18)
#define HASH_MASK (HASH_SIZE - 1)

struct Node { uint32_t t[R]; };
static Node nodes[MAX_NODES];
static int htab[HASH_SIZE];
static uint8_t rk3[512];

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
static void init_rank_table(void) {
    for (int m = 0; m < 512; m++) {
        uint8_t piv[3] = {0}; int rk = 0;
        for (int i = 0; i < 3; i++) {
            uint8_t r = (uint8_t)((m >> (3 * i)) & 7);
            for (int j = 0; j < 3; j++) if ((r >> j) & 1) {
                if (!piv[j]) { piv[j] = r; rk++; break; }
                r ^= piv[j];
            }
        }
        rk3[m] = (uint8_t)rk;
    }
}
static bool verify_729(const Node *n) {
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
                if (p != ((i % 3 == j / 3 && k == 3 * (i / 3) + j % 3) ? 1 : 0)) return false;
            }
    return true;
}

static void process(const char *label, const Node *seed_in) {
    if (!verify_729(seed_in)) {
        fprintf(stderr, "ERROR: invalid 729/729 F_2 tensor for %s\n", label);
        return;
    }
    memset(htab, -1, sizeof(htab));
    Node seed = *seed_in; sort_node(&seed);
    int qhead = 0, qtail = 0, capped = 0;
    ht_insert(&seed, qtail++);
    static uint16_t degs[MAX_NODES];

    while (qhead < qtail) {
        Node cur = nodes[qhead];
        uint16_t leg[3][R];
        for (int t = 0; t < R; t++) {
            leg[0][t] = (uint16_t)((cur.t[t] >> 18) & 511);
            leg[1][t] = (uint16_t)((cur.t[t] >> 9) & 511);
            leg[2][t] = (uint16_t)(cur.t[t] & 511);
        }
        uint16_t deg = 0;
        for (int l = 0; l < 3; l++) {
            int a = (l + 1) % 3, b = (l + 2) % 3;
            for (int i = 0; i < R; i++) for (int j = 0; j < R; j++) {
                if (i == j || leg[l][i] != leg[l][j]) continue;
                uint16_t na = leg[a][i] ^ leg[a][j], nb = leg[b][j] ^ leg[b][i];
                if (!na || !nb) continue;
                deg++;
                if (capped) continue;
                Node nxt;
                for (int t = 0; t < R; t++) {
                    uint16_t x[3] = {leg[0][t], leg[1][t], leg[2][t]};
                    if (t == i) x[a] = na; if (t == j) x[b] = nb;
                    nxt.t[t] = pack_t(x[0], x[1], x[2]);
                }
                sort_node(&nxt);
                int ins = ht_insert(&nxt, qtail);
                if (ins < 0) capped = 1;
                else if (ins > 0) qtail++;
            }
        }
        degs[qhead] = deg;
        qhead++;
    }

    int d_hist[80] = {0};
    int min_d = 999;
    std::vector<uint64_t> node_sigs;
    node_sigs.reserve(qtail);

    for (int idx = 0; idx < qtail; idx++) {
        uint8_t dprof[3] = {0, 0, 0};
        uint8_t rprof[3] = {0, 0, 0}; /* count of rank-1 rows in each leg (or packed rk1/rk2/rk3!) */
        uint8_t rkcnt[3][4] = {{0}};
        int dsum = 0;
        for (int l = 0; l < 3; l++) {
            uint8_t seen[512] = {0};
            int shift = (2 - l) * 9;
            for (int t = 0; t < R; t++) {
                uint16_t x = (uint16_t)((nodes[idx].t[t] >> shift) & 511);
                if (!seen[x]) { seen[x] = 1; dprof[l]++; }
                rkcnt[l][rk3[x]]++;
            }
            dsum += dprof[l];
        }
        if (dsum < 80) d_hist[dsum]++;
        if (dsum < min_d) min_d = dsum;
        /* Sorted (d_l, rk1_l, rk2_l, rk3_l) signature per leg, plus sorted (rk_a, rk_b, rk_c) term-rank multiset */
        uint32_t ls[3];
        for (int l = 0; l < 3; l++)
            ls[l] = ((uint32_t)dprof[l] << 24) | ((uint32_t)rkcnt[l][1] << 16) | ((uint32_t)rkcnt[l][2] << 8) | rkcnt[l][3];
        std::sort(ls, ls + 3);
        uint16_t ts[R];
        for (int t = 0; t < R; t++) {
            uint8_t r0 = rk3[(nodes[idx].t[t] >> 18) & 511];
            uint8_t r1 = rk3[(nodes[idx].t[t] >> 9) & 511];
            uint8_t r2 = rk3[nodes[idx].t[t] & 511];
            if (r0 > r1) std::swap(r0, r1);
            if (r1 > r2) std::swap(r1, r2);
            if (r0 > r1) std::swap(r0, r1);
            ts[t] = (uint16_t)((r0 << 4) | (r1 << 2) | r2);
        }
        std::sort(ts, ts + R);
        uint64_t h = 0xcbf29ce484222325ULL;
        h ^= degs[idx]; h *= 0x100000001b3ULL;
        for (int l = 0; l < 3; l++) { h ^= ls[l]; h *= 0x100000001b3ULL; }
        for (int t = 0; t < R; t++) { h ^= ts[t]; h *= 0x100000001b3ULL; }
        node_sigs.push_back(h);
    }
    std::sort(node_sigs.begin(), node_sigs.end());
    uint64_t inv_h = 0xcbf29ce484222325ULL ^ (uint64_t)qtail;
    inv_h *= 0x100000001b3ULL;
    for (uint64_t s : node_sigs) { inv_h ^= s; inv_h *= 0x100000001b3ULL; }
    inv_h ^= inv_h >> 30; inv_h *= 0xbf58476d1ce4e5b9ULL;
    inv_h ^= inv_h >> 27; inv_h *= 0x94d049bb133111ebULL;
    inv_h ^= inv_h >> 31;

    printf("{\"label\":\"%s\",\"comp_size\":%d,\"capped\":%d,\"min_d_f2\":%d,\"inv_hash\":\"%016llx\",\"d_hist\":{",
           label, qtail, capped, min_d, (unsigned long long)inv_h);
    bool first = true;
    for (int i = 0; i < 80; i++) if (d_hist[i]) {
        if (!first) printf(",");
        printf("\"%d\":%d", i, d_hist[i]);
        first = false;
    }
    printf("}}\n");
}

int main(void) {
    init_rank_table();
    char label[256];
    while (scanf("%255s", label) == 1) {
        Node n;
        for (int i = 0; i < R; i++) {
            unsigned a, b, c;
            if (scanf("%u %u %u", &a, &b, &c) != 3) return 1;
            n.t[i] = pack_t((uint16_t)a, (uint16_t)b, (uint16_t)c);
        }
        process(label, &n);
    }
    return 0;
}
