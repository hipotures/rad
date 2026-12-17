#!/usr/bin/env python3
"""Wave 2 - exact tensor-preserving (stabilizer) seed diversification.

For a structured product with first factor A living in the FULL n x n matrix space
and second factor B living in the UPPER-TRIANGULAR space (i <= j), the map

    (A, B) -> (A P, P^-1 B),   P = I + s E_ij,  i < j,  s in {+1, -1}

is an invertible linear action on the input spaces that preserves the product,
because (A P)(P^-1 B) = A B. It is therefore a stabilizer element of the
multiplication tensor, not an arbitrary independent basis change producing a
different tensor.

If  T(A,B) = sum_k a_k(A) b_k(B) W_k  is a rank-R scheme for the tensor, then

    a'_k(A) := a_k(A P),   b'_k(B) := b_k(P^-1 B),   W'_k := W_k

is again an exact rank-R scheme for the SAME tensor, generally with different
linear forms and different coefficient sparsity. The search heuristics of the
ternary walk are sensitive to those forms, so the transformed schemes are
candidate starting seeds. There is no guarantee that a transformed scheme stays
inside {-1,0,1}; every candidate is checked exactly and rejected otherwise.

Derivation used below (row-major A index = r*n + c; B index = bidx(r,c) over i<=j):

    (A P)[r,t] = A[r,t] + s * delta_{t,q} * A[r,p]
      => U'[r,p] = U[r,p] + s * U[r,q]              (column p gains s * column q)

    (P^-1 B)[r,t] = B[r,t] - s * delta_{r,p} * B[q,t]
      => V'[q,t] = V[q,t] - s * V[p,t]  for all t >= q   (row q gains -s * row p)

The output factor W is untouched. Ground truth is the engine verifier
`fmm verify-struct <op> <n> <file>` which must report mismatches=0.

CPU-only in this campaign: no CUDA kernel is modified.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import shutil
import subprocess
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from fmm_trial import is_all_ternary, log, read_scheme_nnz  # noqa: E402


FULL = "full"  # mask covers all n*n matrix positions (i, j)
TRI = "tri"    # mask covers the structured subspace i <= j only


def coord_set(n: int, layout: str) -> list[tuple[int, int]]:
    return (
        [(i, j) for i in range(n) for j in range(n)]
        if layout == FULL
        else [(i, j) for i in range(n) for j in range(i, n)]
    )


def layout_for(length: int, n: int) -> str:
    if length == n * n:
        return FULL
    if length == n * (n + 1) // 2:
        return TRI
    raise ValueError(f"mask length {length} is neither full ({n * n}) nor triangular ({n * (n + 1) // 2})")


def parse_scheme(path: Path, n_expected: int) -> tuple[str, list[list[str]]]:
    """Return (rank_declared, terms) with terms[k] = [maskA, maskB, maskC].

    `shape=` is a format code string such as `shape=uu6` (structcheck.rs), not a
    dimension tuple, so the per-factor layouts are taken from the measured mask
    lengths instead of from the header.
    """
    rank_declared = None
    terms: list[list[str]] = []
    for line in path.read_text(encoding="utf-8").splitlines():
        s = line.strip()
        if s.startswith("# rank="):
            rank_declared = s.split("=", 1)[1].strip()
            continue
        if not s or s.startswith("#") or s.startswith("shape="):
            continue
        if ":" not in s:
            continue
        idx, _, body = s.partition(":")
        if not idx.strip().isdigit():
            continue
        fields = body.split()
        if len(fields) != 3:
            raise ValueError(f"{path}: expected 3 factor masks, got {len(fields)}")
        terms.append(fields)
    if not terms:
        raise ValueError(f"{path}: no term lines")
    for k, (ma, mb, mc) in enumerate(terms):
        if not (len(ma) == len(terms[0][0]) and len(mb) == len(terms[0][1]) and len(mc) == len(terms[0][2])):
            raise ValueError(f"{path}: ragged mask lengths at term {k}")
        layout_for(len(ma), n_expected)
        layout_for(len(mb), n_expected)
        layout_for(len(mc), n_expected)
    return (rank_declared or str(len(terms))), terms


def mask_layouts(terms: list[list[str]], n: int) -> tuple[str, str, str]:
    return (
        layout_for(len(terms[0][0]), n),
        layout_for(len(terms[0][1]), n),
        layout_for(len(terms[0][2]), n),
    )


def masks_to_vecs(terms: list[list[str]], la: int, lb: int, lc: int):
    """Convert '+'/'-'/'0' masks to integer coefficient vectors per term."""
    CH = {"+": 1, "-": -1, "0": 0}
    out = []
    for k, (ma, mb, mc) in enumerate(terms):
        if len(ma) != la or len(mb) != lb or len(mc) != lc:
            raise ValueError(f"term {k}: mask lengths {len(ma)},{len(mb)},{len(mc)}")
        try:
            a = [CH[c] for c in ma]
            b = [CH[c] for c in mb]
            c = [CH[c] for c in mc]
        except KeyError as exc:
            raise ValueError(f"term {k}: non-ternary mask character {exc}") from exc
        out.append((a, b, c))
    return out


def vecs_to_masks(vecs) -> list[list[str]]:
    M = {1: "+", -1: "-", 0: "0"}
    return [["".join(M[v] for v in a), "".join(M[v] for v in b), "".join(M[v] for v in c)]
            for a, b, c in vecs]


def apply_shear(
    vecs,
    n: int,
    p: int,
    q: int,
    s: int,
    lay_a: str,
    lay_b: str,
):
    """Apply the stabilizer element P = I + s E_pq (p < q) to every term.

    Factor A (left multiplicand) is pulled back along A -> A P, factor B (right
    multiplicand) along B -> P^-1 B. A coefficient that is not a coordinate of the
    structured subspace is identically zero and the corresponding update is skipped,
    which is exactly what the derivation in the module docstring gives.

    Returns (new_vecs, ring_violations). Coefficients outside {-1,0,1} are kept in
    the integer vectors so the caller can count violations before rejecting.
    """
    a_coords = coord_set(n, lay_a)
    b_coords = coord_set(n, lay_b)
    a_pos = {rc: i for i, rc in enumerate(a_coords)}
    b_pos = {rc: i for i, rc in enumerate(b_coords)}
    a_shear = [
        (a_pos[(r, p)], a_pos[(r, q)])
        for r in range(n)
        if (r, p) in a_pos and (r, q) in a_pos
    ]
    b_shear = [
        (b_pos[(q, t)], b_pos[(p, t)])
        for t in range(n)
        if (q, t) in b_pos and (p, t) in b_pos
    ]
    violations = 0
    new_vecs = []
    for a, b, c in vecs:
        a2 = list(a)
        b2 = list(b)
        for dst, src in a_shear:
            a2[dst] = a2[dst] + s * a[src]
        for dst, src in b_shear:
            b2[dst] = b2[dst] - s * b[src]
        violations += sum(1 for v in a2 if v < -1 or v > 1) + sum(1 for v in b2 if v < -1 or v > 1)
        violations += sum(1 for v in c if v < -1 or v > 1)
        new_vecs.append((a2, b2, list(c)))
    return new_vecs, violations


def write_scheme(dst: Path, name: str, shape_code: str, terms: list[list[str]]) -> None:
    lines = [f"# name={name}", f"# rank={len(terms)}", "# field=ZT", f"shape={shape_code}"]
    for k, (ma, mb, mc) in enumerate(terms):
        lines.append(f"{k}: {ma} {mb} {mc}")
    dst.write_text("\n".join(lines) + "\n", encoding="utf-8")


def canonical_key(terms: list[list[str]]) -> str:
    """Scheme identity up to term permutation and the term-level sign gauge.

    A rank-one term (U, V, W) is unchanged by simultaneously negating any two of
    its three factors, so each term is reduced to the lexicographically smallest
    of the four equivalent representations before the multiset is hashed.
    """

    def neg(mask: str) -> str:
        return "".join("+" if ch == "-" else "-" if ch == "+" else ch for ch in mask)

    canon = []
    for ma, mb, mc in terms:
        reps = (
            (ma, mb, mc),
            (neg(ma), neg(mb), mc),
            (ma, neg(mb), neg(mc)),
            (neg(ma), mb, neg(mc)),
        )
        canon.append(min(reps))
    return hashlib.sha256("\n".join(sorted("|".join(c) for c in canon)).encode()).hexdigest()[:16]


def verify(fmm: str, op: str, n: int, scheme: Path) -> dict:
    proc = subprocess.run([fmm, "verify-struct", op, str(n), str(scheme)],
                          capture_output=True, text=True, timeout=1800)
    line = (proc.stdout or "").strip().splitlines()
    line = line[-1] if line else ""
    kv = dict(__import__("re").findall(r"(\w+)=([^\s]+)", line))
    return {
        "mismatches": int(kv["mismatches"]) if kv.get("mismatches", "").isdigit() else None,
        "rank": int(kv["rank"]) if "rank" in kv else None,
        "nnz": int(kv["nnz"]) if "nnz" in kv else None,
        "maxden": int(kv["maxden"]) if "maxden" in kv else None,
        "raw": line[:200],
        "stderr": (proc.stderr or "").strip()[:200],
    }


def read_shape_code(path: Path) -> str:
    for line in path.read_text(encoding="utf-8").splitlines():
        s = line.strip()
        if s.startswith("shape="):
            return s.split("=", 1)[1].strip()
    raise ValueError(f"{path}: no shape= header")


def apply_diag(
    vecs,
    n: int,
    signs: tuple[int, ...],
    lay_a: str,
    lay_b: str,
):
    """Apply the diagonal stabilizer element P = diag(signs), signs in {+1,-1}.

    (A D)(D^-1 B) = A B with D^-1 = D, and right multiplication by a diagonal map
    keeps the upper-triangular subspace invariant, so this is again an exact
    tensor-preserving action. Coefficients only change sign, so the ternary ring
    is always preserved (which is why this subgroup is also a useful control for
    testing whether the walk dynamics are equivariant under exact symmetries).
    """
    a_coords = coord_set(n, lay_a)
    b_coords = coord_set(n, lay_b)
    out = []
    for a, b, c in vecs:
        a2 = [v * signs[j] for v, (i, j) in zip(a, a_coords)]
        b2 = [v * signs[i] for v, (i, j) in zip(b, b_coords)]
        out.append((a2, b2, list(c)))
    return out, 0


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--fmm", required=True)
    ap.add_argument("--work", required=True, help="ignored scratch directory")
    ap.add_argument("--results", required=True, help="jsonl to append (tracked)")
    ap.add_argument(
        "--seed",
        action="append",
        required=True,
        help="spec=<op>:<n>:<scheme path>; repeatable",
    )
    ap.add_argument(
        "--depth2",
        action="store_true",
        help="also enumerate bounded products of two elementary shears",
    )
    ap.add_argument(
        "--diagonal",
        action="store_true",
        help="also enumerate the diagonal sign stabilizer diag(+-1)",
    )
    args = ap.parse_args()

    out = Path(args.results)
    out.parent.mkdir(parents=True, exist_ok=True)
    sink = out.open("a", encoding="utf-8")

    for spec in args.seed:
        op, n_s, path_s = spec.split(":", 2)
        seed_path = Path(path_s)
        n = int(n_s)
        rank_s, terms = parse_scheme(seed_path, n)
        rank = int(rank_s)
        if rank != len(terms):
            raise SystemExit(f"{seed_path}: header rank {rank} != {len(terms)} term lines")
        lay_a, lay_b, lay_c = mask_layouts(terms, n)
        shape_code = read_shape_code(seed_path)
        la, lb, lc = len(terms[0][0]), len(terms[0][1]), len(terms[0][2])
        if lay_c != lay_a and lay_c != lay_b:
            raise SystemExit(f"{seed_path}: unexpected output factor layout {lay_c}")
        vecs = masks_to_vecs(terms, la, lb, lc)
        base_key = canonical_key(terms)
        base_nnz = read_scheme_nnz(seed_path)

        # Independent check that the tracked seed itself verifies before transforming.
        base_ver = verify(args.fmm, op, n, seed_path)
        log(
            f"{op}{n}: seed rank={rank} nnz={base_nnz} seed_mismatches={base_ver['mismatches']} "
            f"layouts A={lay_a}/{la} B={lay_b}/{lb} C={lay_c}/{lc}"
        )

        work_dir = Path(args.work) / "wave2" / f"{op}{n}"
        cand_dir = work_dir / "candidates"
        cand_dir.mkdir(parents=True, exist_ok=True)
        keep = work_dir / "valid"
        keep.mkdir(exist_ok=True)

        seen = {base_key}
        counts = {"valid": 0, "duplicate": 0, "ring": 0, "verify": 0, "checked": 0}

        def consider(kind: str, tid: str, tv, fname: str) -> None:
            counts["checked"] += 1
            viol = sum(1 for t in tv for v in t[0] if v < -1 or v > 1)
            viol += sum(1 for t in tv for v in t[1] if v < -1 or v > 1)
            viol += sum(1 for t in tv for v in t[2] if v < -1 or v > 1)
            rec = {
                "phase": "wave2-transform",
                "utc": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
                "fmt": f"{op}{n}",
                "op": op,
                "n": n,
                "transform_kind": kind,
                "P": tid,
                "seed_scheme": str(seed_path),
                "seed_rank": rank,
                "seed_nnz": base_nnz,
                "layouts": {"A": lay_a, "B": lay_b, "C": lay_c},
                "ring_violations": viol,
            }
            if viol:
                rec["accepted"] = False
                rec["reject_reason"] = "coefficients_outside_ternary"
                counts["ring"] += 1
                sink.write(json.dumps(rec) + "\n")
                return
            cand_terms = vecs_to_masks(tv)
            key = canonical_key(cand_terms)
            cand_path = cand_dir / fname
            write_scheme(cand_path, cand_path.stem, shape_code, cand_terms)
            cand_nnz = read_scheme_nnz(cand_path)
            tern_ok = is_all_ternary(cand_path)
            dup = key in seen
            ver = {"mismatches": None, "rank": None, "maxden": None} if dup else verify(args.fmm, op, n, cand_path)
            rec.update(
                {
                    "candidate_path": str(cand_path),
                    "candidate_nnz": cand_nnz,
                    "nnz_delta": cand_nnz - base_nnz,
                    "ternary_ok": tern_ok,
                    "verify_rank": ver["rank"],
                    "verify_mismatches": ver["mismatches"],
                    "verify_maxden": ver["maxden"],
                    "canonical_key": key,
                }
            )
            accepted = bool(tern_ok and not dup and ver["mismatches"] == 0 and ver["maxden"] == 1)
            rec["accepted"] = accepted
            if dup:
                rec["reject_reason"] = "duplicate_up_to_signed_permutation"
                counts["duplicate"] += 1
            elif not accepted:
                rec["reject_reason"] = "verification_failed"
                counts["verify"] += 1
            else:
                counts["valid"] += 1
                shutil.copyfile(cand_path, keep / cand_path.name)
            seen.add(key)
            sink.write(json.dumps(rec) + "\n")

        # Primary spec: elementary unimodular P = I + s E_ij, i < j, s = +-1.
        for p in range(n):
            for q in range(p + 1, n):
                for s in (1, -1):
                    tv, _ = apply_shear(vecs, n, p, q, s, lay_a, lay_b)
                    consider("shear1", f"I+{s:+d}E_{p}{q}", tv, f"{op}{n}_s1_p{p}_q{q}_s{s:+d}.scheme.txt")
        sink.flush()
        log(
            f"{op}{n}: shear1 checked={counts['checked']} valid={counts['valid']} "
            f"duplicate={counts['duplicate']} ring_rejected={counts['ring']} "
            f"verify_failed={counts['verify']}"
        )

        # Extension (still an exact stabilizer action): bounded products of two
        # elementary shears, i.e. transformations mixing three or more terms whose
        # intermediate single-shear states may be non-ternary.
        if args.depth2:
            base_checked = counts["checked"]
            pairs = [(p, q, s) for p in range(n) for q in range(p + 1, n) for s in (1, -1)]
            for (p1, q1, s1) in pairs:
                v1, _ = apply_shear(vecs, n, p1, q1, s1, lay_a, lay_b)
                for (p2, q2, s2) in pairs:
                    tv, _ = apply_shear(v1, n, p2, q2, s2, lay_a, lay_b)
                    consider(
                        "shear2",
                        f"(I{s1:+d}E_{p1}{q1})(I{s2:+d}E_{p2}{q2})",
                        tv,
                        f"{op}{n}_s2_{p1}{q1}{s1}_{p2}{q2}{s2}.scheme.txt",
                    )
            sink.flush()
            log(
                f"{op}{n}: shear2 added={counts['checked'] - base_checked} cumulative "
                f"valid={counts['valid']} duplicate={counts['duplicate']} ring={counts['ring']}"
            )

        # Control subgroup: diagonal sign stabilizer, always ternary, used to test
        # whether the walk dynamics are equivariant under an exact tensor symmetry.
        if args.diagonal:
            base_checked = counts["checked"]
            for bits in range(1 << n):
                signs = tuple(-1 if (bits >> i) & 1 else 1 for i in range(n))
                tv, _ = apply_diag(vecs, n, signs, lay_a, lay_b)
                consider("diag", "diag(" + "".join("+" if s == 1 else "-" for s in signs) + ")", tv,
                         f"{op}{n}_diag_{''.join('1' if s == -1 else '0' for s in signs)}.scheme.txt")
            sink.flush()
            log(
                f"{op}{n}: diag added={counts['checked'] - base_checked} cumulative "
                f"valid={counts['valid']} duplicate={counts['duplicate']}"
            )

    sink.close()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
