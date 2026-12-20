/*
 * Exact GL_3(F_2)^3 standard-basis alignment lower bound across FULL F_2 flip-graph components.
 *
 * Theorem: For any Z model m and any (P, Q, R) in GL_3(Z)^3,
 *   std_floor_Z(P, Q, R) = 14 + d_Z - e_Z(P, Q, R)
 *                        >= 14 + d_F2 - e_F2(P mod 2, Q mod 2, R mod 2)
 *                        >= min_{(U, V, W) in GL_3(F_2)^3} std_floor_F2(U, V, W).
 *
 * Because permuting columns of U, V, W preserves e_A, e_B, e_C, we only need to maximize
 * over the 28 unordered bases of F_2^3: 28^3 = 21,952 triples per scheme.
 *
 * Note: For any node achieving std_floor_F2 <= 52, we print it out (and record up to MAX_WITNESS).
 */
#include <stdio.h>
#include <stdlib.h>
#include <stdint.h>
#include <string.h>

#define R 23
#define MAX_NODES 20000
#define HASH_SIZE (1 << 17)
#define HASH_MASK (HASH_SIZE - 1)

typedef struct {
    uint32_t t[R]; /* (a << 18) | (b << 9) | c */
} Node;

/* Precomputed rank-1 table: for 9-bit matrix m, r1_bit[m] = (r-1)*7 + (c-1) if rank 1, else -1 */
static int8_t r1_bit[512];

/* 28 unordered bases of F_2^3 and their duals */
static uint8_t basis_vecs[28][3];
static uint8_t dual_vecs[28][3];
static int num_bases = 0;

/* Precomputed masks of pairs (u in U, v in V) as u64 over bit (u-1)*7 + (v-1) */
static uint64_t pair_mask_UV[28][28]; /* U x V* */
static uint64_t pair_mask_VW[28][28]; /* V x W* */
static uint64_t pair_mask_UW[28][28]; /* U* x W */

static inline uint32_t pack_t(uint16_t a, uint16_t b, uint16_t c) {
    return ((uint32_t)a << 18) | ((uint32_t)b << 9) | (uint32_t)c;
}

static inline void sort_node(Node *n) {
    for (int i = 1; i < R; i++) {
        uint32_t key = n->t[i];
        int j = i - 1;
        while (j >= 0 && n->t[j] > key) {
            n->t[j + 1] = n->t[j];
            j--;
        }
        n->t[j + 1] = key;
    }
}

static inline uint64_t hash_node(const Node *n) {
    uint64_t h = 0xcbf29ce484222325ULL;
    for (int i = 0; i < R; i++) {
        h ^= n->t[i];
        h *= 0x100000001b3ULL;
    }
    h ^= h >> 30;
    h *= 0xbf58476d1ce4e5b9ULL;
    h ^= h >> 27;
    h *= 0x94d049bb133111ebULL;
    h ^= h >> 31;
    return h;
}

static void init_tables(void) {
    memset(r1_bit, -1, sizeof(r1_bit));
    for (int r = 1; r <= 7; r++) {
        for (int c = 1; c <= 7; c++) {
            uint16_t m = 0;
            for (int i = 0; i < 3; i++) {
                if ((r >> i) & 1) {
                    for (int j = 0; j < 3; j++) {
                        if ((c >> j) & 1) {
                            m |= (uint16_t)(1u << (3 * i + j));
                        }
                    }
                }
            }
            r1_bit[m] = (int8_t)((r - 1) * 7 + (c - 1));
        }
    }

    /* Enumerate all 28 unordered bases of F_2^3: 1 <= a < b < c <= 7 with det != 0 */
    for (int a = 1; a <= 7; a++) {
        for (int b = a + 1; b <= 7; b++) {
            for (int c = b + 1; c <= 7; c++) {
                if ((a ^ b) != c) {
                    /* linearly independent! */
                    basis_vecs[num_bases][0] = (uint8_t)a;
                    basis_vecs[num_bases][1] = (uint8_t)b;
                    basis_vecs[num_bases][2] = (uint8_t)c;
                    /* Find dual basis d0, d1, d2 in 1..7 such that <b_i, d_j> = delta_ij mod 2 */
                    for (int j = 0; j < 3; j++) {
                        int found = 0;
                        for (int d = 1; d <= 7; d++) {
                            int ok = 1;
                            for (int i = 0; i < 3; i++) {
                                int dot = __builtin_popcount(basis_vecs[num_bases][i] & d) & 1;
                                if (dot != (i == j ? 1 : 0)) {
                                    ok = 0;
                                    break;
                                }
                            }
                            if (ok) {
                                dual_vecs[num_bases][j] = (uint8_t)d;
                                found = 1;
                                break;
                            }
                        }
                        if (!found) {
                            fprintf(stderr, "dual basis failure\n");
                            exit(1);
                        }
                    }
                    num_bases++;
                }
            }
        }
    }
    if (num_bases != 28) {
        fprintf(stderr, "Expected 28 bases, got %d\n", num_bases);
        exit(1);
    }

    for (int u = 0; u < 28; u++) {
        for (int v = 0; v < 28; v++) {
            uint64_t mUV = 0, mVW = 0, mUW = 0;
            for (int i = 0; i < 3; i++) {
                for (int j = 0; j < 3; j++) {
                    mUV |= 1ULL << ((basis_vecs[u][i] - 1) * 7 + (dual_vecs[v][j] - 1));
                    mVW |= 1ULL << ((basis_vecs[u][i] - 1) * 7 + (dual_vecs[v][j] - 1));
                    mUW |= 1ULL << ((dual_vecs[u][i] - 1) * 7 + (basis_vecs[v][j] - 1));
                }
            }
            pair_mask_UV[u][v] = mUV;
            pair_mask_VW[u][v] = mVW;
            pair_mask_UW[u][v] = mUW;
        }
    }
}

static int node_d_and_masks(const Node *n, uint64_t *mA, uint64_t *mB, uint64_t *mC, int *r1_cnt) {
    uint16_t rows[3][R];
    for (int t = 0; t < R; t++) {
        rows[0][t] = (uint16_t)((n->t[t] >> 18) & 511);
        rows[1][t] = (uint16_t)((n->t[t] >> 9) & 511);
        rows[2][t] = (uint16_t)(n->t[t] & 511);
    }
    int total_d = 0;
    uint64_t masks[3] = {0, 0, 0};
    for (int l = 0; l < 3; l++) {
        /* insertion sort 23 u16 */
        for (int i = 1; i < R; i++) {
            uint16_t k = rows[l][i];
            int j = i - 1;
            while (j >= 0 && rows[l][j] > k) {
                rows[l][j + 1] = rows[l][j];
                j--;
            }
            rows[l][j + 1] = k;
        }
        int d = 0;
        int rc = 0;
        for (int i = 0; i < R; i++) {
            if (i == 0 || rows[l][i] != rows[l][i - 1]) {
                d++;
                int8_t bit = r1_bit[rows[l][i]];
                if (bit >= 0) {
                    masks[l] |= 1ULL << bit;
                    rc++;
                }
            }
        }
        total_d += d;
        r1_cnt[l] = rc;
    }
    *mA = masks[0];
    *mB = masks[1];
    *mC = masks[2];
    return total_d;
}

static void eval_gl3(
    const Node *n,
    int *out_d,
    int *out_e_joint,
    int *out_e_indep,
    int *out_r1_sum,
    int *out_u,
    int *out_v,
    int *out_w,
    int out_e_abc[3]
) {
    uint64_t mA, mB, mC;
    int r1_cnt[3];
    int d = node_d_and_masks(n, &mA, &mB, &mC, r1_cnt);
    *out_d = d;
    *out_r1_sum = r1_cnt[0] + r1_cnt[1] + r1_cnt[2];

    uint8_t eA[28][28], eB[28][28], eC[28][28];
    int maxA = 0, maxB = 0, maxC = 0;
    for (int u = 0; u < 28; u++) {
        for (int v = 0; v < 28; v++) {
            uint8_t a = (uint8_t)__builtin_popcountll(mA & pair_mask_UV[u][v]);
            uint8_t b = (uint8_t)__builtin_popcountll(mB & pair_mask_VW[u][v]);
            uint8_t c = (uint8_t)__builtin_popcountll(mC & pair_mask_UW[u][v]);
            eA[u][v] = a;
            eB[u][v] = b;
            eC[u][v] = c;
            if (a > maxA) maxA = a;
            if (b > maxB) maxB = b;
            if (c > maxC) maxC = c;
        }
    }
    *out_e_indep = maxA + maxB + maxC;

    int best = -1, bu = 0, bv = 0, bw = 0;
    for (int u = 0; u < 28; u++) {
        for (int v = 0; v < 28; v++) {
            int ab_base = eA[u][v];
            if (ab_base + maxB + maxC <= best) continue;
            for (int w = 0; w < 28; w++) {
                int tot = ab_base + eB[v][w] + eC[u][w];
                if (tot > best) {
                    best = tot;
                    bu = u;
                    bv = v;
                    bw = w;
                }
            }
        }
    }
    *out_e_joint = best;
    *out_u = bu;
    *out_v = bv;
    *out_w = bw;
    out_e_abc[0] = eA[bu][bv];
    out_e_abc[1] = eB[bv][bw];
    out_e_abc[2] = eC[bu][bw];
}

static Node load_seed(const char *path) {
    FILE *f = fopen(path, "r");
    if (!f) {
        perror(path);
        exit(1);
    }
    Node n;
    for (int i = 0; i < R; i++) {
        unsigned a, b, c;
        if (fscanf(f, "%u %u %u", &a, &b, &c) != 3) {
            fprintf(stderr, "Failed reading line %d of %s\n", i, path);
            exit(1);
        }
        n.t[i] = pack_t((uint16_t)a, (uint16_t)b, (uint16_t)c);
    }
    fclose(f);
    sort_node(&n);
    return n;
}

/* Simple open-addressed hash table for BFS */
static Node nodes[MAX_NODES];
static int htab[HASH_SIZE];

static int ht_insert(const Node *n, int count) {
    uint64_t h = hash_node(n);
    size_t idx = (size_t)h & HASH_MASK;
    while (htab[idx] != -1) {
        if (memcmp(nodes[htab[idx]].t, n->t, sizeof(n->t)) == 0) {
            return 0;
        }
        idx = (idx + 1) & HASH_MASK;
    }
    if (count >= MAX_NODES) {
        fprintf(stderr, "MAX_NODES exceeded\n");
        exit(1);
    }
    nodes[count] = *n;
    htab[idx] = count;
    return 1;
}

static void save_node(FILE *f, const Node *n, int d, int e_joint, int e_indep, int fl, int u, int v, int w, int eabc[3]) {
    fprintf(f, "{\"d_f2\":%d,\"e_joint\":%d,\"e_indep\":%d,\"floor_f2\":%d,\"e_abc\":[%d,%d,%d],\"U\":[%u,%u,%u],\"V\":[%u,%u,%u],\"W\":[%u,%u,%u],\"f2\":[[",
            d, e_joint, e_indep, fl, eabc[0], eabc[1], eabc[2],
            basis_vecs[u][0], basis_vecs[u][1], basis_vecs[u][2],
            basis_vecs[v][0], basis_vecs[v][1], basis_vecs[v][2],
            basis_vecs[w][0], basis_vecs[w][1], basis_vecs[w][2]);
    for (int l = 0; l < 3; l++) {
        if (l > 0) fprintf(f, "],[");
        int shift = (2 - l) * 9;
        for (int t = 0; t < R; t++) {
            if (t > 0) fprintf(f, ",");
            fprintf(f, "%u", (n->t[t] >> shift) & 511);
        }
    }
    fprintf(f, "]]}\n");
}

static void run_class(const char *label, const char *seed_path, const char *out_path) {
    memset(htab, -1, sizeof(htab));
    Node seed = load_seed(seed_path);
    int qhead = 0, qtail = 0;
    ht_insert(&seed, qtail);
    qtail++;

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

    int d_hist[80] = {0};
    int e_hist[30] = {0};
    int ei_hist[30] = {0};
    int fl_hist[80] = {0};
    int fl_indep_hist[80] = {0};
    int min_fl = 999, min_fl_indep = 999;
    int max_e = 0, max_ei = 0;
    int min_d = 999;
    int max_r1 = 0;

    FILE *outf = fopen(out_path, "w");
    int saved = 0;
    int fl_le51 = 0, fl_52 = 0;

    for (int idx = 0; idx < qtail; idx++) {
        int d, ej, ei, r1s, u, v, w, eabc[3];
        eval_gl3(&nodes[idx], &d, &ej, &ei, &r1s, &u, &v, &w, eabc);
        int fl = 14 + d - ej;
        int fli = 14 + d - ei;
        if (d < 80) d_hist[d]++;
        if (ej < 30) e_hist[ej]++;
        if (ei < 30) ei_hist[ei]++;
        if (fl >= 0 && fl < 80) fl_hist[fl]++;
        if (fli >= 0 && fli < 80) fl_indep_hist[fli]++;
        if (fl < min_fl) min_fl = fl;
        if (fli < min_fl_indep) min_fl_indep = fli;
        if (ej > max_e) max_e = ej;
        if (ei > max_ei) max_ei = ei;
        if (d < min_d) min_d = d;
        if (r1s > max_r1) max_r1 = r1s;
        if (fl <= 51) fl_le51++;
        if (fl == 52) fl_52++;
        if (fl <= 52 || (fl == 53 && saved < 20)) {
            if (fl <= 51 || saved < 200) {
                save_node(outf, &nodes[idx], d, ej, ei, fl, u, v, w, eabc);
                saved++;
            }
        }
    }
    fclose(outf);

    printf("=== %s ===\n", label);
    printf("component_size = %d\n", qtail);
    printf("min_d_f2 = %d, max_r1_sum = %d\n", min_d, max_r1);
    printf("max_e_joint = %d (min std_floor_f2 = %d)\n", max_e, min_fl);
    printf("max_e_indep = %d (min std_floor_f2_indep = %d)\n", max_ei, min_fl_indep);
    printf("count(floor_f2 <= 51) = %d, count(floor_f2 == 52) = %d, saved = %d\n", fl_le51, fl_52, saved);
    printf("d_f2 hist: ");
    for (int i = 0; i < 80; i++) if (d_hist[i]) printf("%d:%d ", i, d_hist[i]);
    printf("\ne_joint hist: ");
    for (int i = 0; i < 30; i++) if (e_hist[i]) printf("%d:%d ", i, e_hist[i]);
    printf("\nfloor_f2 (JOINT GL_3(F_2)^3) hist: ");
    for (int i = 0; i < 80; i++) if (fl_hist[i]) printf("%d:%d ", i, fl_hist[i]);
    printf("\nfloor_f2 (INDEP per-leg GL_3(F_2)^2) hist: ");
    for (int i = 0; i < 80; i++) if (fl_indep_hist[i]) printf("%d:%d ", i, fl_indep_hist[i]);
    printf("\n\n");
}

int main(void) {
    init_tables();

    /* Sanity check on idx7 */
    Node idx7 = load_seed("work/swarm-oneshot54/seed_idx7.txt");
    int d, ej, ei, r1s, u, v, w, eabc[3];
    eval_gl3(&idx7, &d, &ej, &ei, &r1s, &u, &v, &w, eabc);
    printf("Sanity idx7: d_f2=%d e_joint=%d e_abc=[%d,%d,%d] e_indep=%d floor_f2=%d\n\n",
           d, ej, eabc[0], eabc[1], eabc[2], ei, 14 + d - ej);

    run_class("Class 0 (flat)", "work/swarm-oneshot54/seed_class0.txt", "work/swarm-oneshot54/class0_best_f2.jsonl");
    run_class("Class 1 (19,20,21)", "work/swarm-oneshot54/seed_class1.txt", "work/swarm-oneshot54/class1_best_f2.jsonl");
    return 0;
}
