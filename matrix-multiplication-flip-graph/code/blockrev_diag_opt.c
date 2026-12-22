#include <stdio.h>
#include <stdlib.h>
#include <stdint.h>
#include <string.h>
#include <time.h>

// Exact Z_T ({-1, 0, +1}) flip-graph walk maximizing block-rev diagonal factors!
// Guarantees 100% exact equality over Z (and pure Z_T) on every single step!
#define MAXR 70
#define MAXD 26

static int R, da, db, dc, is_ul;
static int8_t u[MAXR][MAXD], v[MAXR][MAXD], w[MAXR][MAXD];
static int8_t bu[MAXR][MAXD], bv[MAXR][MAXD], bw[MAXR][MAXD];
static int is_diag[MAXD];

static uint64_t rng_s = 0x9e3779b97f4a7c15ULL;
static inline uint64_t xs(void) {
    uint64_t x = rng_s; x ^= x << 13; x ^= x >> 7; x ^= x << 17; return rng_s = x;
}

static inline int is_pure_diag(const int8_t *a, int d) {
    int nz = 0;
    for (int i = 0; i < d; i++) if (a[i]) { if (!is_diag[i]) return 0; nz = 1; }
    return nz;
}

static int score_cost(void) {
    int cost = 0;
    for (int i = 0; i < R; i++) {
        int ud = is_pure_diag(u[i], da);
        int vd = is_ul ? is_pure_diag(v[i], db) : 0;
        if (ud && vd) cost += 5;
        else if (ud || vd) cost += 6;
        else cost += 7;
    }
    return cost;
}

static int prop_zt(const int8_t *a, const int8_t *b, int d) {
    int c = 0;
    for (int i = 0; i < d; i++) {
        if (b[i] == 0) { if (a[i] != 0) return 0; }
        else {
            if (a[i] == 0) return 0;
            int ci = a[i] * b[i];
            if (c == 0) c = ci;
            else if (c != ci) return 0;
        }
    }
    return c;
}

// Check if adding/subtracting s*src to dst stays strictly in {-1, 0, +1}
static inline int fits_zt(const int8_t *dst, const int8_t *src, int s, int d) {
    for (int i = 0; i < d; i++) {
        int val = dst[i] + s * src[i];
        if (val > 1 || val < -1) return 0;
    }
    return 1;
}

static inline int is_zero(const int8_t *a, int d) {
    for (int i = 0; i < d; i++) if (a[i]) return 0;
    return 1;
}

static void save_best(const char *out_path, const char *hdr_line) {
    FILE *f = fopen(out_path, "w");
    if (!f) { perror("fopen out"); return; }
    fprintf(f, "%s\n", hdr_line);
    for (int i = 0; i < R; i++) {
        fprintf(f, "%d: ", i);
        for (int k = 0; k < da; k++) fputc(bu[i][k]==1?'+':(bu[i][k]==-1?'-':'0'), f);
        fputc(' ', f);
        for (int k = 0; k < db; k++) fputc(bv[i][k]==1?'+':(bv[i][k]==-1?'-':'0'), f);
        fputc(' ', f);
        for (int k = 0; k < dc; k++) fputc(bw[i][k]==1?'+':(bw[i][k]==-1?'-':'0'), f);
        fputc('\n', f);
    }
    fclose(f);
}

int main(int argc, char **argv) {
    if (argc < 6) { fprintf(stderr, "usage: %s IN.scheme.txt IS_UL STEPS SEED OUT.scheme.txt\n", argv[0]); return 1; }
    is_ul = atoi(argv[2]);
    long steps = atol(argv[3]);
    rng_s = strtoull(argv[4], NULL, 10) * 0xbf58476d1ce4e5b9ULL + 17ULL;
    // Diag indices in 5x5 upper triangular: (0,0)=0, (1,1)=5, (2,2)=9, (3,3)=12, (4,4)=14
    int diag5[5] = {0, 5, 9, 12, 14};
    for (int i = 0; i < 5; i++) is_diag[diag5[i]] = 1;

    FILE *f = fopen(argv[1], "r");
    if (!f) { perror("fopen"); return 1; }
    char line[512], fmt[64] = "";
    R = 0;
    while (fgets(line, sizeof(line), f)) {
        char *p = line;
        while (*p == ' ' || *p == '\t') p++;
        if (*p == '#' || *p == '\n' || *p == '\r' || *p == 0) continue;
        if (strncmp(p, "shape=", 6) == 0) { sscanf(p + 6, "%63s", fmt); continue; }
        char *colon = strchr(p, ':');
        if (colon) p = colon + 1;
        char sa[64], sb[64], sc[64];
        if (sscanf(p, "%63s %63s %63s", sa, sb, sc) != 3) continue;
        da = strlen(sa); db = strlen(sb); dc = strlen(sc);
        for (int k = 0; k < da; k++) u[R][k] = sa[k]=='+'?1:(sa[k]=='-'?-1:0);
        for (int k = 0; k < db; k++) v[R][k] = sb[k]=='+'?1:(sb[k]=='-'?-1:0);
        for (int k = 0; k < dc; k++) w[R][k] = sc[k]=='+'?1:(sc[k]=='-'?-1:0);
        R++;
    }
    fclose(f);

    int best = score_cost();
    int cur = best;
    int start = best;
    memcpy(bu, u, sizeof(u)); memcpy(bv, v, sizeof(v)); memcpy(bw, w, sizeof(w));
    char hdr[256];
    snprintf(hdr, sizeof(hdr), "# name=blockrev_opt\n# field=ZT\nshape=%s", fmt);

    // Maintain list of Z_T flip pairs (mode, i, j, coeff) — refresh on accept
    int fi[4000], fj[4000], fm[4000], fc[4000], nf = 0;
    int8_t (*arrs[3])[MAXD] = {u, v, w};
    int dims[3] = {da, db, dc};
    int dirty = 1;
    int8_t tmp1[MAXD], tmp2[MAXD];
    for (long st = 0; st < steps; st++) {
        if (dirty) {
            nf = 0;
            for (int m = 0; m < 3; m++) {
                int d = dims[m];
                for (int i = 0; i < R; i++) {
                    for (int j = i + 1; j < R; j++) {
                        int c = prop_zt(arrs[m][i], arrs[m][j], d);
                        if (c && nf < 4000) {
                            fm[nf] = m; fi[nf] = i; fj[nf] = j; fc[nf] = c; nf++;
                        }
                    }
                }
            }
            dirty = 0;
            if (nf == 0) break;
        }
        int idx = xs() % nf;
        int m = fm[idx], i = fi[idx], j = fj[idx], c = fc[idx];
        // Flip on mode m:
        // Pick second mode m2 != m, third m3 != m, m2
        int m2 = (m + 1 + (xs() & 1)) % 3;
        int m3 = 3 - m - m2;
        int dir = xs() & 1; // 0: update (i in m2, j in m3), 1: update (j in m2, i in m3)
        int a = dir ? j : i;
        int b = dir ? i : j;
        // Exact algebraic identity:
        //   c * X_b * Y_a * Z_a + X_b * Y_b * Z_b
        //   = X_b * Y_a * (Z_a + s Z_b) + X_b * (Y_b - s*c Y_a) * Z_b   (Wait: check sign!)
        //   Check: X_a = c * X_b.
        //     X_a*Y_a*Z_a + X_b*Y_b*Z_b = X_b * (c*Y_a*Z_a + Y_b*Z_b)
        //     Set Z_a' = Z_a + t*Z_b (t in {-1,+1}), Y_b' = Y_b - t*c*Y_a:
        //     X_b*(c*Y_a*(Z_a + t*Z_b) + (Y_b - t*c*Y_a)*Z_b) = X_b*(c*Y_a*Z_a + Y_b*Z_b)  EXACT!
        //   For dir=1 (swap a,b): X_b = c * X_a (since c in {-1,+1}, 1/c = c!), identical formula!
        int t = (xs() & 1) ? 1 : -1;
        int sc_m2 = -t * c;
        int sc_m3 = t;
        int8_t *y_b = arrs[m2][b], *y_a = arrs[m2][a];
        int8_t *z_a = arrs[m3][a], *z_b = arrs[m3][b];
        int d2 = dims[m2], d3 = dims[m3];
        if (!fits_zt(y_b, y_a, sc_m2, d2) || !fits_zt(z_a, z_b, sc_m3, d3)) continue;
        // Apply tentatively
        for (int k = 0; k < d2; k++) tmp1[k] = y_b[k] + sc_m2 * y_a[k];
        for (int k = 0; k < d3; k++) tmp2[k] = z_a[k] + sc_m3 * z_b[k];
        if (is_zero(tmp1, d2) || is_zero(tmp2, d3)) continue;
        int8_t old_yb[MAXD], old_za[MAXD];
        memcpy(old_yb, y_b, d2); memcpy(old_za, z_a, d3);
        memcpy(y_b, tmp1, d2); memcpy(z_a, tmp2, d3);
        int nc = score_cost();
        // Simulated-annealing-like acceptance: allow +0 freely, +1 with small prob, always accept <
        int accept = 0;
        if (nc <= cur) accept = 1;
        else if (nc == cur + 1 && (xs() % 8 == 0)) accept = 1;
        else if (nc == cur + 2 && (xs() % 40 == 0)) accept = 1;
        else if (nc <= best + 4 && (xs() % 200 == 0)) accept = 1;
        if (accept) {
            cur = nc;
            dirty = 1;
            if (nc < best) {
                best = nc;
                memcpy(bu, u, sizeof(u)); memcpy(bv, v, sizeof(v)); memcpy(bw, w, sizeof(w));
                save_best(argv[5], hdr);
                printf("NEW BEST st=%ld cost=%d (delta=%d)\n", st, best, best - start);
                fflush(stdout);
            }
        } else {
            memcpy(y_b, old_yb, d2); memcpy(z_a, old_za, d3);
        }
    }
    printf("DONE %s: start=%d best=%d delta=%d\n", argv[1], start, best, best - start);
    return 0;
}
