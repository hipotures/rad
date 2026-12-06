#!/usr/bin/env python3
"""Track 2 step 2B micro-benchmark (D003): wall-clock latency and FP64 error of bilinear schemes against
the naive algorithm, as generated C compiled with -O3 -march=native.

usage: python3 code/bench_pareto.py oct SCHEME [SCHEME ...]          # scalar octonion products
       python3 code/bench_pareto.py ug N --blocks 4,8,16,32 SCHEME ... # block TRMM U_{N x N} * G_{N x N}

For each scheme the linear forms U, V and the output map W^T are compiled as greedy pair-CSE programs
(code/cse_audit.py), so the generated code performs exactly adds_cse additions (per scalar, or per
block entry). The naive reference uses the structure constants (octonions: 64 products; ug: one
block product per (i <= j, k)). In block mode every scalar becomes a k x k block and every product a
k x k GEMM (the same plain i-p-j kernel for the scheme and the reference).

Timing is the best of 5 repetitions on uniform [-1, 1] inputs. The error is max |C - C_ref| / max |C_ref|,
where C_ref is the naive algorithm in long double. Pin the run to an idle core (taskset) for stable numbers.
Build files go to work/bench/.
"""
from __future__ import annotations

import argparse
import subprocess
import sys
from fractions import Fraction
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cse_audit  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "work" / "bench"


def cd_mul(x, y):
    n = len(x)
    if n == 1:
        return [x[0] * y[0]]
    h = n // 2
    a, b, c, d = x[:h], x[h:], y[:h], y[h:]
    conj = lambda v: [t if i == 0 else -t for i, t in enumerate(v)]  # noqa: E731
    ac, db = cd_mul(a, c), cd_mul(conj(d), b)
    da, bc = cd_mul(d, a), cd_mul(b, conj(c))
    return [p - q for p, q in zip(ac, db)] + [p + q for p, q in zip(da, bc)]


def oct_table():
    e = lambda i: [int(k == i) for k in range(8)]  # noqa: E731
    return [(i, j, k, v) for i in range(8) for j in range(8) for k, v in enumerate(cd_mul(e(i), e(j))) if v]


def sym_idx(n, i, j):
    lo, hi = min(i, j), max(i, j)
    return lo * (2 * n - lo - 1) // 2 + hi


def ug_table(n):
    return [(sym_idx(n, i, j), j * n + k, i * n + k, 1) for i in range(n) for j in range(i, n) for k in range(n)]


def gt_table(n):
    return [(i * n + j, k * n + j, sym_idx(n, i, k), 1) for i in range(n) for k in range(i, n) for j in range(n)]


def cse_program(mat, ncols):
    """Best greedy pair-CSE program for the rows of mat: (temps, rows) with temps t = x_i + q x_j."""
    orig = cse_audit.rows_of(mat)
    best = None
    for order in range(4):
        adds, temps, rows = cse_audit.greedy_cse(orig, ncols, order)
        if not cse_audit.check_cse(orig, ncols, temps, rows):
            raise RuntimeError("CSE program does not reproduce the matrix")
        if best is None or adds < best[0]:
            best = (adds, temps, rows)
    return best


def cnum(q: Fraction) -> str:
    return f"{q.numerator}.0" if q.denominator == 1 else f"({q.numerator}.0/{q.denominator}.0)"


def lin_terms(row):
    """Row dict {col: coef} -> list of (col, coef) sorted, first term positive if possible."""
    items = sorted(row.items(), key=lambda kv: (kv[1] < 0, kv[0]))
    return items


def emit_scalar(name, scheme):
    """Straight-line scalar function c = scheme(a, b) for one product (octonions)."""
    U, V, WT, dA, dB, dC, R = scheme
    out = [f"static inline void {name}(const double *restrict a, const double *restrict b, double *restrict c) {{"]
    for tag, mat, ncols, src in (("x", U, dA, "a"), ("y", V, dB, "b")):
        _, temps, rows = cse_program(mat, ncols)
        nm = lambda i, ncols=ncols, tag=tag, src=src: f"{src}[{i}]" if i < ncols else f"{tag}t{i}"  # noqa: E731
        for t, (i, j, q) in enumerate(temps):
            out.append(f"  const double {tag}t{ncols + t} = {nm(i)} + {cnum(q)} * {nm(j)};")
        for r, row in enumerate(rows):
            out.append(f"  const double {tag}{r} = {expr(row, nm)};")
    for r in range(R):
        out.append(f"  const double m{r} = x{r} * y{r};")
    _, temps, rows = cse_program(WT, R)
    nm = lambda i: f"m{i}" if i < R else f"mt{i}"  # noqa: E731
    for t, (i, j, q) in enumerate(temps):
        out.append(f"  const double mt{R + t} = {nm(i)} + {cnum(q)} * {nm(j)};")
    for k, row in enumerate(rows):
        out.append(f"  c[{k}] = {expr(row, nm) if row else '0.0'};")
    out.append("}")
    return "\n".join(out)


def expr(row, nm):
    parts = []
    for col, q in lin_terms(row):
        if q == 1:
            s = f"+ {nm(col)}"
        elif q == -1:
            s = f"- {nm(col)}"
        elif q > 0:
            s = f"+ {cnum(q)} * {nm(col)}"
        else:
            s = f"- {cnum(-q)} * {nm(col)}"
        parts.append(s)
    e = " ".join(parts)
    return e[2:] if e.startswith("+ ") else ("-" + e[2:] if e.startswith("- ") else e)


def emit_block(name, scheme, stream=False):
    """Block function: blocks are K*K doubles; products use gemm_acc. stream=True scatters every
    product into the outputs at once (no W-side CSE, one product buffer: cache-friendly)."""
    U, V, WT, dA, dB, dC, R = scheme
    out = [f"static void {name}(double *const *a, double *const *b, double *const *c, double *ws) {{",
           "  double *x, *y; size_t off = 0;"]
    progs = {}
    for tag, mat, ncols in (("x", U, dA), ("y", V, dB)):
        progs[tag] = cse_program(mat, ncols)
    progs["m"] = cse_program(WT, R)
    nt = {t: len(progs[t][1]) for t in progs}
    out.append(f"  double *xt[{max(1, nt['x'])}], *yt[{max(1, nt['y'])}], *mt[{max(1, nt['m'])}], *mm[{R}];")
    out.append(f"  for (int i = 0; i < {nt['x']}; ++i) {{ xt[i] = ws + off; off += KK; }}")
    out.append(f"  for (int i = 0; i < {nt['y']}; ++i) {{ yt[i] = ws + off; off += KK; }}")
    out.append(f"  for (int i = 0; i < {nt['m']}; ++i) {{ mt[i] = ws + off; off += KK; }}")
    out.append(f"  for (int i = 0; i < {R}; ++i) {{ mm[i] = ws + off; off += KK; }}")
    out.append("  x = ws + off; off += KK; y = ws + off; off += KK;")
    for tag, src, ncols in (("x", "a", dA), ("y", "b", dB)):
        _, temps, rows = progs[tag]
        nm = lambda i, ncols=ncols, tag=tag, src=src: f"{src}[{i}]" if i < ncols else f"{tag}t[{i - ncols}]"  # noqa: E731
        for t, (i, j, q) in enumerate(temps):
            out.append(f"  lin2({tag}t[{t}], {nm(i)}, 1.0, {nm(j)}, {cnum(q)});")
        progs[tag] = (rows, nm)
    xrows, xnm = progs["x"]
    yrows, ynm = progs["y"]
    if stream:
        out.append(f"  for (int k = 0; k < {dC}; ++k) zero(c[k]);")
        for r in range(R):
            out.append(block_comb("x", xrows[r], xnm))
            out.append(block_comb("y", yrows[r], ynm))
            out.append("  zero(mm[0]); gemm_acc(mm[0], x, y);")
            for k in range(dC):
                q = WT[k][r]
                if q:
                    out.append(f"  axpy(c[{k}], mm[0], {cnum(Fraction(q))});")
        out.append("}")
        return "\n".join(out)
    for r in range(R):
        out.append(block_comb("x", xrows[r], xnm))
        out.append(block_comb("y", yrows[r], ynm))
        out.append(f"  zero(mm[{r}]); gemm_acc(mm[{r}], x, y);")
    _, temps, rows = progs["m"]
    nm = lambda i: f"mm[{i}]" if i < R else f"mt[{i - R}]"  # noqa: E731
    for t, (i, j, q) in enumerate(temps):
        out.append(f"  lin2(mt[{t}], {nm(i)}, 1.0, {nm(j)}, {cnum(q)});")
    for k, row in enumerate(rows):
        out.append(block_comb(f"c[{k}]", row, nm))
    out.append("}")
    return "\n".join(out)


def block_comb(dst, row, nm):
    items = lin_terms(row)
    if not items:
        return f"  zero({dst});"
    (c0, q0), rest = items[0], items[1:]
    s = [f"  scal({dst}, {nm(c0)}, {cnum(q0)});"]
    for col, q in rest:
        s.append(f"  axpy({dst}, {nm(col)}, {cnum(q)});")
    return "\n".join(s)


C_COMMON = r"""
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
static double now(void) { struct timespec t; clock_gettime(CLOCK_MONOTONIC, &t); return t.tv_sec + 1e-9 * t.tv_nsec; }
static unsigned long long rs = 0x9E3779B97F4A7C15ULL;
static double urand(void) { rs ^= rs << 13; rs ^= rs >> 7; rs ^= rs << 17; return (double)(rs >> 11) / 9007199254740992.0 * 2.0 - 1.0; }
"""


def load(path):
    shape, terms = cse_audit.parse_scheme(Path(path))
    R = len(terms)
    U = [list(t[0]) for t in terms]
    V = [list(t[1]) for t in terms]
    dC = len(terms[0][2])
    WT = [[terms[r][2][k] for r in range(R)] for k in range(dC)]
    return (U, V, WT, len(U[0]), len(V[0]), dC, R)


def run_c(src: str, tag: str) -> str:
    OUT.mkdir(parents=True, exist_ok=True)
    cf, exe = OUT / f"{tag}.c", OUT / tag
    cf.write_text(src, encoding="utf-8")
    subprocess.run(["gcc", "-O3", "-march=native", "-o", str(exe), str(cf), "-lm"], check=True)
    return subprocess.run([str(exe)], check=True, capture_output=True, text=True).stdout


def bench_oct(paths):
    table = oct_table()
    funcs, names = [], []
    for idx, p in enumerate(paths):
        s = load(p)
        assert (s[3], s[4], s[5]) == (8, 8, 8), f"{p}: not an octonion scheme"
        funcs.append(emit_scalar(f"sch{idx}", s))
        names.append((Path(p).name, s[6]))
    naive = ["static inline void naive(const double *restrict a, const double *restrict b, double *restrict c) {",
             "  for (int k = 0; k < 8; ++k) c[k] = 0.0;"]
    naive += [f"  c[{k}] {'+' if v > 0 else '-'}= a[{i}] * b[{j}];" for i, j, k, v in table]
    naive.append("}")
    ref = ["static void ref(const double *a, const double *b, long double *c) {",
           "  for (int k = 0; k < 8; ++k) c[k] = 0.0L;"]
    ref += [f"  c[{k}] {'+' if v > 0 else '-'}= (long double)a[{i}] * b[{j}];" for i, j, k, v in table]
    ref.append("}")
    calls = [("naive", "naive", 64)] + [(f"sch{i}", n, r) for i, (n, r) in enumerate(names)]
    body = [C_COMMON, "\n".join(naive), "\n".join(ref)] + funcs + [r"""
#define N 4096
static double A[N][8], B[N][8], C[N][8];
static long double CR[N][8];
typedef void (*fn)(const double *restrict, const double *restrict, double *restrict);
static void bench(const char *name, int muls, fn f) {
  double best = 1e30;
  for (int rep = 0; rep < 5; ++rep) {
    double t0 = now(); int it = 0;
    do { for (int i = 0; i < N; ++i) f(A[i], B[i], C[i]); ++it; } while (now() - t0 < 0.05);
    double dt = (now() - t0) / ((double)it * N);
    if (dt < best) best = dt;
  }
  double err = 0, mx = 0;
  for (int i = 0; i < N; ++i) for (int k = 0; k < 8; ++k) {
    double d = fabs((double)(C[i][k] - CR[i][k])); if (d > err) err = d;
    double m = fabs((double)CR[i][k]); if (m > mx) mx = m;
  }
  printf("%s\t%d\t%.2f\t%.3e\n", name, muls, best * 1e9, err / mx);
}
int main(void) {
  for (int i = 0; i < N; ++i) { for (int k = 0; k < 8; ++k) { A[i][k] = urand(); B[i][k] = urand(); } ref(A[i], B[i], CR[i]); }
"""]
    for fn, label, muls in calls:
        body.append(f'  bench("{label}", {muls}, {fn});')
    body.append("  return 0;\n}\n")
    out = run_c("\n".join(body), "bench_oct")
    print("| scheme | mults | ns / product | rel. error (FP64) |\n|---|---|---|---|")
    for line in out.strip().splitlines():
        n, m, t, e = line.split("\t")
        print(f"| {n} | {m} | {t} | {e} |")


AVX2_GEMM_C = r"""
#include <immintrin.h>
static void zero(double *restrict d) { memset(d, 0, sizeof(double) * KK); }
static void scal(double *restrict d, const double *restrict s, double q) {
  if (q == 1.0) { memcpy(d, s, sizeof(double) * KK); return; }
  for (int i = 0; i < KK; ++i) d[i] = q * s[i];
}
static void axpy(double *restrict d, const double *restrict s, double q) {
  if (q == 1.0) { for (int i = 0; i < KK; ++i) d[i] += s[i]; return; }
  if (q == -1.0) { for (int i = 0; i < KK; ++i) d[i] -= s[i]; return; }
  for (int i = 0; i < KK; ++i) d[i] += q * s[i];
}
static void lin2(double *restrict d, const double *restrict s, double p, const double *restrict t, double q) {
  if (p == 1.0 && q == 1.0) { for (int i = 0; i < KK; ++i) d[i] = s[i] + t[i]; return; }
  if (p == 1.0 && q == -1.0) { for (int i = 0; i < KK; ++i) d[i] = s[i] - t[i]; return; }
  for (int i = 0; i < KK; ++i) d[i] = p * s[i] + q * t[i];
}
static void gemm_acc(double *restrict c, const double *restrict a, const double *restrict b) {
  const int PB = 64;
  for (int p0 = 0; p0 < K; p0 += PB) {
    int p1 = p0 + PB < K ? p0 + PB : K;
    for (int i = 0; i < K; i += 4) {
      for (int j = 0; j < K; j += 8) {
        __m256d c00 = _mm256_loadu_pd(&c[(i + 0) * K + j + 0]), c01 = _mm256_loadu_pd(&c[(i + 0) * K + j + 4]);
        __m256d c10 = _mm256_loadu_pd(&c[(i + 1) * K + j + 0]), c11 = _mm256_loadu_pd(&c[(i + 1) * K + j + 4]);
        __m256d c20 = _mm256_loadu_pd(&c[(i + 2) * K + j + 0]), c21 = _mm256_loadu_pd(&c[(i + 2) * K + j + 4]);
        __m256d c30 = _mm256_loadu_pd(&c[(i + 3) * K + j + 0]), c31 = _mm256_loadu_pd(&c[(i + 3) * K + j + 4]);
        for (int p = p0; p < p1; ++p) {
          __m256d b0 = _mm256_loadu_pd(&b[p * K + j + 0]);
          __m256d b1 = _mm256_loadu_pd(&b[p * K + j + 4]);
          __m256d a0 = _mm256_broadcast_sd(&a[(i + 0) * K + p]);
          c00 = _mm256_fmadd_pd(a0, b0, c00); c01 = _mm256_fmadd_pd(a0, b1, c01);
          __m256d a1 = _mm256_broadcast_sd(&a[(i + 1) * K + p]);
          c10 = _mm256_fmadd_pd(a1, b0, c10); c11 = _mm256_fmadd_pd(a1, b1, c11);
          __m256d a2 = _mm256_broadcast_sd(&a[(i + 2) * K + p]);
          c20 = _mm256_fmadd_pd(a2, b0, c20); c21 = _mm256_fmadd_pd(a2, b1, c21);
          __m256d a3 = _mm256_broadcast_sd(&a[(i + 3) * K + p]);
          c30 = _mm256_fmadd_pd(a3, b0, c30); c31 = _mm256_fmadd_pd(a3, b1, c31);
        }
        _mm256_storeu_pd(&c[(i + 0) * K + j + 0], c00); _mm256_storeu_pd(&c[(i + 0) * K + j + 4], c01);
        _mm256_storeu_pd(&c[(i + 1) * K + j + 0], c10); _mm256_storeu_pd(&c[(i + 1) * K + j + 4], c11);
        _mm256_storeu_pd(&c[(i + 2) * K + j + 0], c20); _mm256_storeu_pd(&c[(i + 2) * K + j + 4], c21);
        _mm256_storeu_pd(&c[(i + 3) * K + j + 0], c30); _mm256_storeu_pd(&c[(i + 3) * K + j + 4], c31);
      }
    }
  }
}
"""

PLAIN_GEMM_C = r"""
static void zero(double *restrict d) { memset(d, 0, sizeof(double) * KK); }
static void scal(double *restrict d, const double *restrict s, double q) { for (int i = 0; i < KK; ++i) d[i] = q * s[i]; }
static void axpy(double *restrict d, const double *restrict s, double q) { for (int i = 0; i < KK; ++i) d[i] += q * s[i]; }
static void lin2(double *restrict d, const double *restrict s, double p, const double *restrict t, double q) { for (int i = 0; i < KK; ++i) d[i] = p * s[i] + q * t[i]; }
static void gemm_acc(double *restrict c, const double *restrict a, const double *restrict b) {
  for (int i = 0; i < K; ++i) for (int p = 0; p < K; ++p) { const double s = a[i * K + p]; for (int j = 0; j < K; ++j) c[i * K + j] += s * b[p * K + j]; }
}
"""


def bench_block(kind, n, blocks, paths, kernel="plain", include_stream=False):
    table = ug_table(n) if kind == "ug" else gt_table(n)
    dA, dB, dC = (n * (n + 1) // 2, n * n, n * n) if kind == "ug" else (n * n, n * n, n * (n + 1) // 2)
    rows = []
    for k in blocks:
        if kernel == "avx2" and k % 8 != 0:
            raise ValueError(f"--kernel avx2 requires k divisible by 8 (got {k})")
        funcs, labels = [], []
        for idx, p in enumerate(paths):
            s = load(p)
            assert (s[3], s[4], s[5]) == (dA, dB, dC), f"{p}: not a {kind}{n} scheme"
            funcs.append(emit_block(f"sch{idx}", s))
            if include_stream:
                funcs.append(emit_block(f"str{idx}", s, stream=True))
            labels.append((Path(p).name, s[6]))
        naive = ["static void naive(double *const *a, double *const *b, double *const *c, double *ws) {",
                 "  (void)ws;", f"  for (int k = 0; k < {dC}; ++k) zero(c[k]);"]
        naive += [f"  gemm_acc(c[{kk}], a[{i}], b[{j}]);" for i, j, kk, _ in table]
        naive.append("}")
        src = [C_COMMON, f"#define K {k}\n#define KK (K * K)", AVX2_GEMM_C if kernel == "avx2" else PLAIN_GEMM_C, "\n".join(naive)] + funcs + [f"""
#define DA {dA}
#define DB {dB}
#define DC {dC}
static int tab[][3] = {{{", ".join("{%d,%d,%d}" % (i, j, kk) for i, j, kk, _ in table)}}};
typedef void (*fn)(double *const *, double *const *, double *const *, double *);
static double *A[DA], *B[DB], *C[DC];
static long double *CR[DC];
static double *WS;
static void bench(const char *name, int muls, fn f) {{
  double best = 1e30;
  for (int rep = 0; rep < 5; ++rep) {{
    double t0 = now(); int it = 0;
    do {{ f(A, B, C, WS); ++it; }} while (now() - t0 < 0.08);
    double dt = (now() - t0) / it;
    if (dt < best) best = dt;
  }}
  double err = 0, mx = 0;
  for (int c = 0; c < DC; ++c) for (int i = 0; i < KK; ++i) {{
    double d = fabs((double)(C[c][i] - CR[c][i])); if (d > err) err = d;
    double m = fabs((double)CR[c][i]); if (m > mx) mx = m;
  }}
  double gflops = (2.0 * {len(table)} * (double)K * (double)K * (double)K) / (best * 1e9);
  printf("%s\\t%d\\t%.3f\\t%.2f\\t%.3e\\n", name, muls, best * 1e6, gflops, err / mx);
}}
int main(void) {{
  for (int i = 0; i < DA; ++i) {{ A[i] = malloc(sizeof(double) * KK); for (int t = 0; t < KK; ++t) A[i][t] = urand(); }}
  for (int i = 0; i < DB; ++i) {{ B[i] = malloc(sizeof(double) * KK); for (int t = 0; t < KK; ++t) B[i][t] = urand(); }}
  for (int i = 0; i < DC; ++i) {{ C[i] = malloc(sizeof(double) * KK); CR[i] = calloc(KK, sizeof(long double)); }}
  WS = malloc(sizeof(double) * KK * 4096);
  for (unsigned e = 0; e < sizeof tab / sizeof tab[0]; ++e) {{
    const double *a = A[tab[e][0]], *b = B[tab[e][1]]; long double *c = CR[tab[e][2]];
    for (int i = 0; i < K; ++i) for (int p = 0; p < K; ++p) for (int j = 0; j < K; ++j) c[i * K + j] += (long double)a[i * K + p] * b[p * K + j];
  }}
  bench("naive", {len(table)}, naive);
"""]
        for idx, (label, r) in enumerate(labels):
            src.append(f'  bench("{label}", {r}, sch{idx});')
            if include_stream:
                src.append(f'  bench("{label} (stream)", {r}, str{idx});')
        src.append("  return 0;\n}\n")
        out = run_c("\n".join(src), f"bench_{kind}{n}_{kernel}_k{k}")
        for line in out.strip().splitlines():
            rows.append((k, *line.split("\t")))
    print("| block k | scheme | block mults | us / product | eff. GFLOP/s | rel. error (FP64) |\n|---|---|---|---|---|---|")
    for k, name, m, t, gf, e in rows:
        print(f"| {k} | {name} | {m} | {t} | {gf} | {e} |")


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("kind", choices=["oct", "ug", "gt"])
    ap.add_argument("rest", nargs="+")
    ap.add_argument("--blocks", default="4,8,16,32,64")
    ap.add_argument("--kernel", choices=["plain", "avx2"], default="plain")
    ap.add_argument("--stream", action="store_true")
    args = ap.parse_args()
    if args.kind == "oct":
        bench_oct(args.rest)
    else:
        n = int(args.rest[0])
        bench_block(args.kind, n, [int(b) for b in args.blocks.split(",")], args.rest[1:], args.kernel, args.stream)
    return 0


if __name__ == "__main__":
    sys.exit(main())
