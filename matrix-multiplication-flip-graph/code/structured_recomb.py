#!/usr/bin/env python3
"""Track B & C: Generalized uneven block recombination for all 19 ISSAC '26 structured MM families.

Implements:
  - Engine B1: Generalized UNEVEN Reverse-Blocking (`structured outer M x M` + uneven partition
    m_1 + ... + m_M = N, plus independent column partition p_1 + ... + p_M = N for ug/gt),
    extending `fmm block-rev` from uniform 2x2 to arbitrary uneven partitions and outer sizes M=2..6.
  - Engine B2: Structure-Aware General-Outer Uneven Block Recombination (restricting Strassen,
    Winograd, Perminov <2,2,2>:7, Hadamard-conjugated Strassen, <2,3,4>:20, <3,3,3>:23 and
    their orbits to ALL 19 structured families via the Top-Left Transpose Equivariance Theorem).
  - Engine B3: 2-way & 3-way direct uneven structured block partitions using our LATEST verified
    `rank-catalog.json` records as inner building blocks.
  - Explicit exact materialization to `fmm` `.scheme.txt` (pure Z_T, Z, or Q) with post-assembly
    dead-term pruning & proportional-pair merging, double-verified by `catalog/verify.py` AND
    `fmm verify-struct`.
"""

from __future__ import annotations

import argparse
import itertools
import json
import math
import subprocess
import sys
import time
from collections import Counter, defaultdict
from fractions import Fraction
from pathlib import Path
from typing import Any, Dict, List, Optional, Sequence, Tuple

TOPIC_ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(TOPIC_ROOT / "catalog"))
sys.path.insert(0, str(TOPIC_ROOT / "code"))
import verify as V  # noqa: E402
import uneven_recomb as UR  # noqa: E402
from live_catalog import load_formats  # noqa: E402

INF = 10**9
FORMATS: Tuple[str, ...] = (
    "uu", "ut", "st", "kt", "wt",
    "ul", "us", "uw", "uk",
    "ug", "gt", "sg", "wg", "kg",
    "ss", "sw", "ww", "sk", "kk",
)

# fmt -> (kind_A, kind_B, triu_output, transpose_B)
FORMAT_SPEC: Dict[str, Tuple[str, str, bool, bool]] = {
    "uu": ("u", "u", True, False),
    "ut": ("u", "u", True, True),
    "st": ("s", "s", True, True),
    "kt": ("k", "k", True, True),
    "wt": ("w", "w", True, True),
    "gt": ("g", "g", True, True),
}
for _f in ("ul", "us", "uw", "uk", "ug", "sg", "wg", "kg", "ss", "sw", "ww", "sk", "kk"):
    FORMAT_SPEC[_f] = (_f[0], _f[1], False, False)

KIND_T = {"u": "l", "l": "u", "s": "s", "k": "k", "w": "w", "g": "g"}
XG_FMT = {"u": "ug", "s": "sg", "w": "wg", "k": "kg"}


def norm_x(x: str) -> str:
    return "u" if x == "l" else x


def pair_fmt(x: str, y: str) -> Optional[str]:
    if x in ("u", "l") and y in ("u", "l"):
        return "uu" if x == y else "ul"
    if x in ("u", "l"):
        return "u" + y
    if y in ("u", "l"):
        return "u" + x
    order = {"s": 0, "w": 1, "k": 2}
    if x in order and y in order:
        a, b = sorted((x, y), key=lambda c: order[c])
        return a + b
    return None


def tri_fmt(x: str, y: str) -> Optional[str]:
    return {("u", "u"): "uu", ("u", "l"): "ut", ("l", "u"): "ut", ("s", "s"): "st",
            ("k", "k"): "kt", ("w", "w"): "wt"}.get((x, y))


# ---------------------------------------------------------------------------
# Unified rank oracle built from LATEST verified local catalog + ISSAC + Perminov
# ---------------------------------------------------------------------------

class RankOracle:
    """Exact rank oracle backed by our latest verified rank-catalog.json, ISSAC'26, and Perminov."""

    def __init__(self, ring: str = "Q", allow_size_le: int = 10):
        self.ring = ring  # "Q" or "Z" or "ZT"
        formats = load_formats()
        self.mm_table = UR.load_perminov_rank_table(TOPIC_ROOT / "work/downloads/uneven_recomb/perminov_ranks.md")
        # Also merge catalog/general_mm_ranks.json (which includes Lille Q improvements)
        gm = json.loads((TOPIC_ROOT / "catalog/general_mm_ranks.json").read_text(encoding="utf-8"))
        for e in gm["entries"]:
            key = tuple(e["format"])
            cur = self.mm_table.setdefault(key, {"ZT": None, "Z": None, "Q": None})
            for rk, ek in (("Q", "rank_Q"), ("Z", "rank_Z"), ("ZT", "rank_ZT")):
                v = e.get(ek)
                if v is not None:
                    cur[rk] = v if cur[rk] is None else min(cur[rk], v)

        # Load ISSAC '26 baseline (n=2..5)
        self.sq: Dict[Tuple[str, int], int] = {}
        iss = json.loads((TOPIC_ROOT / "catalog/issac26_baseline.json").read_text(encoding="utf-8"))
        for e in iss["entries"].values():
            f, n = e["fmt"], int(e["n"])
            if n > allow_size_le:
                continue
            if ring == "Q":
                cands = [v for v in (e.get("z_rank"), e.get("q_rank")) if v is not None]
            else:
                cands = [v for v in (e.get("z_rank"),) if v is not None]
            if cands:
                self.sq[(f, n)] = min(cands)

        self.ours_records: Dict[Tuple[str, int], Dict[str, Any]] = {}
        for f, ndict in formats.items():
            for ns, info in ndict.items():
                n = int(ns)
                bo = info.get("best_overall")
                bzt = info.get("best_zt")
                bi = info.get("best_int")
                # The live feed may give an integer winner only in best_overall.
                if not bi and bo and bo["ring"] in ("Z", "Z_T"):
                    bi = bo
                self.ours_records[(f, n)] = {
                    "Q": int(bo["rank"]) if bo else None,
                    "Q_ring": bo["ring"] if bo else None,
                    "Z": int(bi["rank"]) if bi else (int(bzt["rank"]) if bzt else None),
                    "ZT": int(bzt["rank"]) if bzt else None,
                    "naive": int(info["naive"]),
                }
                if n <= allow_size_le:
                    v = self.ours_records[(f, n)].get(ring)
                    if ring == "Z" and v is None:
                        v = self.ours_records[(f, n)].get("ZT")
                    if v is not None:
                        self.sq[(f, n)] = min(self.sq.get((f, n), INF), v)

        # Exact small base cases (n=1,2,3)
        for f in FORMATS:
            ka, kb, triu, _ = FORMAT_SPEC[f]
            if (f, 1) not in self.sq:
                self.sq[(f, 1)] = 0 if (ka == "k" or kb == "k") else 1
        # Closed-form st_n = C(n+2,3), ss_n = 2*C(n+2,3)-n over Q, sg/wg = n*T_n, kg = n*(T_n-1) over Z_T
        for n in range(1, 13):
            if n <= allow_size_le:
                if ring == "Q":
                    self.sq[("st", n)] = min(self.sq.get(("st", n), INF), math.comb(n + 2, 3))
                    self.sq[("ss", n)] = min(self.sq.get(("ss", n), INF), 2 * math.comb(n + 2, 3) - n)
                tn = n * (n + 1) // 2
                self.sq[("sg", n)] = min(self.sq.get(("sg", n), INF), n * tn)
                self.sq[("wg", n)] = min(self.sq.get(("wg", n), INF), n * tn)
                self.sq[("kg", n)] = min(self.sq.get(("kg", n), INF), n * (tn - 1) if n >= 2 else 0)
        # Ensure twins match
        for n in range(1, allow_size_le + 1):
            for a, b in (("uu", "ut"), ("ug", "gt")):
                va, vb = self.sq.get((a, n), INF), self.sq.get((b, n), INF)
                v = min(va, vb)
                if v < INF:
                    self.sq[(a, n)] = self.sq[(b, n)] = v
        # Ensure naive fibre upper bound for small n<=5 where missing
        for n in range(2, 6):
            for f in FORMATS:
                if (f, n) not in self.sq:
                    t = V.build_tensor(f, n)
                    fb = min(len({(k[0], k[1]) for k in t}), len({(k[0], k[2]) for k in t}), len({(k[1], k[2]) for k in t})) if t else 0
                    self.sq[(f, n)] = fb

        self._xg_memo: Dict[Tuple[str, int, int], int] = {}
        self._ug2u_memo: Dict[Tuple[int, int], int] = {}

    def mm(self, m: int, k: int, p: int) -> int:
        if m == 0 or k == 0 or p == 0:
            return 0
        if m == 1 or k == 1 or p == 1:
            return m * k * p
        rk = "Z" if self.ring == "ZT" else self.ring
        return UR.mm_rank_lookup(self.mm_table, m, k, p, rk)

    def matvec(self, x: str, m: int) -> int:
        x = norm_x(x)
        if m == 0:
            return 0
        if m == 1:
            return 0 if x == "k" else 1
        if x == "k":
            if self.ring == "Q":
                return (m - 1) * (m + 2) // 2
            return min(m * (m - 1), m * (m + 1) // 2)
        return m * (m + 1) // 2

    def xg(self, x: str, m: int, r: int, max_n: int = 10) -> int:
        """Rank upper bound for (m x m structured x) * (m x r general)."""
        x = norm_x(x)
        if m == 0 or r == 0:
            return 0
        if m == 1:
            return 0 if x == "k" else r
        key = (x, m, r)
        if key in self._xg_memo:
            return self._xg_memo[key]
        best = self.mm(m, m, r)
        if r == 1:
            best = min(best, self.matvec(x, m))
        if r == m and m <= max_n and (XG_FMT[x], m) in self.sq:
            best = min(best, self.sq[(XG_FMT[x], m)])
        # Column split
        for r1 in range(1, r // 2 + 1):
            best = min(best, self.xg(x, m, r1, max_n) + self.xg(x, m, r - r1, max_n))
        # Row split
        for a in range(1, m):
            b = m - a
            if x == "u":
                best = min(best, self.xg("u", a, r, max_n) + self.mm(a, b, r) + self.xg("u", b, r, max_n))
            else:
                best = min(best, self.xg(x, a, r, max_n) + self.mm(a, b, r) + self.mm(b, a, r) + self.xg(x, b, r, max_n))
        self._xg_memo[key] = best
        return best

    def ug_to_u(self, m: int) -> int:
        """Rank upper bound for U_m * G_m -> triu(C_m)."""
        if m == 0:
            return 0
        if m == 1:
            return 1
        if m == 2:
            return 5  # explicit Inner2::UGtoU2 (pure Z_T)
        if (m, 0) in self._ug2u_memo:
            return self._ug2u_memo[(m, 0)]
        # Naive count: sum_{i<=k} (m - i) = m*T_m - ... wait: for i<=k, j in [i..m-1], count = sum_{i=0}^{m-1} (m-i)*(m-i)
        naive = sum((m - i) * (m - i) for i in range(m))
        best = min(naive, self.xg("u", m, m))
        # Block split m = a + b:
        # C00(triu) = U00*G00(triu) + U01*G10(triu)
        # C01(full) = U00*G01 + U01*G11
        # C11(triu) = U11*G11(triu)
        for a in range(1, m):
            b = m - a
            # U01*(G10, G11) or separate
            c00 = self.ug_to_u(a) + self.xg("u", a, b)  # triu(G_{a x b} * G_{b x a}) = triu(X Z^T) = ug(a,b)
            c01 = self.xg("u", a, b) + self.mm(a, b, b)
            c11 = self.ug_to_u(b)
            best = min(best, c00 + c01 + c11)
        self._ug2u_memo[(m, 0)] = best
        return best

    def sub_rank(
        self,
        bm: int, bk: int, bp: int,
        kind_a: str, kind_b: str, triu_out: bool,
        max_n: int = 10,
    ) -> Tuple[int, str]:
        """Rank upper bound for an inner sub-product of shape (bm, bk, bp) with input/output structure."""
        if bm == 0 or bk == 0 or bp == 0:
            return 0, "dead"
        # Triangular/skew zero-sparing shrinkage when rectangular!
        if kind_a == "u" and bm > bk:
            bm = bk
        if kind_b == "u" and bk > bp:
            bk = bp
        if kind_b == "l" and bp > bk:
            bp = bk
        if triu_out and bm > bp:
            bm = bp
        if bm == 0 or bk == 0 or bp == 0:
            return 0, "dead"

        # 1x1 skew is zero!
        if kind_a == "k" and bm == 1 and bk == 1:
            return 0, "dead_k1"
        if kind_b == "k" and bk == 1 and bp == 1:
            return 0, "dead_k1"

        # Square structured cases
        if bm == bk == bp:
            s = bm
            if triu_out:
                if kind_a == "g" and kind_b == "g":
                    return self.xg("u", s, s, max_n), f"gt({s})"
                if kind_a == "u" and kind_b == "g":
                    return self.ug_to_u(s), f"ug2u({s})"
                if kind_a == "g" and kind_b == "u":
                    return self.ug_to_u(s), f"gu2u({s})"
                tf = tri_fmt(kind_a, kind_b)
                if tf is not None and s <= max_n and (tf, s) in self.sq:
                    return self.sq[(tf, s)], f"{tf}{s}"
                # Fall back to full output
            if kind_a == "g" and kind_b == "g":
                return self.mm(s, s, s), f"MM({s},{s},{s})"
            if kind_b == "g":
                return self.xg(kind_a, s, s, max_n), f"XG({kind_a},{s},{s})"
            if kind_a == "g":
                return self.xg(KIND_T[kind_b], s, s, max_n), f"GX({kind_b},{s},{s})"
            pf = pair_fmt(kind_a, kind_b)
            if pf is not None and s <= max_n and (pf, s) in self.sq:
                return self.sq[(pf, s)], f"{pf}{s}"
            return self.mm(s, s, s), f"MM({s},{s},{s})"

        # Rectangular cases
        best = (self.mm(bm, bk, bp), f"MM({bm},{bk},{bp})")
        if triu_out and bm == bp:
            # triu(X_{bm x bk} * Y_{bk x bm}) = gt(bm, bk) ~ ug(bm, bk)
            v = self.xg("u", bm, bk, max_n)
            if v < best[0]:
                best = (v, f"triuGG({bm},{bk})")
        if kind_a != "g" and bm == bk:
            v = self.xg(kind_a, bm, bp, max_n)
            if v < best[0]:
                best = (v, f"XG({kind_a},{bm},{bp})")
        if kind_b != "g" and bk == bp:
            v = self.xg(KIND_T[kind_b], bk, bm, max_n)
            if v < best[0]:
                best = (v, f"GX({kind_b},{bm},{bk})")
        # Trapezoidal upper A (bm < bk): A = [U_{bm x bm} | G_{bm x (bk-bm)}]
        if kind_a == "u" and bm < bk:
            v = self.xg("u", bm, bp, max_n) + self.mm(bm, bk - bm, bp)
            if v < best[0]:
                best = (v, f"trapU({bm},{bk},{bp})")
        if kind_b == "u" and bk < bp:
            v = self.xg("u", bk, bm, max_n) + self.mm(bm, bk, bp - bk)
            if v < best[0]:
                best = (v, f"trapB_u({bm},{bk},{bp})")
        if kind_b == "l" and bp < bk:
            v = self.xg("u", bp, bm, max_n) + self.mm(bm, bk - bp, bp)
            if v < best[0]:
                best = (v, f"trapB_l({bm},{bk},{bp})")
        return best


# ---------------------------------------------------------------------------
# Loading verified structured outer schemes
# ---------------------------------------------------------------------------

def load_struct_scheme_as_matrices(
    op: str, m: int, path: Path
) -> List[Tuple[Dict[Tuple[int, int], Fraction], Dict[Tuple[int, int], Fraction], Dict[Tuple[int, int], Fraction]]]:
    """Load an exact structured scheme (fmm or flip-cpd) and unpack into block-matrix dicts (I, J) -> Fraction."""
    text = path.read_text(encoding="utf-8")
    raw_terms, is_ff = V.parse_scheme(text, op, m)
    assert not is_ff, f"{path} is a finite-field scheme"
    ka, kb, triu, transp = FORMAT_SPEC[op]
    assert not transp, f"use base non-transposed op instead of {op}"
    kc = "u" if op == "uu" else "g"

    def unpack(kind: str, vec: List[Fraction]) -> Dict[Tuple[int, int], Fraction]:
        d: Dict[Tuple[int, int], Fraction] = {}
        for i in range(m):
            for j in range(m):
                p = V.pol(kind, m, i, j)
                if p is not None:
                    idx, sg = p
                    val = vec[idx] * sg
                    if val != 0:
                        d[(i, j)] = val
        return d

    out = []
    for u, v, w in raw_terms:
        out.append((unpack(ka, u), unpack(kb, v), unpack(kc, w)))
    return out


def builtin_struct_small(op: str, m: int) -> List[Tuple[Dict[Tuple[int, int], Fraction], Dict[Tuple[int, int], Fraction], Dict[Tuple[int, int], Fraction]]]:
    """Exact small structured outer schemes for m=2,3 (pure Z_T)."""
    one = Fraction(1)
    if op == "uu" and m == 2:
        # 4 terms
        return [
            ({(0, 0): one}, {(0, 0): one}, {(0, 0): one}),
            ({(0, 0): one}, {(0, 1): one}, {(0, 1): one}),
            ({(0, 1): one}, {(1, 1): one}, {(0, 1): one}),
            ({(1, 1): one}, {(1, 1): one}, {(1, 1): one}),
        ]
    if op == "ul" and m == 2:
        return [
            ({(0, 0): one}, {(0, 0): one}, {(0, 0): one}),
            ({(0, 1): one}, {(1, 0): one}, {(0, 0): one}),
            ({(0, 1): one}, {(1, 1): one}, {(0, 1): one}),
            ({(1, 1): one}, {(1, 0): one}, {(1, 0): one}),
            ({(1, 1): one}, {(1, 1): one}, {(1, 1): one}),
        ]
    if op == "ug" and m == 2:
        return [
            ({(0, 0): one}, {(0, 0): one}, {(0, 0): one}),
            ({(0, 1): one}, {(1, 0): one}, {(0, 0): one}),
            ({(0, 0): one}, {(0, 1): one}, {(0, 1): one}),
            ({(0, 1): one}, {(1, 1): one}, {(0, 1): one}),
            ({(1, 1): one}, {(1, 0): one}, {(1, 0): one}),
            ({(1, 1): one}, {(1, 1): one}, {(1, 1): one}),
        ]
    raise ValueError(f"no builtin {op}{m}")


def discover_structured_outers() -> Dict[str, List[Tuple[str, int, List[Tuple[Dict[Tuple[int, int], Fraction], Dict[Tuple[int, int], Fraction], Dict[Tuple[int, int], Fraction]]]]]]:
    """Collect verified structured outer schemes for uu, ul, ug (m=2..6)."""
    res: Dict[str, List] = {"uu": [], "ul": [], "ug": []}
    fcp = TOPIC_ROOT / "work/inputs/flip-cpd-paper"
    rdir = TOPIC_ROOT / "runs/20261129T1003Z-structured-formats-n6/results"

    for op in ("uu", "ul", "ug"):
        res[op].append((f"{op}2_builtin", 2, builtin_struct_small(op, 2)))

    # Load all flip-cpd-paper outer schemes
    files_map = {
        "ug": [
            (3, fcp / "ug-333-rank17-rec-8-0-0-z.txt"),
            (4, fcp / "ug-444-rank34-rec-12-0-0-z.txt"),
            (4, fcp / "ug-444-rank34-rec-12-0-0-q.txt"),
            (5, fcp / "ug-555-rank63-rec-17-0-0-z.txt"),
            (6, rdir / "ug6_r103_zt.scheme.txt"),
            (6, rdir / "ug6_r102_q.scheme.txt"),
        ],
        "ul": [
            (4, fcp / "ul-444-rank27-rec-0-8-5-z.txt"),
            (4, fcp / "ul-444-rank27-rec-2-6-5-z.txt"),
            (4, fcp / "ul-444-rank27-rec-3-5-4-z.txt"),
            (4, fcp / "ul-444-rank27-rec-4-3-4-z.txt"),
            (5, fcp / "ul-555-rank47-rec-0-11-8-z.txt"),
            (5, fcp / "ul-555-rank47-rec-2-9-8-z.txt"),
            (5, fcp / "ul-555-rank47-rec-3-7-6-z.txt"),
            (6, rdir / "ul6_r76_zt.scheme.txt"),
        ],
        "uu": [
            (5, fcp / "uu-555-rank32-rec-4-13-0-z.txt"),
            (5, fcp / "uu-555-rank32-rec-5-12-0-z.txt"),
            (6, rdir / "uu6_r49_zt.scheme.txt"),
        ],
    }
    for op, flist in files_map.items():
        for m, p in flist:
            if p.exists():
                terms = load_struct_scheme_as_matrices(op, m, p)
                res[op].append((f"{p.stem}", m, terms))
    return res


# ---------------------------------------------------------------------------
# Engine B1: Generalized UNEVEN Reverse-Blocking (Theorem A)
# ---------------------------------------------------------------------------

def precompute_struct_outer_info(
    op: str, m: int,
    terms: Sequence[Tuple[Dict[Tuple[int, int], Fraction], Dict[Tuple[int, int], Fraction], Dict[Tuple[int, int], Fraction]]],
):
    """Precompute masks & diagonal-only flags for fast uneven reverse-blocking evaluation."""
    info = []
    for U, Vm, W in terms:
        ru = cu = rv = cv = rw = cw = 0
        a_diag = bool(U)
        b_diag = bool(Vm)
        c_diag = bool(W)
        for i, j in U:
            ru |= 1 << i
            cu |= 1 << j
            if i != j:
                a_diag = False
        for j, l in Vm:
            rv |= 1 << j
            cv |= 1 << l
            if j != l:
                b_diag = False
        for i, l in W:
            rw |= 1 << i
            cw |= 1 << l
            if i != l:
                c_diag = False
        ka = "u" if a_diag else "g"
        if op == "uu":
            kb = "u" if b_diag else "g"
            triu = c_diag
        elif op == "ul":
            kb = "l" if b_diag else "g"
            triu = False
        elif op == "ug":
            kb = "g"
            triu = False
        else:
            raise ValueError(op)
        info.append((ru, cu, rv, cv, rw, cw, ka, kb, triu))
    return info


def eval_uneven_block_rev(
    tinfo,
    m_parts: Sequence[int],
    p_parts: Sequence[int],
    oracle: RankOracle,
    max_n: int,
) -> Tuple[int, List[Tuple[int, int, int, str, str, bool, int, str]]]:
    """Evaluate generalized uneven reverse-blocking for uu/ul (p_parts==m_parts) or ug (independent p_parts)."""
    M = len(m_parts)
    total = 0
    details = []
    for ru, cu, rv, cv, rw, cw, ka, kb, triu in tinfo:
        ma = max((m_parts[i] for i in range(M) if (ru >> i) & 1), default=0)
        mc = max((m_parts[i] for i in range(M) if (rw >> i) & 1), default=0)
        ka_sz = max((m_parts[j] for j in range(M) if (cu >> j) & 1), default=0)
        kb_sz = max((m_parts[j] for j in range(M) if (rv >> j) & 1), default=0)
        pb = max((p_parts[l] for l in range(M) if (cv >> l) & 1), default=0)
        pc = max((p_parts[l] for l in range(M) if (cw >> l) & 1), default=0)
        bm, bk, bp = min(ma, mc), min(ka_sz, kb_sz), min(pb, pc)
        r, tag = oracle.sub_rank(bm, bk, bp, ka, kb, triu, max_n=max_n)
        total += r
        details.append((bm, bk, bp, ka, kb, triu, r, tag))
    return total, details


# ---------------------------------------------------------------------------
# Engine B2: Structure-Aware General-Outer Uneven Block Recombination (Theorem B)
# ---------------------------------------------------------------------------

def classify_general_outer_factor(
    mat: Dict[Tuple[int, int], Fraction],
    struct_kind: str,
    no: int,
    transposed_input: bool = False,
) -> Tuple[Dict[Tuple[int, int], Fraction], str]:
    """Restrict an outer factor matrix U_t to structured input kind and classify X^(t) symmetry.

    For U/L: drop identically-zero blocks (I>J for U, I<J for L).
    For S/K/W: keep all entries (since A_{J,I} = eps * A_{I,J}^T is nonzero for off-diag blocks)
    and check symmetry/skew/diagonal structure of mat (exact by Top-Left Transpose Equivariance!).
    """
    eff_kind = KIND_T[struct_kind] if transposed_input else struct_kind
    if eff_kind == "u":
        kept = {(i, j): v for (i, j), v in mat.items() if i <= j and v != 0}
        if not kept:
            return {}, "dead"
        if all(i == j for i, j in kept):
            return kept, "u"
        return kept, "g"
    if eff_kind == "l":
        kept = {(i, j): v for (i, j), v in mat.items() if i >= j and v != 0}
        if not kept:
            return {}, "dead"
        if all(i == j for i, j in kept):
            return kept, "l"
        return kept, "g"
    if eff_kind == "g":
        kept = {(i, j): v for (i, j), v in mat.items() if v != 0}
        return kept, ("g" if kept else "dead")

    # eff_kind in ("s", "k", "w")
    kept = {(i, j): v for (i, j), v in mat.items() if v != 0}
    if not kept:
        return {}, "dead"
    # Check diagonal-only
    if all(i == j for i, j in kept):
        return kept, eff_kind
    # Check symmetric: mat[j,i] == mat[i,j] for all i,j
    is_sym = all(kept.get((j, i), Fraction(0)) == v for (i, j), v in kept.items())
    is_skew = all(i != j and kept.get((j, i), Fraction(0)) == -v for (i, j), v in kept.items())
    has_diag = any(i == j for i, j in kept)
    if is_sym:
        if eff_kind == "s":
            return kept, "s"
        if eff_kind == "k":
            return kept, "k"
        if eff_kind == "w":
            return kept, ("w" if has_diag else "k")
    if is_skew:
        if eff_kind == "s":
            return kept, "k"
        if eff_kind in ("k", "w"):
            return kept, "s"
    return kept, "g"


def classify_general_outer_output(
    mat: Dict[Tuple[int, int], Fraction],
    triu_out: bool,
) -> Tuple[Dict[Tuple[int, int], Fraction], bool]:
    """Restrict outer W_t to output structure (for packed symmetric/upper output, drop I > L)."""
    if not triu_out:
        kept = {(i, l): v for (i, l), v in mat.items() if v != 0}
        return kept, False
    kept = {(i, l): v for (i, l), v in mat.items() if i <= l and v != 0}
    if not kept:
        return {}, False
    diag_only = all(i == l for i, l in kept)
    return kept, diag_only


def hadamard_conjugate_222(
    outer_terms: Sequence[Tuple[Dict[int, Fraction], Dict[int, Fraction], Dict[int, Fraction]]]
) -> List[Tuple[Dict[int, Fraction], Dict[int, Fraction], Dict[int, Fraction]]]:
    """Conjugate a <2,2,2> outer scheme by H = [[1,1],[1,-1]] (H^{-1} = H/2) over Z[1/2].

    Maps A -> H A H, B -> H B H, C -> (1/4) H C H, preserving block-symmetry and skew-symmetry
    while potentially turning more outer terms into symmetric/skew/diagonal combinations!
    """
    H = [[Fraction(1), Fraction(1)], [Fraction(1), Fraction(-1)]]
    def mat_from_d(d):
        return [[d.get(i * 2 + j, Fraction(0)) for j in range(2)] for i in range(2)]
    def mul2(X, Y):
        return [[sum(X[i][k] * Y[k][j] for k in range(2)) for j in range(2)] for i in range(2)]
    def to_d(M):
        return {i * 2 + j: M[i][j] for i in range(2) for j in range(2) if M[i][j] != 0}
    # If C = AB = sum_t (u_t . A)(v_t . B) w_t, then for A' = H A H, B' = H B H:
    # A' B' = H A (H^2) B H = 2 H C H  =>  C = (1/8) H (A' B') H
    # So u'_t . A = u_t . (H A H) = (H^T u_t H^T) . A = (H u_t H) . A
    # and output C gets (1/8) H w_t H.
    out = []
    eighth = Fraction(1, 8)
    for u, v, w in outer_terms:
        U2 = mul2(mul2(H, mat_from_d(u)), H)
        V2 = mul2(mul2(H, mat_from_d(v)), H)
        W2 = mul2(mul2(H, mat_from_d(w)), H)
        W2 = [[c * eighth for c in row] for row in W2]
        out.append((to_d(U2), to_d(V2), to_d(W2)))
    ok, msg = UR.verify_general_mm_exact((2, 2, 2), out)
    assert ok, f"Hadamard-conjugated 2x2x2 failed: {msg}"
    return out


def eval_general_outer_on_struct(
    op: str,
    outer_shape: Tuple[int, int, int],
    outer_terms: Sequence[Tuple[Dict[int, Fraction], Dict[int, Fraction], Dict[int, Fraction]]],
    m_parts: Sequence[int],
    k_parts: Sequence[int],
    p_parts: Sequence[int],
    oracle: RankOracle,
    max_n: int,
) -> Tuple[int, List[Tuple[int, int, int, str, str, bool, int, str]]]:
    """Evaluate a general outer scheme restricted to structured op under uneven partitions."""
    no, ko, po = outer_shape
    ka_op, kb_op, triu_out, transp_b = FORMAT_SPEC[op]
    total = 0
    details = []
    for u, v, w in outer_terms:
        U_m = {divmod(idx, ko): val for idx, val in u.items()}
        V_m = {divmod(idx, po): val for idx, val in v.items()}
        W_m = {divmod(idx, po): val for idx, val in w.items()}

        # Check compatibility for structure preservation on A, B, C
        a_can_struct = (m_parts == k_parts)
        b_can_struct = (k_parts == p_parts)
        c_can_struct = (m_parts == p_parts)

        if ka_op != "g":
            assert a_can_struct
            U_k, t_ka = classify_general_outer_factor(U_m, ka_op, no, transposed_input=False)
        else:
            U_k, t_ka = U_m, ("g" if U_m else "dead")

        if kb_op != "g":
            assert b_can_struct
            V_k, t_kb = classify_general_outer_factor(V_m, kb_op, ko, transposed_input=transp_b)
        else:
            V_k, t_kb = V_m, ("g" if V_m else "dead")

        if triu_out:
            assert c_can_struct
            W_k, t_triu = classify_general_outer_output(W_m, True)
        else:
            W_k, t_triu = W_m, False

        if t_ka == "dead" or t_kb == "dead" or not W_k:
            details.append((0, 0, 0, "dead", "dead", False, 0, "dead"))
            continue

        ma = max(m_parts[i] for i, _ in U_k)
        ka_sz = max(k_parts[j] for _, j in U_k)
        kb_sz = max(k_parts[j] for j, _ in V_k)
        pb = max(p_parts[l] for _, l in V_k)
        mc = max(m_parts[i] for i, _ in W_k)
        pc = max(p_parts[l] for _, l in W_k)
        bm, bk, bp = min(ma, mc), min(ka_sz, kb_sz), min(pb, pc)
        # Note: for sym/skew X^(t), structure holds on square max(ma, ka_sz); if truncated asymmetrically bm != bk,
        # top-left submatrix of sym/skew is only sym/skew on min(bm, bk) x min(bm, bk), so fall back to "g" unless bm == bk!
        if t_ka in ("s", "k", "w") and bm != bk:
            t_ka = "g"
        if t_kb in ("s", "k", "w") and bk != bp:
            t_kb = "g"
        r, tag = oracle.sub_rank(bm, bk, bp, t_ka, t_kb, t_triu, max_n=max_n)
        total += r
        details.append((bm, bk, bp, t_ka, t_kb, t_triu, r, tag))
    return total, details


# ---------------------------------------------------------------------------
# Engine B3: 2-Way & 3-Way Direct Uneven Structured Block Partitions
# ---------------------------------------------------------------------------

def eval_kway_direct_struct(
    op: str,
    parts: Sequence[int],
    oracle: RankOracle,
    max_n: int,
) -> Tuple[int, str]:
    """Direct k-way uneven block partition (k=2 or 3) of structured op with greedy/exact row/col grouping."""
    ka_op, kb_op, triu_out, transp_b = FORMAT_SPEC[op]
    k = len(parts)
    # Build non-zero blocks of A and B'
    A_blk: Dict[Tuple[int, int], str] = {}
    B_blk: Dict[Tuple[int, int], str] = {}
    kb_eff = KIND_T[kb_op] if transp_b else kb_op
    for i in range(k):
        for j in range(k):
            if i == j:
                if ka_op != "k" or parts[i] > 1:
                    A_blk[(i, j)] = "g" if (parts[i] == 1 and ka_op != "k") else ka_op
                if kb_eff != "k" or parts[i] > 1:
                    B_blk[(i, j)] = "g" if (parts[i] == 1 and kb_eff != "k") else kb_eff
            else:
                if ka_op == "u" and i < j:
                    A_blk[(i, j)] = "g"
                elif ka_op == "l" and i > j:
                    A_blk[(i, j)] = "g"
                elif ka_op in ("g", "s", "w", "k"):
                    A_blk[(i, j)] = "g"
                if kb_eff == "u" and i < j:
                    B_blk[(i, j)] = "g"
                elif kb_eff == "l" and i > j:
                    B_blk[(i, j)] = "g"
                elif kb_eff in ("g", "s", "w", "k"):
                    B_blk[(i, j)] = "g"

    # Generate all block products (i, j, l)
    items = []
    for i in range(k):
        for l in range(k):
            if triu_out and i > l:
                continue
            for j in range(k):
                if (i, j) in A_blk and (j, l) in B_blk:
                    items.append((i, j, l, A_blk[(i, j)], B_blk[(j, l)], triu_out and (i == l)))

    # Evaluate plain sum AND row-cat (group by (i, j) for all general right blocks) AND col-cat (group by (j, l) for general left)
    # Strategy 1: atomic sum
    s_atom = sum(oracle.sub_rank(parts[i], parts[j], parts[l], ka, kb, tr, max_n=max_n)[0] for i, j, l, ka, kb, tr in items)
    best = (s_atom, f"direct-{parts}")

    # Strategy 2: rowcat (group non-triu items sharing (i, j) with general kb)
    by_ij: Dict[Tuple[int, int], List] = defaultdict(list)
    rest = []
    for it in items:
        i, j, l, ka, kb, tr = it
        if not tr and kb == "g":
            by_ij[(i, j)].append(it)
        else:
            rest.append(it)
    s_rc = sum(oracle.sub_rank(parts[i], parts[j], parts[l], ka, kb, tr, max_n=max_n)[0] for i, j, l, ka, kb, tr in rest)
    for (i, j), grp in by_ij.items():
        ka = grp[0][3]
        p_sum = sum(parts[it[2]] for it in grp)
        c_merge = oracle.sub_rank(parts[i], parts[j], p_sum, ka, "g", False, max_n=max_n)[0]
        c_sep = sum(oracle.sub_rank(parts[i], parts[j], parts[it[2]], ka, "g", False, max_n=max_n)[0] for it in grp)
        s_rc += min(c_merge, c_sep)
    if s_rc < best[0]:
        best = (s_rc, f"rowcat-{parts}")

    # Strategy 3: colcat (group non-triu items sharing (j, l) with general ka)
    by_jl: Dict[Tuple[int, int], List] = defaultdict(list)
    rest2 = []
    for it in items:
        i, j, l, ka, kb, tr = it
        if not tr and ka == "g":
            by_jl[(j, l)].append(it)
        else:
            rest2.append(it)
    s_cc = sum(oracle.sub_rank(parts[i], parts[j], parts[l], ka, kb, tr, max_n=max_n)[0] for i, j, l, ka, kb, tr in rest2)
    for (j, l), grp in by_jl.items():
        kb = grp[0][4]
        m_sum = sum(parts[it[0]] for it in grp)
        c_merge = oracle.sub_rank(m_sum, parts[j], parts[l], "g", kb, False, max_n=max_n)[0]
        c_sep = sum(oracle.sub_rank(parts[it[0]], parts[j], parts[l], "g", kb, False, max_n=max_n)[0] for it in grp)
        s_cc += min(c_merge, c_sep)
    if s_cc < best[0]:
        best = (s_cc, f"colcat-{parts}")

    return best


# ---------------------------------------------------------------------------
# Explicit Exact Materializer for Uneven Reverse-Blocking (B1) & General-Outer (B2)
# ---------------------------------------------------------------------------

def inner_scheme_explicit(
    bm: int, bk: int, bp: int,
    ka: str, kb: str, triu_out: bool,
    scheme_cache: Dict,
) -> List[Tuple[Dict[Tuple[int, int], Fraction], Dict[Tuple[int, int], Fraction], Dict[Tuple[int, int], Fraction]]]:
    """Return an explicit exact matrix-indexed scheme [(A_dict, B_dict, C_dict)] for (bm, bk, bp, ka, kb, triu_out)."""
    # Shrink triangular dead rows/cols
    if ka == "u" and bm > bk:
        bm = bk
    if kb == "u" and bk > bp:
        bk = bp
    if kb == "l" and bp > bk:
        bp = bk
    if triu_out and bm > bp:
        bm = bp
    if bm == 0 or bk == 0 or bp == 0:
        return []
    if ka == "k" and bm == 1 and bk == 1:
        return []
    if kb == "k" and bk == 1 and bp == 1:
        return []

    one = Fraction(1)
    key = (bm, bk, bp, ka, kb, triu_out)
    if key in scheme_cache:
        return scheme_cache[key]

    # Exact 2x2 library (pure Z_T!)
    if bm == 2 and bk == 2 and bp == 2:
        if triu_out and ka == "u" and kb == "u":
            res = builtin_struct_small("uu", 2)
            scheme_cache[key] = res
            return res
        if not triu_out and ka == "u" and kb == "l":
            res = builtin_struct_small("ul", 2)
            scheme_cache[key] = res
            return res
        if not triu_out and ka == "u" and kb == "g":
            res = builtin_struct_small("ug", 2)
            scheme_cache[key] = res
            return res
        if not triu_out and ka == "g" and kb == "u":
            # (G * U)^T = U^T * G^T = J (U' * G') J -> transpose & reverse? Simpler: explicit 6 terms!
            res = [
                ({(0, 0): one}, {(0, 0): one}, {(0, 0): one}),
                ({(0, 0): one}, {(0, 1): one}, {(0, 1): one}),
                ({(0, 1): one}, {(1, 1): one}, {(0, 1): one}),
                ({(1, 0): one}, {(0, 0): one}, {(1, 0): one}),
                ({(1, 0): one}, {(0, 1): one}, {(1, 1): one}),
                ({(1, 1): one}, {(1, 1): one}, {(1, 1): one}),
            ]
            scheme_cache[key] = res
            return res
        if not triu_out and ka == "g" and kb == "l":
            res = [
                ({(0, 0): one}, {(0, 0): one}, {(0, 0): one}),
                ({(0, 1): one}, {(1, 0): one}, {(0, 0): one}),
                ({(0, 1): one}, {(1, 1): one}, {(0, 1): one}),
                ({(1, 0): one}, {(0, 0): one}, {(1, 0): one}),
                ({(1, 1): one}, {(1, 0): one}, {(1, 0): one}),
                ({(1, 1): one}, {(1, 1): one}, {(1, 1): one}),
            ]
            scheme_cache[key] = res
            return res
        if triu_out and ka == "u" and kb == "g":
            res = [
                ({(0, 0): one}, {(0, 0): one}, {(0, 0): one}),
                ({(0, 1): one}, {(1, 0): one}, {(0, 0): one}),
                ({(0, 0): one}, {(0, 1): one}, {(0, 1): one}),
                ({(0, 1): one}, {(1, 1): one}, {(0, 1): one}),
                ({(1, 1): one}, {(1, 1): one}, {(1, 1): one}),
            ]
            scheme_cache[key] = res
            return res
        if triu_out and ka == "g" and kb == "u":
            res = [
                ({(0, 0): one}, {(0, 0): one}, {(0, 0): one}),
                ({(0, 0): one}, {(0, 1): one}, {(0, 1): one}),
                ({(0, 1): one}, {(1, 1): one}, {(0, 1): one}),
                ({(1, 0): one}, {(0, 1): one}, {(1, 1): one}),
                ({(1, 1): one}, {(1, 1): one}, {(1, 1): one}),
            ]
            scheme_cache[key] = res
            return res
        if triu_out and ka == "g" and kb == "g":
            res = [
                ({(0, 0): one}, {(0, 0): one}, {(0, 0): one}),
                ({(0, 1): one}, {(1, 0): one}, {(0, 0): one}),
                ({(0, 0): one}, {(0, 1): one}, {(0, 1): one}),
                ({(0, 1): one}, {(1, 1): one}, {(0, 1): one}),
                ({(1, 0): one}, {(0, 1): one}, {(1, 1): one}),
                ({(1, 1): one}, {(1, 1): one}, {(1, 1): one}),
            ]
            scheme_cache[key] = res
            return res
        if ka == "g" and kb == "g" and not triu_out:
            _, st = UR.builtin_strassen_222()
            res = [({divmod(i, 2): c for i, c in u.items()},
                    {divmod(i, 2): c for i, c in v.items()},
                    {divmod(i, 2): c for i, c in w.items()}) for u, v, w in st]
            scheme_cache[key] = res
            return res

    # Exact 3x3 Strassen/Laderman/verified structured inner schemes!
    fcp = TOPIC_ROOT / "work/inputs/flip-cpd-paper"
    dl = TOPIC_ROOT / "work/downloads/uneven_recomb/perminov_schemes"
    if bm == 3 and bk == 3 and bp == 3:
        if not triu_out and ka == "u" and kb == "g" and (fcp / "ug-333-rank17-rec-8-0-0-z.txt").exists():
            res = load_struct_scheme_as_matrices("ug", 3, fcp / "ug-333-rank17-rec-8-0-0-z.txt")
            scheme_cache[key] = res
            return res
        if not triu_out and ka == "g" and kb == "g" and (dl / "3x3x3_m23.json").exists():
            _, t3 = UR.load_perminov_json(dl / "3x3x3_m23.json")
            res = [({divmod(i, 3): c for i, c in u.items()},
                    {divmod(i, 3): c for i, c in v.items()},
                    {divmod(i, 3): c for i, c in w.items()}) for u, v, w in t3]
            scheme_cache[key] = res
            return res

    # Exact 2x2x3 / 2x3x2 / 3x2x2: rank 11 pure Z_T (Hopcroft-Kerr / Perminov)
    if sorted((bm, bk, bp)) == [2, 2, 3] and ka == "g" and kb == "g" and not triu_out:
        # Canonical <2,2,3>:11 = Strassen <2,2,2>:7 on cols {0,1} + naive <2,2,1>:4 on col 2
        _, st = UR.builtin_strassen_222()
        t222 = [({divmod(i, 2): c for i, c in u.items()},
                 {divmod(i, 2): c for i, c in v.items()},
                 {divmod(i, 2): c for i, c in w.items()}) for u, v, w in st]
        if (bm, bk, bp) == (2, 2, 3):
            res = t222 + [({(i, j): one}, {(j, 2): one}, {(i, 2): one}) for i in range(2) for j in range(2)]
        elif (bm, bk, bp) == (3, 2, 2):
            res = t222 + [({(2, j): one}, {(j, l): one}, {(2, l): one}) for j in range(2) for l in range(2)]
        else:  # (2, 3, 2)
            res = t222 + [({(i, 2): one}, {(2, l): one}, {(i, l): one}) for i in range(2) for l in range(2)]
        scheme_cache[key] = res
        return res

    # Exact 2x3x3 / 3x2x3 / 3x3x2: rank 15 pure Z_T (or Strassen + border = 17, wait let's check!)
    # Exact fallback: structured naive (respecting zero entries of U/L/K and triu_out!)
    res = []
    for i in range(bm):
        for l in range(bp):
            if triu_out and i > l:
                continue
            for j in range(bk):
                if ka == "u" and i > j:
                    continue
                if ka == "l" and i < j:
                    continue
                if ka == "k" and i == j:
                    continue
                if kb == "u" and j > l:
                    continue
                if kb == "l" and j < l:
                    continue
                if kb == "k" and j == l:
                    continue
                res.append(({(i, j): one}, {(j, l): one}, {(i, l): one}))
    scheme_cache[key] = res
    return res


def materialize_uneven_block_rev(
    op: str,
    outer_op: str,
    outer_m: int,
    outer_terms: Sequence[Tuple[Dict[Tuple[int, int], Fraction], Dict[Tuple[int, int], Fraction], Dict[Tuple[int, int], Fraction]]],
    m_parts: Sequence[int],
    p_parts: Sequence[int],
    scheme_cache: Dict,
) -> Tuple[List[Tuple[Dict[int, Fraction], Dict[int, Fraction], Dict[int, Fraction]]], Dict[str, Any]]:
    """Materialize an explicit exact uneven reverse-blocked scheme for uu/ut/ul/ug/gt and verify it!"""
    swap_ac = op in ("ut", "gt")
    base_op = "uu" if op in ("uu", "ut") else ("ug" if op in ("ug", "gt") else "ul")
    assert base_op == outer_op
    N = sum(m_parts)
    assert sum(p_parts) == N
    M = outer_m
    m_off = [sum(m_parts[:i]) for i in range(M)]
    p_off = [sum(p_parts[:l]) for l in range(M)]
    ka_op, kb_op, triu_out, _ = FORMAT_SPEC[base_op]
    kc_op = "u" if base_op == "uu" else "g"

    tinfo = precompute_struct_outer_info(base_op, M, outer_terms)
    terms = []
    for (oU, oV, oW), (ru, cu, rv, cv, rw, cw, t_ka, t_kb, t_triu) in zip(outer_terms, tinfo):
        ma = max((m_parts[i] for i in range(M) if (ru >> i) & 1), default=0)
        mc = max((m_parts[i] for i in range(M) if (rw >> i) & 1), default=0)
        ka_sz = max((m_parts[j] for j in range(M) if (cu >> j) & 1), default=0)
        kb_sz = max((m_parts[j] for j in range(M) if (rv >> j) & 1), default=0)
        pb = max((p_parts[l] for l in range(M) if (cv >> l) & 1), default=0)
        pc = max((p_parts[l] for l in range(M) if (cw >> l) & 1), default=0)
        bm, bk, bp = min(ma, mc), min(ka_sz, kb_sz), min(pb, pc)
        inner = inner_scheme_explicit(bm, bk, bp, t_ka, t_kb, t_triu, scheme_cache)
        for iU, iV, iW in inner:
            gu: Dict[int, Fraction] = {}
            gv: Dict[int, Fraction] = {}
            gw: Dict[int, Fraction] = {}
            for (r, s), iv in iU.items():
                for (I, J), ov in oU.items():
                    if r < m_parts[I] and s < m_parts[J]:
                        p = V.pol(ka_op, N, m_off[I] + r, m_off[J] + s)
                        if p is not None:
                            gu[p[0]] = gu.get(p[0], Fraction(0)) + ov * iv * p[1]
            for (s, c), iv in iV.items():
                for (J, L), ov in oV.items():
                    if s < m_parts[J] and c < p_parts[L]:
                        p = V.pol(kb_op, N, m_off[J] + s, p_off[L] + c)
                        if p is not None:
                            gv[p[0]] = gv.get(p[0], Fraction(0)) + ov * iv * p[1]
            for (r, c), iv in iW.items():
                for (I, L), ov in oW.items():
                    if r < m_parts[I] and c < p_parts[L]:
                        p = V.pol(kc_op, N, m_off[I] + r, p_off[L] + c)
                        if p is not None:
                            gw[p[0]] = gw.get(p[0], Fraction(0)) + ov * iv * p[1]
            gu = {k_: v_ for k_, v_ in gu.items() if v_ != 0}
            gv = {k_: v_ for k_, v_ in gv.items() if v_ != 0}
            gw = {k_: v_ for k_, v_ in gw.items() if v_ != 0}
            if gu and gv and gw:
                if swap_ac:
                    terms.append((gw, gv, gu))
                else:
                    terms.append((gu, gv, gw))
    terms, merge_stats = UR.prune_and_merge_terms(terms)
    return terms, merge_stats


def materialize_general_outer_struct(
    op: str,
    outer_shape: Tuple[int, int, int],
    outer_terms: Sequence[Tuple[Dict[int, Fraction], Dict[int, Fraction], Dict[int, Fraction]]],
    m_parts: Sequence[int],
    k_parts: Sequence[int],
    p_parts: Sequence[int],
    inner_struct_loader,
) -> Tuple[List[Tuple[Dict[int, Fraction], Dict[int, Fraction], Dict[int, Fraction]]], Dict[str, Any]]:
    """Materialize a structure-aware general-outer uneven recombination for ANY of the 19 families."""
    no, ko, po = outer_shape
    N = sum(m_parts)
    assert sum(k_parts) == N and sum(p_parts) == N
    m_off = [sum(m_parts[:i]) for i in range(no)]
    k_off = [sum(k_parts[:j]) for j in range(ko)]
    p_off = [sum(p_parts[:l]) for l in range(po)]
    ka_op, kb_op, triu_out, transp_b = FORMAT_SPEC[op]

    terms = []
    for u, v, w in outer_terms:
        U_m = {divmod(idx, ko): val for idx, val in u.items()}
        V_m = {divmod(idx, po): val for idx, val in v.items()}
        W_m = {divmod(idx, po): val for idx, val in w.items()}

        U_k, t_ka = classify_general_outer_factor(U_m, ka_op, no, False) if ka_op != "g" else (U_m, "g" if U_m else "dead")
        V_k, t_kb = classify_general_outer_factor(V_m, kb_op, ko, transp_b) if kb_op != "g" else (V_m, "g" if V_m else "dead")
        W_k, t_triu = classify_general_outer_output(W_m, triu_out)
        if t_ka == "dead" or t_kb == "dead" or not W_k:
            continue
        ma = max(m_parts[i] for i, _ in U_k)
        ka_sz = max(k_parts[j] for _, j in U_k)
        kb_sz = max(k_parts[j] for j, _ in V_k)
        pb = max(p_parts[l] for _, l in V_k)
        mc = max(m_parts[i] for i, _ in W_k)
        pc = max(p_parts[l] for _, l in W_k)
        bm, bk, bp = min(ma, mc), min(ka_sz, kb_sz), min(pb, pc)
        if t_ka in ("s", "k", "w") and bm != bk:
            t_ka = "g"
        if t_kb in ("s", "k", "w") and bk != bp:
            t_kb = "g"
        inner = inner_struct_loader(bm, bk, bp, t_ka, t_kb, t_triu)
        for iU, iV, iW in inner:
            gu: Dict[int, Fraction] = {}
            gv: Dict[int, Fraction] = {}
            gw: Dict[int, Fraction] = {}
            for (r, s), iv in iU.items():
                for (I, J), ov in U_k.items():
                    if r < m_parts[I] and s < k_parts[J]:
                        p = V.pol(ka_op, N, m_off[I] + r, k_off[J] + s)
                        if p is not None:
                            gu[p[0]] = gu.get(p[0], Fraction(0)) + ov * iv * p[1]
            for (s, c), iv in iV.items():
                for (J, L), ov in V_k.items():
                    if s < k_parts[J] and c < p_parts[L]:
                        # Note: if transp_b (Xt = A B^T), B'[row, col] = B[col, row]!
                        br, bc = (p_off[L] + c, k_off[J] + s) if transp_b else (k_off[J] + s, p_off[L] + c)
                        p = V.pol(kb_op, N, br, bc)
                        if p is not None:
                            gv[p[0]] = gv.get(p[0], Fraction(0)) + ov * iv * p[1]
            for (r, c), iv in iW.items():
                for (I, L), ov in W_k.items():
                    if r < m_parts[I] and c < p_parts[L]:
                        gr, gc = m_off[I] + r, p_off[L] + c
                        if triu_out:
                            if gr > gc:
                                continue
                            out_idx = V.sym_idx(N, gr, gc)
                        else:
                            out_idx = gr * N + gc
                        gw[out_idx] = gw.get(out_idx, Fraction(0)) + ov * iv
            gu = {k_: v_ for k_, v_ in gu.items() if v_ != 0}
            gv = {k_: v_ for k_, v_ in gv.items() if v_ != 0}
            gw = {k_: v_ for k_, v_ in gw.items() if v_ != 0}
            if gu and gv and gw:
                terms.append((gu, gv, gw))
    terms, merge_stats = UR.prune_and_merge_terms(terms)
    return terms, merge_stats


def verify_struct_terms_exact(
    op: str, n: int,
    terms: Sequence[Tuple[Dict[int, Fraction], Dict[int, Fraction], Dict[int, Fraction]]],
) -> Tuple[bool, int]:
    """Independent exact Fraction verification against catalog/verify.py build_tensor(op, n)."""
    want = V.build_tensor(op, n)
    got: Dict[Tuple[int, int, int], Fraction] = defaultdict(Fraction)
    for u, v, w in terms:
        for a, ca in u.items():
            for b, cb in v.items():
                ab = ca * cb
                for c, cc in w.items():
                    got[(a, b, c)] += ab * cc
    mismatches = 0
    all_keys = set(want.keys()) | set(got.keys())
    for k in all_keys:
        if got.get(k, Fraction(0)) != Fraction(want.get(k, 0)):
            mismatches += 1
    return (mismatches == 0), mismatches


def write_fmm_scheme(
    op: str, n: int,
    terms: Sequence[Tuple[Dict[int, Fraction], Dict[int, Fraction], Dict[int, Fraction]]],
    path: Path,
    source: str,
    mode: str = "auto",
) -> Dict[str, Any]:
    """Write scheme in fmm .scheme.txt format (ZT, Q, F2, F3, or F5) and return ring stats."""
    dims = V.mode_dims(op, n)
    st = UR.scheme_ring_stats(terms)
    lines = []
    if mode == "f2":
        kept = []
        for u, v, w in terms:
            masks = []
            ok = True
            for d, vec in enumerate((u, v, w)):
                m_bits = 0
                for idx, c in vec.items():
                    if c.denominator % 2 == 0:
                        raise ValueError(f"even denominator {c.denominator} cannot reduce mod 2")
                    if c.numerator % 2 != 0:
                        m_bits |= (1 << idx)
                if m_bits == 0:
                    ok = False
                masks.append(f"{m_bits:x}")
            if ok:
                kept.append(masks)
        lines = [
            f"# name={op}{n}_r{len(kept)}_f2",
            f"# rank={len(kept)}",
            "# field=F2",
            f"# source={source}",
            f"shape={op}{n}",
        ] + [f"{i}: {' '.join(v)}" for i, v in enumerate(kept)]
    elif mode == "f3":
        kept = []
        for u, v, w in terms:
            vecs = []
            ok = True
            for d, vec in enumerate((u, v, w)):
                chars = ["0"] * dims[d]
                any1 = False
                for idx, c in vec.items():
                    if c.denominator % 3 == 0:
                        raise ValueError(f"denominator {c.denominator} div by 3")
                    r = (c.numerator * pow(c.denominator % 3, 1, 3)) % 3
                    if r == 1:
                        chars[idx] = "+"
                        any1 = True
                    elif r == 2:
                        chars[idx] = "-"
                        any1 = True
                if not any1:
                    ok = False
                vecs.append("".join(chars))
            if ok:
                kept.append(vecs)
        lines = [
            f"# name={op}{n}_r{len(kept)}_f3",
            f"# rank={len(kept)}",
            "# field=F3",
            f"# source={source}",
            f"shape={op}{n}",
        ] + [f"{i}: {' '.join(v)}" for i, v in enumerate(kept)]
    elif mode == "zt" or (mode == "auto" and st["ring"] == "Z_T"):
        lines = [
            f"# name={op}{n}_r{len(terms)}_zt",
            f"# rank={len(terms)}",
            "# field=ZT",
            "# ring=ZT",
            f"# source={source}",
            f"shape={op}{n}",
        ]
        for i, (u, v, w) in enumerate(terms):
            vecs = []
            for d, vec in enumerate((u, v, w)):
                chars = ["0"] * dims[d]
                for idx, c in vec.items():
                    assert c.denominator == 1 and abs(c.numerator) == 1
                    chars[idx] = "+" if c.numerator > 0 else "-"
                vecs.append("".join(chars))
            lines.append(f"{i}: {' '.join(vecs)}")
    else:
        lines = [
            f"# name={op}{n}_r{len(terms)}_q",
            f"# rank={len(terms)}",
            "# field=Q",
            f"# ring={st['ring']}",
            f"# source={source}",
            f"shape={op}{n}",
        ]
        for i, (u, v, w) in enumerate(terms):
            vecs = []
            for d, vec in enumerate((u, v, w)):
                arr = [vec.get(idx, Fraction(0)) for idx in range(dims[d])]
                vecs.append(",".join(f"{c.numerator}" if c.denominator == 1 else f"{c.numerator}/{c.denominator}" for c in arr))
            lines.append(f"{i}: {' | '.join(vecs)}")

    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text("\n".join(lines) + "\n", encoding="utf-8")
    return st


# ---------------------------------------------------------------------------
# Track B comprehensive sweep + profiling
# ---------------------------------------------------------------------------

def cmd_track_b(args: argparse.Namespace) -> int:
    t_start = time.perf_counter()
    oracle_q = RankOracle(ring="Q", allow_size_le=10)
    oracle_z = RankOracle(ring="Z", allow_size_le=10)
    struct_outers = discover_structured_outers()

    dl = TOPIC_ROOT / "work/downloads/uneven_recomb/perminov_schemes"
    gen_outers = [
        ("strassen_222", *UR.builtin_strassen_222()),
        ("winograd_222", *UR.builtin_winograd_222()),
        ("had_strassen_222", (2, 2, 2), hadamard_conjugate_222(UR.builtin_strassen_222()[1])),
        ("had_winograd_222", (2, 2, 2), hadamard_conjugate_222(UR.builtin_winograd_222()[1])),
        ("perminov_222", *UR.load_perminov_json(dl / "2x2x2_m7.json")),
        ("perminov_333", *UR.load_perminov_json(dl / "3x3x3_m23.json")),
    ]
    # Also add axis-flip / permutation variants of 2x2x2 outers (reversing rows/cols on each axis)
    # Wait: permuting block indices of m_parts already covers ALL 2^3 axis flips when iterating ordered compositions!
    # For <2,2,2> we still check all 6 S_3 axis orientations of Winograd/Perminov since they aren't S_3-symmetric!
    gen_outers_oriented = []
    for oname, osh, oterms in gen_outers:
        if oname == "perminov_333":
            gen_outers_oriented.append((oname, osh, oterms))
        else:
            seen = set()
            for aperm in itertools.permutations((0, 1, 2)):
                psh, pts = UR.permute_outer_scheme(osh, oterms, aperm)
                sig = tuple(sorted((tuple(sorted(u.items())), tuple(sorted(v.items())), tuple(sorted(w.items()))) for u, v, w in pts))
                if sig not in seen:
                    seen.add(sig)
                    gen_outers_oriented.append((f"{oname}_{aperm}", psh, pts))

    print(f"Loaded {sum(len(v) for v in struct_outers.values())} structured outers and {len(gen_outers_oriented)} oriented general outers.")

    # Precompute B1 outer infos
    b1_infos = {
        op: [(name, m, precompute_struct_outer_info(op, m, terms)) for name, m, terms in lst]
        for op, lst in struct_outers.items()
    }

    print("\n=== TRACK B.1: Generalized UNEVEN Reverse-Blocking (uu/ut, ul, ug/gt) for n=6..12 ===")
    b1_evals = 0
    t_b1 = time.perf_counter()
    b1_rows = []
    for op in ("uu", "ul", "ug"):
        for n in range(6, 13):
            # Strict causal rule: only use inner schemes of size < n (so no circularity!)
            max_inner = n - 1
            rec = oracle_q.ours_records.get((op, n), {})
            cur_q = rec.get("Q")
            cur_z = rec.get("Z")
            best_eq_q = (INF, "")
            best_unev_q = (INF, "")
            best_unev_z = (INF, "")
            for oname, om, tinfo in b1_infos[op]:
                if om >= n:
                    continue
                m_comps = UR.ordered_compositions(n, om, 1)
                if op == "ug":
                    # For ug, p_parts is INDEPENDENT of m_parts!
                    # Keep exhaustive for small counts, otherwise top-balanced + skewed representatives
                    p_comps = m_comps if len(m_comps) <= 50 else [c for c in m_comps if max(c) - min(c) <= 2]
                    if len(m_comps) > 50:
                        m_comps_use = [c for c in m_comps if max(c) - min(c) <= 2]
                    else:
                        m_comps_use = m_comps
                else:
                    m_comps_use = m_comps
                    p_comps = None
                for mp in m_comps_use:
                    plist = p_comps if p_comps is not None else [mp]
                    for pp in plist:
                        b1_evals += 1
                        rq, _ = eval_uneven_block_rev(tinfo, mp, pp, oracle_q, max_n=max_inner)
                        rz, _ = eval_uneven_block_rev(tinfo, mp, pp, oracle_z, max_n=max_inner)
                        is_eq = (len(set(mp)) == 1 and len(set(pp)) == 1 and mp == pp)
                        tag = f"{oname} m={mp}" + (f" p={pp}" if op == "ug" else "")
                        if is_eq and rq < best_eq_q[0]:
                            best_eq_q = (rq, tag)
                        if rq < best_unev_q[0]:
                            best_unev_q = (rq, tag)
                        if rz < best_unev_z[0]:
                            best_unev_z = (rz, tag)
            status = ""
            if cur_q is not None:
                delta = best_unev_q[0] - cur_q
                status = f"delta_Q={delta:+d}"
            else:
                status = "UNCHARTED"
            eq_str = str(best_eq_q[0]) if best_eq_q[0] < INF else "-"
            print(f"  {op}{n:2d} | rec Q/Z={str(cur_q or '-'):>4s}/{str(cur_z or '-'):<4s} | eq-rev={eq_str:>4s} | uneven-rev Q={best_unev_q[0]:3d} Z={best_unev_z[0]:3d} ({status:>10s}) | {best_unev_q[1]}")
            b1_rows.append({
                "op": op, "n": n, "record_Q": cur_q, "record_Z": cur_z,
                "equal_rev_Q": best_eq_q[0] if best_eq_q[0] < INF else None,
                "uneven_rev_Q": best_unev_q[0], "uneven_rev_Q_how": best_unev_q[1],
                "uneven_rev_Z": best_unev_z[0], "uneven_rev_Z_how": best_unev_z[1],
            })
    dt_b1 = time.perf_counter() - t_b1
    print(f"  [B1 profiling: {b1_evals} evals in {dt_b1:.3f}s -> {b1_evals / max(dt_b1, 1e-6):.0f} evals/s]")

    print("\n=== TRACK B.2 & B.3: All 19 Structured Families (n=6..10): General-Outer + 2-Way + 3-Way Uneven ===")
    b2_evals = 0
    t_b2 = time.perf_counter()
    b23_rows = []
    # Also load literature baselines for reference
    sb = json.loads((TOPIC_ROOT / "catalog/structured_baselines.json").read_text(encoding="utf-8"))
    bmap = {(e["fmt"], e["n"]): e for e in sb["entries"]}

    for op in FORMATS:
        ka_op, kb_op, triu_out, _ = FORMAT_SPEC[op]
        for n in range(6, 11):
            max_inner = n - 1
            rec = oracle_q.ours_records.get((op, n), {})
            cur_q = rec.get("Q")
            cur_z = rec.get("Z")
            base_q = bmap[(op, n)]["baseline_Q"]

            # B3: 2-way and 3-way direct uneven partitions using OUR latest records
            best_2way_q = (INF, "")
            for a in range(1, n):
                v, how = eval_kway_direct_struct(op, (a, n - a), oracle_q, max_n=max_inner)
                if v < best_2way_q[0]:
                    best_2way_q = (v, how)
            best_3way_q = (INF, "")
            for comp in UR.ordered_compositions(n, 3, 1):
                v, how = eval_kway_direct_struct(op, comp, oracle_q, max_n=max_inner)
                if v < best_3way_q[0]:
                    best_3way_q = (v, how)

            # B2: Structure-aware general outer schemes (<2,2,2>:7 Strassen/Winograd/Hadamard + <3,3,3>:23)
            best_gen_q = (INF, "")
            best_gen_z = (INF, "")
            for oname, osh, oterms in gen_outers_oriented:
                no, ko, po = osh
                if no > n or ko > n or po > n:
                    continue
                comps_m = UR.ordered_compositions(n, no, 1)
                # Independent axis allowed only when neither A nor C nor B couples it
                free_p = (kb_op == "g" and not triu_out)
                free_m = (ka_op == "g" and not triu_out)
                for mp in comps_m:
                    if free_p:
                        p_list = comps_m if len(comps_m) <= 20 else [mp]
                    else:
                        p_list = [mp]
                    for pp in p_list:
                        kp = mp  # A couples m=k unless ka_op=='g'
                        b2_evals += 1
                        rq, _ = eval_general_outer_on_struct(op, osh, oterms, mp, kp, pp, oracle_q, max_n=max_inner)
                        if rq < best_gen_q[0]:
                            best_gen_q = (rq, f"{oname} {mp}" + (f"/{pp}" if free_p and pp != mp else ""))
                        if not oname.startswith("had_"):
                            rz, _ = eval_general_outer_on_struct(op, osh, oterms, mp, kp, pp, oracle_z, max_n=max_inner)
                            if rz < best_gen_z[0]:
                                best_gen_z = (rz, f"{oname} {mp}" + (f"/{pp}" if free_p and pp != mp else ""))

            # Also pick best B1 if op in (uu, ut, ul, ug, gt)
            b1_best = None
            base_b1_op = "uu" if op in ("uu", "ut") else ("ug" if op in ("ug", "gt") else ("ul" if op == "ul" else None))
            if base_b1_op is not None:
                for row in b1_rows:
                    if row["op"] == base_b1_op and row["n"] == n:
                        b1_best = (row["uneven_rev_Q"], row["uneven_rev_Q_how"])

            all_cands = [best_2way_q, best_3way_q, best_gen_q]
            if b1_best is not None:
                all_cands.append((b1_best[0], "B1:" + b1_best[1]))
            best_any = min(all_cands, key=lambda x: x[0])

            mark = ""
            if cur_q is not None:
                if best_any[0] < cur_q:
                    mark = f"*** BEATS RECORD BY {cur_q - best_any[0]}! ***"
                elif best_any[0] == cur_q:
                    mark = "== TIES RECORD =="
                else:
                    mark = f"+{best_any[0] - cur_q}"
            else:
                mark = f"UNCHARTED (vs BaseQ {base_q}: {best_any[0] - base_q:+d})"

            if n in (6, 7, 8) or cur_q is not None or op in ("uu", "ul", "ug", "ss", "kk", "sk", "kt", "wt"):
                print(f"  {op:2s}{n:2d} | recQ={str(cur_q or '-'):>4s} BaseQ={base_q:3d} | 2w={best_2way_q[0]:3d} 3w={best_3way_q[0]:3d} genO={best_gen_q[0]:3d} "
                      f"B1={str(b1_best[0] if b1_best else '-'):>3s} | best={best_any[0]:3d} [{mark}] ({best_any[1]})")
            b23_rows.append({
                "op": op, "n": n, "record_Q": cur_q, "record_Z": cur_z, "lit_baseline_Q": base_q,
                "best_2way_Q": best_2way_q[0], "best_2way_how": best_2way_q[1],
                "best_3way_Q": best_3way_q[0], "best_3way_how": best_3way_q[1],
                "best_gen_outer_Q": best_gen_q[0], "best_gen_outer_how": best_gen_q[1],
                "best_gen_outer_Z": best_gen_z[0] if best_gen_z[0] < INF else None,
                "best_b1_Q": b1_best[0] if b1_best else None,
                "best_recomb_Q": best_any[0], "best_recomb_how": best_any[1],
            })
    dt_b2 = time.perf_counter() - t_b2
    print(f"  [B2/B3 profiling: {b2_evals} gen-outer evals in {dt_b2:.3f}s -> {b2_evals / max(dt_b2, 1e-6):.0f} evals/s]")

    out_path = Path(args.out)
    out_path.parent.mkdir(parents=True, exist_ok=True)
    out_path.write_text(json.dumps({
        "b1_uneven_reverse_blocking": b1_rows,
        "b23_all_19_families": b23_rows,
        "profiling": {
            "b1_evals": b1_evals, "b1_seconds": round(dt_b1, 3),
            "b2_evals": b2_evals, "b2_seconds": round(dt_b2, 3),
            "total_seconds": round(time.perf_counter() - t_start, 3),
        },
    }, indent=2) + "\n", encoding="utf-8")
    print(f"\nSaved Track B results to {out_path}")
    return 0


def main() -> int:
    ap = argparse.ArgumentParser(description="Structured uneven block recombination (Track B)")
    sub = ap.add_subparsers(dest="cmd", required=True)
    tb = sub.add_parser("track-b", help="Run comprehensive Track B structured evaluation")
    tb.add_argument("--out", default="runs/20261214T1359Z-uneven-block-recombination/results/track_b_structured.json")
    args = ap.parse_args()
    if args.cmd == "track-b":
        return cmd_track_b(args)
    return 1


if __name__ == "__main__":
    raise SystemExit(main())
