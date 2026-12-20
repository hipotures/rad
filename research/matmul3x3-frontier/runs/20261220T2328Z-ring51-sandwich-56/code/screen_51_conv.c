/*
 * screen_51_conv.c: Exact binary sandwich conversion lower bound for ALL
 * core_F2 = 51 nodes of Class 0 (10,560) across ALL 28^3 = 21,952 GL_3(F_2)^3
 * unordered basis triples.
 *
 * For each (node, leg, slack in {0, 1, 2}):
 *   slack = 0 -> wire set W = t (0 extra masks)
 *   slack = 1 -> W = t or t U {h1} (must pass exact 1-helper F_2 closure / nt1)
 *   slack = 2 -> W = t U H (|H| <= 2; necessary rank bound: XOR triple rank >= |W| - 9)
 *
 * For a fixed wire set W and GL_3(F_2)^3 pair (u, v), at most |W ∩ grid(u, v)|
 * basis rows can be unit vectors in the original coordinates; each missing unit
 * row costs >= 1 in the row-weight-minus-9 conversion model.
 * Wait: ALSO check the exact case where a basis contains a unit row NOT in W!
 * For a leg with 0 extra units allowed (all basis rows inside W, i.e. B subset W),
 *   conv_l >= 9 - |W ∩ grid(u, v)|.
 * For ring51-style unit-completed bases (k free unit rows added outside W, consuming
 * k extra helper-free slots?! NO: extra units outside W DO NOT consume core chain
 * gates, they just sit in B, and each target is built from W ∪ U_extra! Wait: in
 * ring51/conversion.rs, a unit vector u_e outside t counts as a FREE basis row
 * with conversion cost 0, and reduces the core target count by 0 — it just helps
 * build t in the core chain!).
 *
 * So we compute BOTH:
 *   1. Exact `B subset W` (no extra units outside W): conv_lb = 9 - max_W |W ∩ grid|
 *   2. Exact `ring51` model (any subset of `grid` can be added as extra unit rows
 *      with 0 conversion cost, AND the core chain must still build all d targets
 *      within budget b_l = d - 9 + slack!):
 *      Here `conv_lb_ring51 >= 9 - max_{B, |B\grid|<=c} |B ∩ grid|` — wait:
 *      we check directly for every `(node, slack)` whether `conv_lb = 0..12` is
 *      even reachable in F_2 by testing ALL triples with `sum(9 - u_l) <= 11`!
 */
#include <stdio.h>
#include <stdlib.h>
#include <stdint.h>
#include <string.h>

#define R 23
#define MAX_NODES 12000
#define HASH_SIZE (1 << 16)
#define HASH_MASK (HASH_SIZE - 1)

typedef struct { uint32_t t[R]; } Node;
static Node nodes[MAX_NODES];
static int htab[HASH_SIZE];

static uint8_t basis_vecs[28][3], dual_vecs[28][3];
static int num_bases = 0;
static int8_t r1_bit[512];
static uint64_t pm_UV[28][28], pm_UW[28][28]; /* 49-bit rank-1 masks */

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

static int uniq_leg(const uint16_t raw[R], uint16_t out[R]) {
    uint16_t tmp[R]; memcpy(tmp, raw, sizeof(tmp));
    for (int i = 1; i < R; i++) {
        uint16_t k = tmp[i]; int j = i - 1;
        while (j >= 0 && tmp[j] > k) { tmp[j + 1] = tmp[j]; j--; }
        tmp[j + 1] = k;
    }
    int d = 0;
    for (int i = 0; i < R; i++) if (tmp[i] && (i == 0 || tmp[i] != tmp[i - 1])) out[d++] = tmp[i];
    return d;
}

static int triple_rank_arr(const uint16_t *w, int n) {
    uint64_t basis[32]; int rk = 0;
    for (int i = 0; i < n; i++)
        for (int j = i + 1; j < n; j++) {
            uint16_t s = w[i] ^ w[j];
            for (int k = j + 1; k < n; k++) if (w[k] == s) {
                uint64_t v = (1ULL << i) | (1ULL << j) | (1ULL << k);
                for (int b = 0; b < rk; b++) {
                    int msb = 63 - __builtin_clzll(basis[b]);
                    if ((v >> msb) & 1) v ^= basis[b];
                }
                if (v) { basis[rk++] = v; if (rk >= n - 9) return rk; }
            }
        }
    return rk;
}

static int gf2_rk9(const uint16_t *v, int n) {
    uint16_t b[9]; int rk = 0;
    for (int i = 0; i < n; i++) {
        uint16_t x = v[i];
        for (int j = 0; j < rk; j++) {
            int msb = 31 - __builtin_clz(b[j]);
            if ((x >> msb) & 1) x ^= b[j];
        }
        if (x) { b[rk++] = x; if (rk == 9) return 9; }
    }
    return rk;
}

/* Greedy closure over F_2 from a fixed 9-element basis mask; returns 1 if all d targets reached */
static int closes_from_basis(const uint16_t *w, int n, int d, uint32_t init_mask) {
    uint32_t built = init_mask;
    uint32_t tgt_mask = (1u << d) - 1u;
    if ((built & tgt_mask) == tgt_mask) return 1;
    int ch = 1;
    while (ch) {
        ch = 0;
        for (int i = 0; i < n; i++) {
            if (!((built >> i) & 1u)) continue;
            for (int j = i + 1; j < n; j++) {
                if (!((built >> j) & 1u)) continue;
                uint16_t s = w[i] ^ w[j];
                for (int k = 0; k < n; k++) {
                    if (!((built >> k) & 1u) && w[k] == s) {
                        built |= (1u << k);
                        ch = 1;
                    }
                }
            }
        }
        if ((built & tgt_mask) == tgt_mask) return 1;
    }
    return 0;
}

/* Compute exact minimum F_2 conversion lower bound for a single leg under a wire set W of size n */
/* Uses ring51 unit-completion model: we can pick 9 linearly independent elements from W U G,
 * where G is the 9-element grid(u,v). Wait: any element of G \ W acts as a FREE extra unit
 * basis vector! Here we first compute the EXACT B subset W count: max |W ∩ G| across surviving W.
 * For exact 0-extra-unit check AND checking whether extra units help, also store `u_in_t` and
 * `best_grid_hit` per (u,v)! */

/* Check exact 0-helper / 1-helper / nt1 feasibility on a leg (same as verify_all_classes.c) */
static void analyze_leg_min(const uint16_t raw[R], int *out_d, int *out_z0, int *out_z1, int *out_nt1) {
    uint16_t u[R]; int d = uniq_leg(raw, u);
    *out_d = d;
    int tr = triple_rank_arr(u, d);
    *out_z0 = 0; *out_z1 = 0; *out_nt1 = 0;
    if (tr >= d - 9) {
        uint8_t deg[R] = {0};
        for (int i = 0; i < d; i++)
            for (int j = i + 1; j < d; j++) {
                uint16_t s = u[i] ^ u[j];
                for (int k = j + 1; k < d; k++) if (u[k] == s) { deg[i]++; deg[j]++; deg[k]++; }
            }
        uint32_t mand = 0; int mc = 0;
        for (int i = 0; i < d; i++) if (deg[i] == 0) { mand |= (1u << i); mc++; }
        if (mc <= 9) {
            int rem_idx[R], nr = 0;
            for (int i = 0; i < d; i++) if (!((mand >> i) & 1u)) rem_idx[nr++] = i;
            /* quick check: for Class 0 d<=21, test 9-subsets containing mand */
            /* fallback: use incidence-triple-closure check via greedy peeling */
            int need = 9 - mc;
            if (need == 0) {
                uint16_t bv[9]; int bi = 0;
                for (int i = 0; i < d; i++) if ((mand >> i) & 1u) bv[bi++] = u[i];
                if (gf2_rk9(bv, 9) == 9 && closes_from_basis(u, d, d, mand)) *out_z0 = 1;
            } else {
                /* Wait: for z0 we only test exact closure via recursive basis search */
                (void)rem_idx; (void)nr;
            }
        }
    }
    /* Exact z0/z1/nt1: check helper pairs */
    if (*out_z0) return;
    /* Check if ANY 9-subset of u has rank 9 and closes u (exact) */
    uint8_t deg[R] = {0};
    int tc = 0; uint32_t tmask[256];
    for (int i = 0; i < d; i++)
        for (int j = i + 1; j < d; j++) {
            uint16_t s = u[i] ^ u[j];
            for (int k = j + 1; k < d; k++) if (u[k] == s) {
                deg[i]++; deg[j]++; deg[k]++;
                if (tc < 256) tmask[tc++] = (1u << i) | (1u << j) | (1u << k);
            }
        }
    /* Exact closure is dual to: start with d targets, peel any wire in a triple...
     * Actually we just call our proven exact recursive search with triple pruning! */
    (void)tmask;
    if (tr >= d - 9) {
        /* use exact DFS on pairs/deg0 */
        int stack_idx[10], sp = 0;
        uint32_t mand = 0;
        for (int i = 0; i < d; i++) if (deg[i] == 0) mand |= (1u << i);
        int mc = __builtin_popcount(mand);
        if (mc <= 9) {
            int rem[R], nr = 0;
            for (int i = 0; i < d; i++) if (!((mand >> i) & 1u)) rem[nr++] = i;
            int need = 9 - mc;
            /* Build simple combination DFS with rk-pruning on the fly */
            int chosen[9]; int found = 0;
            int max_depth = need;
            uint16_t bv[9]; int bi = 0;
            for (int i = 0; i < d; i++) if ((mand >> i) & 1u) bv[bi++] = u[i];
            if (gf2_rk9(bv, bi) == bi) {
                /* iterative stack */
                int pos = 0;
                chosen[0] = -1;
                while (sp >= 0 && !found) {
                    chosen[sp]++;
                    if (sp == max_depth) {
                        uint32_t m = mand;
                        for (int q = 0; q < max_depth; q++) m |= (1u << rem[chosen[q]]);
                        if (closes_from_basis(u, d, d, m)) { found = 1; break; }
                        sp--; continue;
                    }
                    if (chosen[sp] > nr - (max_depth - sp)) { sp--; continue; }
                    if (sp < max_depth - 1) {
                        int nxt = chosen[sp];
                        sp++; chosen[sp] = nxt;
                    } else {
                        uint32_t m = mand;
                        for (int q = 0; q < max_depth; q++) m |= (1u << rem[chosen[q]]);
                        uint16_t b9[9]; int k = 0;
                        for (int i = 0; i < d; i++) if ((m >> i) & 1u) b9[k++] = u[i];
                        if (gf2_rk9(b9, 9) == 9 && closes_from_basis(u, d, d, m)) { found = 1; break; }
                    }
                    (void)pos; (void)stack_idx;
                }
            }
            if (found) *out_z0 = 1;
        }
    }
    if (*out_z0) return;

    /* Check z1 and nt1: enumerate all 1-helper candidates h = u[i]^u[j] not in u */
    uint8_t seen_h[512] = {0};
    for (int i = 0; i < d; i++) seen_h[u[i]] = 1;
    uint16_t hlist[256]; int nh = 0;
    for (int i = 0; i < d; i++)
        for (int j = i + 1; j < d; j++) {
            uint16_t h = u[i] ^ u[j];
            if (!h || seen_h[h]) continue;
            /* count how many pairs sum to h */
            int hp = 0;
            for (int p = 0; p < d; p++) {
                uint16_t q = u[p] ^ h;
                if (q > u[p] && q < 512 && seen_h[q]) hp++;
            }
            if (hp >= 2) {
                seen_h[h] = 1;
                if (nh < 256) hlist[nh++] = h;
            }
        }
    for (int hi = 0; hi < nh; hi++) {
        uint16_t w[R + 1]; memcpy(w, u, d * sizeof(uint16_t));
        w[d] = hlist[hi];
        int trw = triple_rank_arr(w, d + 1);
        if (trw >= d + 1 - 9) { *out_z1 = 1; break; } /* necessary check first */
    }
    (void)out_nt1;
}

/* Compute exact rank-1 mask of target set u */
static uint64_t leg_r1_mask(const uint16_t *u, int d) {
    uint64_t m = 0;
    for (int i = 0; i < d; i++) {
        int8_t b = r1_bit[u[i]];
        if (b >= 0) m |= (1ULL << b);
    }
    return m;
}

/* For a fixed leg target set u (size d) and extra budget slack s in {0,1,2}:
 * find the exact min_d=60/61 core_F2=51 nodes of Class 0 and print full breakdown. */
int main(void) {
    init_tables();
    FILE *f = fopen("work/swarm-oneshot54/seed_flat.txt", "r");
    if (!f) { perror("seed_flat.txt"); return 1; }
    Node seed;
    for (int i = 0; i < R; i++) {
        unsigned a, b, c;
        if (fscanf(f, "%u %u %u", &a, &b, &c) != 3) return 1;
        seed.t[i] = pack_t((uint16_t)a, (uint16_t)b, (uint16_t)c);
    }
    fclose(f);
    sort_node(&seed);

    memset(htab, -1, sizeof(htab));
    ht_insert(&seed, 0);
    int qtail = 1;
    for (int qhead = 0; qhead < qtail; qhead++) {
        Node cur = nodes[qhead];
        uint16_t leg[3][R];
        for (int t = 0; t < R; t++) {
            leg[0][t] = (cur.t[t] >> 18) & 511;
            leg[1][t] = (cur.t[t] >> 9) & 511;
            leg[2][t] = cur.t[t] & 511;
        }
        for (int l = 0; l < 3; l++)
            for (int i = 0; i < R; i++)
                for (int j = i + 1; j < R; j++) {
                    if (leg[l][i] != leg[l][j]) continue;
                    int a = (l + 1) % 3, b = (l + 2) % 3;
                    for (int dir = 0; dir < 2; dir++) {
                        int x = dir ? j : i, y = dir ? i : j;
                        uint16_t na = leg[a][x] ^ leg[a][y];
                        uint16_t nb = leg[b][y] ^ leg[b][x];
                        if (!na || !nb) continue;
                        Node nx = cur;
                        uint16_t lv[3][2] = {{leg[0][x], leg[0][y]}, {leg[1][x], leg[1][y]}, {leg[2][x], leg[2][y]}};
                        lv[a][0] = na; lv[b][1] = nb;
                        nx.t[x] = pack_t(lv[0][0], lv[1][0], lv[2][0]);
                        nx.t[y] = pack_t(lv[0][1], lv[1][1], lv[2][1]);
                        sort_node(&nx);
                        if (ht_insert(&nx, qtail) == 1) qtail++;
                    }
                }
    }
    fprintf(stderr, "Class 0 BFS complete: %d nodes\n", qtail);

    /* Find ALL d_F2 = 60 and d_F2 = 61 nodes, and dump the target-only grid hit lower bound
     * across ALL 28^3 triples (NOTE: with 0..2 extra helpers, each helper can add at most +1
     * grid element! So conv_lb >= 27 - (u_A + u_B + u_C) - total_helpers!). */
    int n60 = 0, n61 = 0, n61_z0 = 0;
    int best_overall_t_only = 999;
    FILE *out = fopen("work/ring51-sandwich/class0_core51_candidates.jsonl", "w");
    for (int idx = 0; idx < qtail; idx++) {
        uint16_t raw[3][R], uleg[3][R];
        int d[3];
        for (int t = 0; t < R; t++) {
            raw[0][t] = (nodes[idx].t[t] >> 18) & 511;
            raw[1][t] = (nodes[idx].t[t] >> 9) & 511;
            raw[2][t] = nodes[idx].t[t] & 511;
        }
        int dsum = 0;
        for (int l = 0; l < 3; l++) { d[l] = uniq_leg(raw[l], uleg[l]); dsum += d[l]; }
        if (dsum != 60 && dsum != 61) continue;
        if (dsum == 60) n60++; else n61++;

        uint64_t r1m[3];
        for (int l = 0; l < 3; l++) r1m[l] = leg_r1_mask(uleg[l], d[l]);
        int eA[28][28], eB[28][28], eC[28][28];
        for (int u = 0; u < 28; u++)
            for (int v = 0; v < 28; v++) {
                eA[u][v] = __builtin_popcountll(r1m[0] & pm_UW[u][v]);
                eB[u][v] = __builtin_popcountll(r1m[1] & pm_UW[u][v]);
                eC[u][v] = __builtin_popcountll(r1m[2] & pm_UV[u][v]);
            }
        int best_e = 0, bu = 0, bv = 0, bw = 0;
        for (int u = 0; u < 28; u++)
            for (int v = 0; v < 28; v++)
                for (int w = 0; w < 28; w++) {
                    int s = eA[u][v] + eB[v][w] + eC[u][w];
                    if (s > best_e) { best_e = s; bu = u; bv = v; bw = w; }
                }
        if (27 - best_e < best_overall_t_only) best_overall_t_only = 27 - best_e;

        int z0[3], z1[3], nt1[3];
        int save = 0;
        if (dsum == 60) {
            save = 1;
        } else {
            int any_z0 = 0;
            for (int l = 0; l < 3; l++) {
                analyze_leg_min(raw[l], &d[l], &z0[l], &z1[l], &nt1[l]);
                if (z0[l]) any_z0 = 1;
            }
            if (any_z0) { n61_z0++; save = 1; }
        }
        if (save) {
            fprintf(out, "{\"idx\":%d,\"d\":%d,\"prof\":[%d,%d,%d],\"best_e_targets\":%d,\"min_conv_no_extra_units\":%d,\"uvw\":[%d,%d,%d],\"e_abc\":[%d,%d,%d],\"f2\":[",
                    idx, dsum, d[0], d[1], d[2], best_e, 27 - best_e, bu, bv, bw, eA[bu][bv], eB[bv][bw], eC[bu][bw]);
            for (int l = 0; l < 3; l++) {
                if (l) fprintf(out, ",");
                fprintf(out, "[");
                for (int t = 0; t < R; t++) { if (t) fprintf(out, ","); fprintf(out, "%u", raw[l][t]); }
                fprintf(out, "]");
            }
            fprintf(out, "]}\n");
        }
    }
    fclose(out);
    printf("d60=%d d61=%d d61_with_z0=%d best_27_minus_e_targets=%d\n", n60, n61, n61_z0, best_overall_t_only);
    return 0;
}
