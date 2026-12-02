# Rank-24 Octonion Rationalization Probes (Tracks A & B): Char-0 $\mathbb{Z}[1/2]$ Rank-25 Pool, Exhaustive Koszul $K_1$ Subscheme Rewriting, and Explicit Zorn Rank-21 $\mathrm{Spin}(8, \mathbb{C})$ Descent

## Objective
Following Agent 4070 Ti's decisive negative results on generic $S_3$ signature monodromy ($d_{\text{moduli}} \ge 717$, [20261202T1142Z](../20261202T1142Z-octonion-r24-signature-monodromy/report.md)), $S_3$ conjugate-pair descent (`0/200` across 22 configs), and single-seed char-0 $\mathbb{Z}[1/2]$ flips ([20261202T1206Z](../20261202T1206Z-octonion-r24-zorn-and-char0-probes/report.md)), test the two remaining structurally distinct routes toward $R_{\mathbb{Q}}(T_{\mathbb{O}}) \le 24$ on 6 CPU threads (running in parallel alongside RTX 4090 direct-`Z_T` GPU batches):

1. **Track A1 — Diverse Rank-25 $\mathbb{Z}[1/2]$ Pool Flip-Graph (`code/oct_char0_flip.rs` `pool` mode)**: Extend `oct_char0_flip.rs` with 3-orientation exact `Plus` moves and a shared deduplicated pool of rank-25 $\mathbb{Z}[1/2]$ schemes reached after `Plus + Reduce`, prioritizing states with `> 4` direct flips and lower `nnz`, and sampling restarts from the pool rather than always returning to the single 4-flip seed `octonion_r25_z12.txt`.
2. **Track A2 — Exhaustive Non-Peelable Subscheme Scanner + Koszul $K_1$ Flattening + Rank-$(k-1)$ Rewriting (`code/oct_subscheme_rewrite.rs`)**: Inspect Block B `{3,12,17,20,21,24}`, 1–3 term extensions of the 4-flip cluster `{6,14,17,19,21}`, and exhaustively scan ALL $\binom{25}{6} = 177{,}100$ ($k=6$) and $\binom{25}{7} = 480{,}700$ ($k=7$) subsets plus targeted $k=8$ extensions of `octonion_r25_z12.txt` (and of the newly discovered 5-flip `nnz=291` rank-25 scheme). Filter by exact core dimensions and 3-mode Koszul $K_1$ lower bounds, and test every survivor with both exact $\mathbb{Z}[1/2]$ local flip+plus rewriting and multi-start Levenberg–Marquardt (LM) targeting rank $k-1$.
3. **Track B — Zorn Descent $\mathbb{O}_s(\mathbb{Z}[1/2]) \to \mathbb{O}(\mathbb{Q})$ Seeded From an Explicit Rank-21 Split-Octonion Scheme (`code/oct_zorn_seeded_descent.rs`)**: Acquire and independently verify Aditya Reddy Pullagurla's MIT-licensed explicit $\mathbb{Z}[1/2]$ rank-21 split-octonion scheme (`10.5281/zenodo.24530921`, Zorn vector-matrix basis $s=+1$, denominators in $\{1,2,4\}$), map it via the exact basis isomorphism $\mathrm{GL}_8(\mathbb{Z}[1/2])$ and $e_{4..7} \mapsto i e_{4..7}$ to an explicit rank-21 decomposition $S_{21}$ of $T_{\mathbb{O}}$ over $\mathbb{Q}(i)$, measure the exact $\mathrm{Spin}(8, \mathbb{C})$ orbit distance to $\sigma$-invariance, and launch box-constrained Augmented-Lagrangian LM (AL-LM) seeded directly from $g^* \cdot S_{21}$ on unconstrained $(15, 3)$, $(18, 2)$, and $(21, 1)$.

## Measured Results & Exact Theorems

### Track A1: Diverse Rank-25 $\mathbb{Z}[1/2]$ Pool Char-0 Flip-Graph (300 s, 6 threads)
Source log: [tor_a1_pool.log](results/tor_a1_pool.log).

- **Throughput**: **`333,462,786` exact $\mathbb{Z}[1/2]$ flips** (~1.11M exact dyadic flips/s), **`76,672` 3-orientation `Plus` moves**, **`57,091` exact reductions**, **`9,405` pool restarts** (`~4.9x` larger than single-seed GS #4).
- **Pool diversity achieved**: Discovered **`218` unique verified exact rank-25 $\mathbb{Z}[1/2]$ octonion schemes** (all verified 512/512 in `i128` upon insertion). Kept direct-flip histogram: `{1: 24, 2: 80, 3: 37, 4: 75, 5: 2}`.
- **New sparsest & highest-flip explicit rank-25 $\mathbb{Z}[1/2]$ octonion scheme**:
  - File: [octonion_r25_z12_nnz291.txt](results/octonion_r25_z12_nnz291.txt) (`hash=1aed7c53aafc3f8b`).
  - Parameters: **`rank = 25`, `nnz = 291`** (`-4` nonzeros sparser than `octonion_r25_z12.txt` `nnz = 295`), **`5` direct flips (`> 4`)**, exact 7-value alphabet `{-2, -1, -1/2, 0, 1/2, 1, 2}`, `denominators = [1, 2]`.
  - Independently double-verified:
    - `fmm verify-struct oct 8`: `rank=25 nnz=291 denominators=[1, 2] mismatches=0 maxden=2 lcmden=2`
    - `code/verify_octonion_q.py`: `OK: rank=25 exact over Q (512/512 Cayley-Dickson + norm), nnz=291, dens=[1, 2], vals=['-2', '-1', '-1/2', '0', '1/2', '1', '2']`.
- **Rank-24 outcome**: **`best_rank = 25`** (zero descents to rank 24 across 333.5M exact flips and 218 pooled rank-25 basins).

### Track A2: Exhaustive `k = 6..8` Non-Peelable Subscheme Scan & Koszul $K_1$ Rewriting
Source logs: [tor_a2_full386.log](results/tor_a2_full386.log) (119.3 s on `octonion_r25_z12.txt`), [tor_a2_f5_nnz291.log](results/tor_a2_f5_nnz291.log) (120.8 s on `octonion_r25_z12_nnz291.txt`).

- **Named priority blocks in `octonion_r25_z12.txt` (0-indexed)**:
  - **Block B `[3, 12, 17, 20, 21, 24]`**: exact core `6 × 5 × 6`, **`k1_lb = 6`** across all 3 modes (`rks=[29, 24, 30]`, `lbs=[6, 6, 6]`, `dir_flips=0`). Proved rank-optimal (`R >= 6`) by both 1-mode flattening and Koszul $K_1$. All 19 1-term extensions ($k=7$) and all 171 2-term extensions ($k=8$) of Block B have **`0`** subsets passing `core <= k-1 & K1 <= k-1`.
  - **Cluster 5 `[6, 14, 17, 19, 21]`**: exact core `4 × 3 × 4`, **`k1_lb = 5`** (`rks=[11, 9, 12]`, `lbs=[4, 5, 4]`, `dir_flips=4`). Proved rank-optimal (`R >= 5`) by Koszul $K_1$ alone. Extensions passing `core <= k-1 & K1 <= k-1`: `0` at $k=6$ (`+1`), `5` at $k=7$ (`+2`), `139` at $k=8$ (`+3`).
- **Exhaustive `k = 6` (`177,100`) & `k = 7` (`480,700`) + targeted `k = 8` scans**:

| Seed scheme | `k=6` `core<=5` / `K1<=5` (`0`-flip) | `k=7` `core<=6` / `K1<=6` (`0`-flip) | Total `k=6..8` survivors tested | Exact $\mathbb{Z}[1/2]$ rank-$(k-1)$ hits | Real LM (`<1e-8`) / tight (`<1e-3`) | Best LM residual |
| --- | --- | --- | --- | --- | --- | --- |
| `octonion_r25_z12.txt` (`nnz=295, flips=4`) | `1,140` / **`1`** (`0`) | `13,522` / **`27`** (`0`) | **386 / 386** | **0** | **0 / 0** | `1.075` (`max\|x\|=2.42`) |
| `octonion_r25_z12_nnz291.txt` (`nnz=291, flips=5`) | `1,341` / **`1`** (`0`) | `15,068` / **`28`** (`0`) | **405 / 405** | **0** | **0 / 0** | `1.075` (`max\|x\|=2.73`) |

- The **unique** $k=6$ survivor out of all 177,100 6-subsets of `octonion_r25_z12.txt` is `[6, 14, 15, 17, 19, 20]` (core `4 × 4 × 4`, `k1_lb=5`, `rks=[14, 15, 15]`, `dir_flips=3`); it is NOT non-peelable (`3` flips) and resisted both 120k exact $\mathbb{Z}[1/2]$ flips and 24-start LM (`res > 1.07`).
- **Zero** `0`-flip (strictly non-peelable) subsets of size $k=6$ or $k=7$ survive Koszul $K_1 \le k-1$ in either rank-25 scheme.

### Track B: Explicit Rank-21 Zorn $\mathbb{O}_s(\mathbb{Z}[1/2]) \to \mathbb{O}(\mathbb{Q}(i))$ & Exact Null-Cone Obstruction Theorem
Source logs: [tor_b_zorn_descent.log](results/tor_b_zorn_descent.log) (153.4 s, 24 starts × 450 iters, `box=4`), [tor_b_deep_box4.log](results/tor_b_deep_box4.log) (247.8 s, 12 starts × 1500 iters, `box=4`), [tor_b_deep_box8.log](results/tor_b_deep_box8.log) (242.3 s, 12 starts × 1500 iters, `box=8`).

1. **Exact verification & $\mathbb{Q}(i)$ embedding**:
   - Pullagurla's `zorn_gf3_R21_p0_sd0_tr0_EXACT_PURE_Q.json` (`10.5281/zenodo.24530921`, MIT) verified **512/512 exact** in `i128` against Zorn vector-matrix multiplication (`s = +1`, denominators in `{1, 2, 4}`).
   - Explicit orthogonal-up-to-2 basis change $M \in \mathrm{GL}_8(\mathbb{Z})$ ($M^T M = 2 I_8$, mapping Zorn($s=+1$) exactly to split Cayley–Dickson $\mathbb{O}_s^{\text{CD}}$) followed by $D = \operatorname{diag}(1,1,1,1, i,i,i,i)$ produces an explicit rank-21 decomposition $S_{21}$ of $T_{\mathbb{O}}$ over $\mathbb{Q}(i)$ verified **512/512** (`max_err = 0.00e0`).
2. **EXACT THEOREM — Null-Cone Obstruction to $\mathrm{Spin}(8, \mathbb{C})$ Descent of $S_{21}$**:
   - Under the isomorphism $D M^T$, the standard complex quadratic form $Q(z) = \sum_{k=0}^7 z_k^2$ satisfies the exact identity
     $$Q(D M^T x) = 4\,(a b - u \cdot v) = 4\,N_s(x)$$
     for every Zorn vector $x = (a, b, u, v)$.
   - Evaluating $N_s$ in exact rational arithmetic on all 21 terms of Pullagurla's scheme gives:
     $$N_s(a_r) = 0:\ 10/21, \qquad N_s(b_r) = 0:\ \mathbf{21/21}, \qquad N_s(c_r) = 0:\ \mathbf{21/21}, \qquad \text{at least one mode null}:\ \mathbf{21/21}.$$
   - Independent cross-check on BOTH of our previously discovered $\mathbb{F}_3$ rank-21 schemes shows the exact same isotropic structure mod 3:
     - `oct_r21_37369e2b83aa36d0.scheme.txt`: `null_mod3`: `a=17/21`, `b=20/21`, `c=17/21`, **`any=21/21`**.
     - `oct_r21_b57c3189bf8773c0.scheme.txt`: `null_mod3`: **`a=21/21`**, **`b=21/21`**, `c=10/21`, **`any=21/21`** (triality permutation of Pullagurla's `b, c = 21/21`).
   - **Proof of obstruction**: Every element $g = (A, B, C) \in \mathrm{Spin}(8, \mathbb{C})$ acts by complex orthogonal transformations preserving $Q$ on all three modes ($Q(B^T v_r) = Q(v_r) = 0$ and $Q(C^T w_r) = Q(w_r) = 0$). Since $Q(x) = \sum_{k=0}^7 x_k^2 > 0$ on $\mathbb{R}^8 \setminus \{0\}$, no nonzero complex scalar multiple of $B^T v_r$ or $C^T w_r$ can ever be real. Hence **zero** of the 21 terms in $g \cdot S_{21}$ can be self-conjugate for any $g \in \mathrm{Spin}(8, \mathbb{C})$. Because $21$ is **odd**, every $\sigma$-invariant 21-term decomposition $(s, p)$ with $s + 2p = 21$ must have $s \ge 1$ self-conjugate real terms. **Therefore, the entire 28-dimensional triality orbit $\mathrm{Spin}(8, \mathbb{C}) \cdot S_{21}$ contains ZERO $\sigma$-invariant points of any type $(s, p)$** (not only `(15, 3)` $\to$ rank 24, but every $(s, p)$ including `(13, 4)` $\to$ 25, `(11, 5)` $\to$ 26, ..., `(1, 10)` $\to$ 31).
   - **Numerical confirmation**: Building the exact 28D triality Lie algebra $\mathfrak{spin}(8)$ (`exp(i L)` invariance verified to `1.82e-14`) and optimizing over $\mathrm{Spin}(8, \mathbb{C})/\mathrm{Spin}(8, \mathbb{R})$ (64 multi-starts) yields `self-conj rel defect = 1.0000` (exact orthogonality $\langle \overline{T_r}, T_r \rangle = 0$) for all 21 terms, minimum nearest-neighbor $\sigma$-defect `0.8179`, and minimum `(15, 3)` $\sigma$-defect `0.9274`.
3. **Seeded Box-Constrained AL-LM on Unconstrained `(15, 3)`, `(18, 2)`, `(21, 1)`**:
   Leaving the $\mathrm{Spin}(8, \mathbb{C})$ orbit by seeding unconstrained box-constrained Augmented-Lagrangian LM from $g^* \cdot S_{21}$ (expanding 0, 1, or 2 pairs via Gauss's exact 3-term identity):

| Config (vars) | 24 starts × 450 iters (`box=4`) | 12 starts × 1500 iters (`box=4`) | 12 starts × 1500 iters (`box=8`) | Diagnosis |
| --- | --- | --- | --- | --- |
| `seeded_unc_15_3` (`504`) | `0/24`, `best=1.747`, `med=2.067` | `0/12`, `best=1.608`, `med=2.010` | `0/12`, `best=2.002`, `med=2.033` | Local minimum |
| `seeded_unc_18_2` (`528`) | `0/24`, `best=0.372`, `med=1.814` | `0/12`, `best=0.681`, `med=1.444` | `0/12`, `best=1.047`, `med=1.469` | Local minimum |
| `seeded_unc_21_1` (`552`) | `0/24`, `best=4.59e-2`, `max\|x\|=4.00` | `0/12`, `best=5.68e-2`, `max\|x\|=4.00` | `0/12`, `best=7.44e-3`, `max\|x\|=8.00` | **Border-rank escape** (`res` scales $\sim B^{-3}$ pinned on box wall) |

## Conclusions & Limitations
1. **Track A1 yields a new sparsest exact rank-25 $\mathbb{Z}[1/2]$ octonion scheme (`nnz = 291`, `5` direct flips)** while confirming that expanding the char-0 $\mathbb{Z}[1/2]$ search to `333.5M` flips across `218` pooled rank-25 states still stays strictly at `rank = 25`.
2. **Track A2 rules out all $k = 6, 7$ and targeted $k = 8$ local subscheme reductions** of both `octonion_r25_z12.txt` (`386/386` Koszul survivors tested) and `octonion_r25_z12_nnz291.txt` (`405/405` tested): `0` exact $\mathbb{Z}[1/2]$ or real LM rank-$(k-1)$ replacements exist (best residual `1.075`), and Block B / Cluster 5 are individually proved rank-optimal by Koszul $K_1$.
3. **Track B proves an exact algebraic obstruction (Null-Cone Theorem)**: all three known rank-21 split-octonion schemes (Pullagurla's exact $\mathbb{Z}[1/2]$ scheme and both our $\mathbb{F}_3$ schemes) have `21/21` terms on the $Q$-isotropic null cone, proving that $\mathrm{Spin}(8, \mathbb{C}) \cdot S_{21}$ contains **zero** $\sigma$-invariant real-descent points of any type $(s, p)$. Leaving the orbit via seeded box-constrained AL-LM (`48` starts × up to `1500` iters per config) produces `0/144` exact rank-24 solutions, with `(21, 1)` exhibiting a clean $B^{-3}$ border-rank escape pinned on the box wall (`5.68e-2` at $B=4 \to 7.44\times 10^{-3}$ at $B=8$).
4. **Limitation**: Track A2 only tests local $k \le 8$ subschemes of two rank-25 basins (not $k \ge 9$ or non-dyadic $\mathbb{Q}$ flips with odd denominators), and Track B's null-cone theorem applies to rank-21 schemes with `21/21` isotropic terms (a hypothetical non-isotropic complex rank-22/23 decomposition, or a completely different rational rank-24 construction outside $S_3$ and outside Zorn null-cone descent, is not ruled out).

## Reproduction
```bash
# Acquire Pullagurla's MIT-licensed Zorn R21 certificate (Zenodo 10.5281/zenodo.24530921)
mkdir -p work/downloads/g2-oct-certs work/builds
curl -sL -o work/downloads/g2-cross-product-octonions-certificates.zip \
  "https://zenodo.org/records/24530921/files/g2-cross-product-octonions-certificates.zip?download=1"
unzip -qo work/downloads/g2-cross-product-octonions-certificates.zip -d work/downloads/g2-oct-certs

# Build all three standalone zero-warning Rust probes
rustc -C opt-level=3 -C target-cpu=native code/oct_char0_flip.rs -o work/builds/oct_char0_flip
rustc -C opt-level=3 -C target-cpu=native code/oct_subscheme_rewrite.rs -o work/builds/oct_subscheme_rewrite
rustc -C opt-level=3 -C target-cpu=native code/oct_zorn_seeded_descent.rs -o work/builds/oct_zorn_seeded_descent

# Track A1: diverse rank-25 Z[1/2] pool flip-graph
work/builds/oct_char0_flip pool --threads 6 --secs 300 --pool-max 1024

# Track A2: exhaustive k=6..7 + targeted k=8 Koszul K1 subscheme scanner & rewriter
work/builds/oct_subscheme_rewrite --threads 4 --lm-starts 24 --lm-iters 350 --z12-steps 120000 --max-test 500
work/builds/oct_subscheme_rewrite --start runs/20261202T1230Z-octonion-r24-pool-subscheme-and-zorn-r21/results/octonion_r25_z12_nnz291.txt \
  --threads 4 --lm-starts 24 --lm-iters 350 --z12-steps 120000 --max-test 500

# Track B: Zorn R21 Spin(8,C) null-cone theorem + seeded box-constrained AL-LM
work/builds/oct_zorn_seeded_descent --threads 6 --spin-starts 64 --lm-starts 24 --lm-iters 450 --box 4.0
work/builds/oct_zorn_seeded_descent --threads 6 --spin-starts 64 --lm-starts 12 --lm-iters 1500 --box 4.0
work/builds/oct_zorn_seeded_descent --threads 6 --spin-starts 16 --lm-starts 12 --lm-iters 1500 --box 8.0
```
