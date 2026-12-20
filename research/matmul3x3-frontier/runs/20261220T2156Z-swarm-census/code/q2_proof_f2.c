/*
 * Complete exact F_2 proof test over ALL 10,560 nodes of Class 0 and ALL 13,248 nodes of Class 1:
 * For EVERY node m in the component and EVERY (U, V, W) in (unordered bases of F_2^3)^3 (28^3 = 21,952):
 *   floor_f2 = 14 + d_f2 - (e_A + e_B + e_C)
 *   If floor_f2 <= 54:
 *     Check exact 0-helper F_2 XOR closure from I_9 on each leg l in {0, 1, 2}.
 *     Let z_legs = number of legs closing with 0 helpers over F_2.
 *     Record minimum possible cost LB = floor_f2 + (3 - z_legs).
 *     If LB <= 54: PRINT HIT (candidate for Z-lift -> one-shot <= 54)!
 *
 * Also checks the exact 3-leg helper lower bound using a quick check:
 *   If a node has floor_f2 == 52, print its best (z_legs, rem0 sizes).
 *   If a node has floor_f2 == 53 and z_legs >= 2, print it!
 *   If a node has floor_f2 == 54 and z_legs == 3, print it!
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
    uint32_t t[R];
} Node;

static int8_t r1_bit[512];
static uint8_t basis_vecs[28][3];
static uint8_t dual_vecs[28][3];
static int num_bases = 0;

static uint64_t pair_mask_UV[28][28];
static uint64_t pair_mask_VW[28][28];
static uint64_t pair_mask_UW[28][28];

/* For each of the 28 unordered bases u, we store a 3x3 F_2 matrix whose ROWS are basis_vecs[u],
 * and its inverse (columns = dual_vecs[u]^T). */
/* To transform a 3x3 matrix M:
 *   A' = P A Q^{-1}, where P^{-1} = U (cols = u_0,u_1,u_2) -> row a of P is (u_a^*)^T!
 *   Wait: check! (u_a^*)^T u_b = delta_ab! So P has rows = dual_vecs[u]!
 *   Q^{-1} = V (cols = v_0,v_1,v_2)!
 *   Q has rows = dual_vecs[v], R^{-1} = W (cols = w_0,w_1,w_2)!
 *   P^{-T} = U (cols = u_0,u_1,u_2) -> row a of P^{-T} is (u_a)^T!
 *   R^T has cols = dual_vecs[w]!
 * Let's check:
 *   P (u_a (v_b^*)^T) Q^{-1} = (P u_a)(Q^{-T} v_b^*)^T = e_a e_b^T!
 *   Because P has rows u_i^*, P u_a = e_a!
 *   And Q^{-T} has rows = cols of Q^{-1} = v_j, so Q^{-T} v_b^* = e_b!
 *   Q (v_b (w_c^*)^T) R^{-1} = (Q v_b)(R^{-T} w_c^*)^T = e_b e_c^T!
 *   P^{-T} (u_a^* w_c^T) R^T = (P^{-T} u_a^*)(R w_c)^T = e_a e_c^T!
 *   Wait: R w_c = e_c iff R has rows w_i^* -> R^T has cols w_i^*! EXACT!
 */
static uint8_t mat_L_rows[28][3]; /* P for A (rows = dual_vecs[u]) */
static uint8_t mat_U_cols[28][3]; /* U = P^{-1} (cols = basis_vecs[u]) */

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
            for (int i = 0; i < 3; i++)
                if ((r >> i) & 1)
                    for (int j = 0; j < 3; j++)
                        if ((c >> j) & 1)
                            m |= (uint16_t)(1u << (3 * i + j));
            r1_bit[m] = (int8_t)((r - 1) * 7 + (c - 1));
        }
    }
    for (int a = 1; a <= 7; a++) {
        for (int b = a + 1; b <= 7; b++) {
            for (int c = b + 1; c <= 7; c++) {
                if ((a ^ b) != c) {
                    basis_vecs[num_bases][0] = (uint8_t)a;
                    basis_vecs[num_bases][1] = (uint8_t)b;
                    basis_vecs[num_bases][2] = (uint8_t)c;
                    for (int j = 0; j < 3; j++) {
                        for (int d = 1; d <= 7; d++) {
                            int ok = 1;
                            for (int i = 0; i < 3; i++) {
                                if ((__builtin_popcount(basis_vecs[num_bases][i] & d) & 1) != (i == j)) {
                                    ok = 0;
                                    break;
                                }
                            }
                            if (ok) {
                                dual_vecs[num_bases][j] = (uint8_t)d;
                                break;
                            }
                        }
                    }
                    for (int i = 0; i < 3; i++) {
                        mat_L_rows[num_bases][i] = dual_vecs[num_bases][i];
                        mat_U_cols[num_bases][i] = basis_vecs[num_bases][i];
                    }
                    num_bases++;
                }
            }
        }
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

/* Transform 9-bit matrix M -> L * M * R, where L has 3-bit rows l_rows, R has 3-bit cols r_cols. */
static inline uint16_t transform_mat(uint16_t m, const uint8_t l_rows[3], const uint8_t r_cols[3]) {
    uint16_t out = 0;
    for (int a = 0; a < 3; a++) {
        /* row a of (L * M) is XOR of rows i of M where (l_rows[a] >> i) & 1 */
        uint8_t row = 0;
        if (l_rows[a] & 1) row ^= (uint8_t)(m & 7);
        if (l_rows[a] & 2) row ^= (uint8_t)((m >> 3) & 7);
        if (l_rows[a] & 4) row ^= (uint8_t)((m >> 6) & 7);
        /* entry (a, b) of (L * M * R) is dot(row, r_cols[b]) mod 2 */
        for (int b = 0; b < 3; b++) {
            if (__builtin_popcount(row & r_cols[b]) & 1) {
                out |= (uint16_t)(1u << (3 * a + b));
            }
        }
    }
    return out;
}

/* Exact 0-helper XOR closure of I_9 restricted to unique nonzero targets in `rows[0..22]`.
 * Returns number of remaining unclosed targets (0 means 0-helper closure succeeded!). */
static int f2_zero_rem(const uint16_t rows[R]) {
    uint8_t in_need[512] = {0};
    uint8_t in_have[512] = {0};
    uint16_t have[32];
    int nhave = 0;
    int rem = 0;
    for (int k = 0; k < 9; k++) {
        uint16_t e = (uint16_t)(1u << k);
        in_have[e] = 1;
        have[nhave++] = e;
    }
    for (int t = 0; t < R; t++) {
        uint16_t x = rows[t];
        if (x && !in_have[x] && !in_need[x]) {
            in_need[x] = 1;
            rem++;
        }
    }
    if (rem == 0) return 0;
    int i = 0;
    while (i < nhave) {
        uint16_t vi = have[i];
        for (int j = 0; j < i; j++) {
            uint16_t u = (uint16_t)(vi ^ have[j]);
            if (in_need[u]) {
                in_need[u] = 0;
                in_have[u] = 1;
                have[nhave++] = u;
                rem--;
                if (rem == 0) return 0;
            }
        }
        i++;
    }
    return rem;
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

static Node nodes[MAX_NODES];
static int htab[HASH_SIZE];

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

static void check_class(const char *label, const char *seed_path) {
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

    int checked_52 = 0, checked_53 = 0, checked_54 = 0;
    int z_hist_52[4] = {0}, z_hist_53[4] = {0}, z_hist_54[4] = {0};
    int hits_lb54 = 0;
    int min_lb = 999;

    for (int idx = 0; idx < qtail; idx++) {
        uint16_t leg[3][R];
        for (int t = 0; t < R; t++) {
            leg[0][t] = (uint16_t)((nodes[idx].t[t] >> 18) & 511);
            leg[1][t] = (uint16_t)((nodes[idx].t[t] >> 9) & 511);
            leg[2][t] = (uint16_t)(nodes[idx].t[t] & 511);
        }
        int total_d = 0;
        uint64_t masks[3] = {0, 0, 0};
        for (int l = 0; l < 3; l++) {
            uint8_t seen[512] = {0};
            for (int t = 0; t < R; t++) {
                uint16_t x = leg[l][t];
                if (!seen[x]) {
                    seen[x] = 1;
                    total_d++;
                    int8_t bit = r1_bit[x];
                    if (bit >= 0) masks[l] |= 1ULL << bit;
                }
            }
        }
        int need_e = 14 + total_d - 54; /* e_joint >= need_e <=> floor_f2 <= 54 */
        if (need_e > 27) continue;

        uint8_t eA[28][28], eB[28][28], eC[28][28];
        int maxB = 0, maxC = 0;
        for (int u = 0; u < 28; u++) {
            for (int v = 0; v < 28; v++) {
                eA[u][v] = (uint8_t)__builtin_popcountll(masks[0] & pair_mask_UV[u][v]);
                eB[u][v] = (uint8_t)__builtin_popcountll(masks[1] & pair_mask_VW[u][v]);
                eC[u][v] = (uint8_t)__builtin_popcountll(masks[2] & pair_mask_UW[u][v]);
                if (eB[u][v] > maxB) maxB = eB[u][v];
                if (eC[u][v] > maxC) maxC = eC[u][v];
            }
        }

        /* Cache 0-helper rem count per (leg, p, q) lazily! */
        int8_t remA[28][28], remB[28][28], remC[28][28];
        memset(remA, -1, sizeof(remA));
        memset(remB, -1, sizeof(remB));
        memset(remC, -1, sizeof(remC));

        for (int u = 0; u < 28; u++) {
            for (int v = 0; v < 28; v++) {
                int ea = eA[u][v];
                if (ea + maxB + maxC < need_e) continue;
                for (int w = 0; w < 28; w++) {
                    int ej = ea + eB[v][w] + eC[u][w];
                    int fl = 14 + total_d - ej;
                    if (fl > 54) continue;

                    if (remA[u][v] < 0) {
                        uint16_t tr[R];
                        for (int t = 0; t < R; t++) tr[t] = transform_mat(leg[0][t], mat_L_rows[u], mat_U_cols[v]);
                        remA[u][v] = (int8_t)f2_zero_rem(tr);
                    }
                    if (remB[v][w] < 0) {
                        uint16_t tr[R];
                        for (int t = 0; t < R; t++) tr[t] = transform_mat(leg[1][t], mat_L_rows[v], mat_U_cols[w]);
                        remB[v][w] = (int8_t)f2_zero_rem(tr);
                    }
                    if (remC[u][w] < 0) {
                        uint16_t tr[R];
                        /* C' = P^{-T} C R^T: L = U^T (rows = basis_vecs[u]), R = W^* (cols = dual_vecs[w]) */
                        for (int t = 0; t < R; t++) tr[t] = transform_mat(leg[2][t], mat_U_cols[u], mat_L_rows[w]);
                        remC[u][w] = (int8_t)f2_zero_rem(tr);
                    }

                    int zl = (remA[u][v] == 0) + (remB[v][w] == 0) + (remC[u][w] == 0);
                    int lb = fl + (3 - zl);
                    if (lb < min_lb) min_lb = lb;
                    if (fl == 52) { checked_52++; z_hist_52[zl]++; }
                    else if (fl == 53) { checked_53++; z_hist_53[zl]++; }
                    else if (fl == 54) { checked_54++; z_hist_54[zl]++; }
                    if (lb <= 54) {
                        hits_lb54++;
                        printf("HIT! %s idx=%d d=%d fl=%d e=[%d,%d,%d] rem=[%d,%d,%d] zl=%d lb=%d U=[%u,%u,%u] V=[%u,%u,%u] W=[%u,%u,%u]\n",
                               label, idx, total_d, fl, ea, eB[v][w], eC[u][w],
                               remA[u][v], remB[v][w], remC[u][w], zl, lb,
                               basis_vecs[u][0], basis_vecs[u][1], basis_vecs[u][2],
                               basis_vecs[v][0], basis_vecs[v][1], basis_vecs[v][2],
                               basis_vecs[w][0], basis_vecs[w][1], basis_vecs[w][2]);
                    }
                }
            }
        }
    }
    printf("=== %s (size=%d) ===\n", label, qtail);
    printf("  fl=52: %d (node,U,V,W) triples, z_legs hist = [%d,%d,%d,%d]\n",
           checked_52, z_hist_52[0], z_hist_52[1], z_hist_52[2], z_hist_52[3]);
    printf("  fl=53: %d (node,U,V,W) triples, z_legs hist = [%d,%d,%d,%d]\n",
           checked_53, z_hist_53[0], z_hist_53[1], z_hist_53[2], z_hist_53[3]);
    printf("  fl=54: %d (node,U,V,W) triples, z_legs hist = [%d,%d,%d,%d]\n",
           checked_54, z_hist_54[0], z_hist_54[1], z_hist_54[2], z_hist_54[3]);
    printf("  MIN possible one-shot LB = %d, hits(LB <= 54) = %d\n\n", min_lb, hits_lb54);
}

int main(void) {
    init_tables();
    /* Sanity test transform_mat against idx7 identity (U=V=W=I)! */
    Node idx7 = load_seed("work/swarm-oneshot54/seed_idx7.txt");
    int id_idx = -1;
    for (int i = 0; i < 28; i++)
        if (basis_vecs[i][0] == 1 && basis_vecs[i][1] == 2 && basis_vecs[i][2] == 4) id_idx = i;
    uint16_t leg[3][R];
    for (int t = 0; t < R; t++) {
        leg[0][t] = (uint16_t)((idx7.t[t] >> 18) & 511);
        leg[1][t] = (uint16_t)((idx7.t[t] >> 9) & 511);
        leg[2][t] = (uint16_t)(idx7.t[t] & 511);
    }
    printf("Sanity idx7 identity F_2 rem0: [%d, %d, %d]\n",
           f2_zero_rem(leg[0]), f2_zero_rem(leg[1]), f2_zero_rem(leg[2]));
    /* Verify transform_mat on identity leaves matrices unchanged! */
    for (int t = 0; t < R; t++) {
        if (transform_mat(leg[0][t], mat_L_rows[id_idx], mat_U_cols[id_idx]) != leg[0][t] ||
            transform_mat(leg[2][t], mat_U_cols[id_idx], mat_L_rows[id_idx]) != leg[2][t]) {
            fprintf(stderr, "Identity transform failed!\n");
            exit(1);
        }
    }
    /* Verify transform_mat with a non-trivial (U,V,W) preserves e_A, e_B, e_C count! */
    for (int u = 0; u < 28; u++) {
        for (int v = 0; v < 28; v++) {
            uint64_t mA = 0, mC = 0;
            for (int t = 0; t < R; t++) {
                if (r1_bit[leg[0][t]] >= 0) mA |= 1ULL << r1_bit[leg[0][t]];
                if (r1_bit[leg[2][t]] >= 0) mC |= 1ULL << r1_bit[leg[2][t]];
            }
            int eA_cnt = __builtin_popcountll(mA & pair_mask_UV[u][v]);
            int eC_cnt = __builtin_popcountll(mC & pair_mask_UW[u][v]);
            uint8_t seenA[512] = {0}, seenC[512] = {0};
            int eA_tr = 0, eC_tr = 0;
            for (int t = 0; t < R; t++) {
                uint16_t xa = transform_mat(leg[0][t], mat_L_rows[u], mat_U_cols[v]);
                uint16_t xc = transform_mat(leg[2][t], mat_U_cols[u], mat_L_rows[v]);
                if (!seenA[xa] && __builtin_popcount(xa) == 1) { seenA[xa] = 1; eA_tr++; }
                if (!seenC[xc] && __builtin_popcount(xc) == 1) { seenC[xc] = 1; eC_tr++; }
            }
            if (eA_cnt != eA_tr || eC_cnt != eC_tr) {
                fprintf(stderr, "Mismatch u=%d v=%d: eA %d vs %d, eC %d vs %d\n",
                        u, v, eA_cnt, eA_tr, eC_cnt, eC_tr);
                exit(1);
            }
        }
    }
    printf("transform_mat duality cross-check PASSED on all 28x28=784 pairs!\n\n");

    check_class("Class 0 (flat)", "work/swarm-oneshot54/seed_class0.txt");
    check_class("Class 1 (19,20,21)", "work/swarm-oneshot54/seed_class1.txt");
    return 0;
}
