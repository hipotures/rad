#!/usr/bin/env python3
"""Verify all downloaded external T_{3,3,3} rank-23 schemes and normalize to check.py convention."""
import json, zipfile, struct, hashlib
from collections import Counter
from fractions import Fraction
from math import gcd, lcm
from pathlib import Path

BASE = Path("/home/user/DEV/rad/research/matmul3x3-frontier/work/swarm-nonbin")
INP = BASE / "inputs"

def trans_row(r):
    return [r[3*j + i] for i in range(3) for j in range(3)]

def verify_z_fast(u, v, w):
    # u, v, w: 23x9 ints
    nz_u = [[(i, r[i]) for i in range(9) if r[i] != 0] for r in u]
    nz_v = [[(j, r[j]) for j in range(9) if r[j] != 0] for r in v]
    nz_w = [[(k, r[k]) for k in range(9) if r[k] != 0] for r in w]
    acc = [0] * 729
    for t in range(23):
        ut, vt, wt = nz_u[t], nz_v[t], nz_w[t]
        for i, ui in ut:
            bi = i * 81
            for j, vj in vt:
                uv = ui * vj
                bij = bi + j * 9
                for k, wk in wt:
                    acc[bij + k] += uv * wk
    for i in range(9):
        i0, i1 = i // 3, i % 3
        bi = i * 81
        for j in range(9):
            j0, j1 = j // 3, j % 3
            bij = bi + j * 9
            match = (i1 == j0)
            tk = 3 * i0 + j1
            for k in range(9):
                tgt = 1 if (match and k == tk) else 0
                if acc[bij + k] != tgt:
                    return False
    return True

def verify_f2_fast(u, v, w):
    # u, v, w: 23x9 ints (only mod 2 matters)
    nz_u = [[i for i in range(9) if r[i] & 1] for r in u]
    nz_v = [[j for j in range(9) if r[j] & 1] for r in v]
    nz_w = [[k for k in range(9) if r[k] & 1] for r in w]
    acc = [0] * 729
    for t in range(23):
        for i in nz_u[t]:
            bi = i * 81
            for j in nz_v[t]:
                bij = bi + j * 9
                for k in nz_w[t]:
                    acc[bij + k] ^= 1
    for i in range(9):
        i0, i1 = i // 3, i % 3
        bi = i * 81
        for j in range(9):
            j0, j1 = j // 3, j % 3
            bij = bi + j * 9
            match = (i1 == j0)
            tk = 3 * i0 + j1
            for k in range(9):
                tgt = 1 if (match and k == tk) else 0
                if acc[bij + k] != tgt:
                    return False
    return True

def normalize_z(U, V, W):
    if verify_z_fast(U, V, W):
        return (U, V, W), "direct"
    Wt = [trans_row(r) for r in W]
    if verify_z_fast(U, V, Wt):
        return (U, V, Wt), "W_trans"
    Ut = [trans_row(r) for r in U]
    Vt = [trans_row(r) for r in V]
    if verify_z_fast(Vt, Ut, Wt):
        return (Vt, Ut, Wt), "swapUV_T"
    if verify_z_fast(Vt, Ut, W):
        return (Vt, Ut, W), "swapUV"
    return None, "fail"

def canon_z(v):
    for x in v:
        if x != 0:
            s = 1 if x > 0 else -1
            return tuple(c * s for c in v)
    return tuple(v)

def canon_q(v):
    for x in v:
        if x != 0:
            return tuple(c / x for c in v)
    return tuple(v)

def parse_q(x):
    if isinstance(x, int):
        return Fraction(x)
    return Fraction(x)

def verify_q_int_scaled(Uq, Vq, Wq):
    # Scale each leg by common denom? Better: clear each row to primitive integer & record scale s_t
    # First check tensor via scaled ints: L = lcm of all term denoms
    def row_prim(r):
        dl = 1
        for x in r: dl = lcm(dl, x.denominator)
        iv = [int(x * dl) for x in r]
        g = 0
        for x in iv: g = gcd(g, abs(x))
        if g == 0:
            return [0]*9, Fraction(0)
        return [x // g for x in iv], Fraction(g, dl)

    pu, pv, pw = [], [], []
    scales = []
    for t in range(23):
        ru, su = row_prim(Uq[t])
        rv, sv = row_prim(Vq[t])
        rw, sw = row_prim(Wq[t])
        pu.append(ru); pv.append(rv); pw.append(rw)
        scales.append(su * sv * sw)

    # Check if all scales are in {+1, -1} (then exact primitive Z lift exists!)
    all_pm1 = all(s in (1, -1) for s in scales)
    if all_pm1:
        pw2 = [[int(s) * x for x in pw[t]] for t, s in enumerate(scales)]
        res, mode = normalize_z(pu, pv, pw2)
        if res is not None:
            return ("cleared_Z", res, mode, scales)

    # Otherwise check over exact Q using common denominator L
    L = 1
    for s in scales:
        L = lcm(L, s.denominator)
    def check_scaled(uu, vv, ww):
        acc = [0] * 729
        for t in range(23):
            sc = int(scales[t] * L)
            ut = [(i, uu[t][i]) for i in range(9) if uu[t][i] != 0]
            vt = [(j, vv[t][j]) for j in range(9) if vv[t][j] != 0]
            wt = [(k, ww[t][k]) for k in range(9) if ww[t][k] != 0]
            for i, ui in ut:
                bi = i * 81
                for j, vj in vt:
                    uvs = ui * vj * sc
                    bij = bi + j * 9
                    for k, wk in wt:
                        acc[bij + k] += uvs * wk
        for i in range(9):
            i0, i1 = i // 3, i % 3
            bi = i * 81
            for j in range(9):
                j0, j1 = j // 3, j % 3
                bij = bi + j * 9
                match = (i1 == j0)
                tk = 3 * i0 + j1
                for k in range(9):
                    tgt = L if (match and k == tk) else 0
                    if acc[bij + k] != tgt:
                        return False
        return True

    if check_scaled(pu, pv, pw):
        return ("exact_Q", (pu, pv, pw), "direct", scales)
    pwt = [trans_row(r) for r in pw]
    if check_scaled(pu, pv, pwt):
        return ("exact_Q", (pu, pv, pwt), "W_trans", scales)
    return ("fail", None, "fail", scales)

def read_npy_3_9_23(raw):
    major = raw[6]
    hlen = struct.unpack("<H" if major==1 else "<I", raw[8:10 if major==1 else 12])[0]
    hstart = 10 if major==1 else 12
    hdr = raw[hstart:hstart+hlen].decode("latin1")
    payload = raw[hstart+hlen:]
    vals = struct.unpack(f"<{len(payload)//(4 if '<i4' in hdr else 8)}{'i' if '<i4' in hdr else 'q'}", payload)
    return [[[vals[l*9*23 + k*23 + t] for k in range(9)] for t in range(23)] for l in range(3)]

def f2_bits(leg):
    return [sum((1 << k) for k in range(9) if r[k] & 1) for r in leg]

STD_B = {tuple(int(i == j) for j in range(9)) for i in range(9)}

def summarize_z(meta, U, V, W, mode):
    max_abs = max(abs(x) for leg in (U, V, W) for r in leg for x in r)
    nnz = sum(1 for leg in (U, V, W) for r in leg for x in r if x != 0)
    d_z = [len({canon_z(r) for r in leg}) for leg in (U, V, W)]
    std_f = 14 + sum(len({canon_z(r) for r in leg} - STD_B) for leg in (U, V, W))
    f2_ok = verify_f2_fast(U, V, W)
    fu, fv, fw = f2_bits(U), f2_bits(V), f2_bits(W)
    d_f2 = [len(set(x)) for x in (fu, fv, fw)]
    f2_zero_terms = sum(1 for t in range(23) if fu[t] == 0 or fv[t] == 0 or fw[t] == 0)
    even_nz = sum(1 for leg in (U, V, W) for r in leg for x in r if x != 0 and x % 2 == 0)
    vals = sorted({abs(x) for leg in (U, V, W) for r in leg for x in r if x != 0})
    return {
        **meta,
        "orient": mode,
        "max_abs": max_abs,
        "vals": vals,
        "even_nz": even_nz,
        "nnz": nnz,
        "d_z": d_z,
        "sum_d_z": sum(d_z),
        "std_floor": std_f,
        "f2_ok": f2_ok,
        "d_f2": d_f2,
        "sum_d_f2": sum(d_f2),
        "f2_zero_terms": f2_zero_terms,
        "model": [U, V, W],
        "f2": [fu, fv, fw],
    }

z_records = []
q_records = []
f2_only_records = []
failures = []

# 1. AlphaTensor
for fn in ["factorizations_r.npz", "factorizations_f2.npz"]:
    with zipfile.ZipFile(INP / "alphatensor" / fn) as z:
        U, V, W = read_npy_3_9_23(z.read("3,3,3.npy"))
    res, mode = normalize_z(U, V, W)
    if res is not None:
        z_records.append(summarize_z({"source": f"alphatensor/{fn}", "ring": "Z"}, *res, mode))
    else:
        Wt = [trans_row(r) for r in W]
        if verify_f2_fast(U, V, Wt):
            fu, fv, fw = f2_bits(U), f2_bits(V), f2_bits(Wt)
            f2_only_records.append({"source": f"alphatensor/{fn}", "d_f2": [len(set(x)) for x in (fu,fv,fw)], "sum_d_f2": sum(len(set(x)) for x in (fu,fv,fw)), "f2": [fu, fv, fw]})
        else:
            failures.append(f"alphatensor/{fn}")

# 2. FMM 3x3x3 dense JSONs
for p in sorted((INP / "fmm_3x3x3").glob("*.json")):
    d = json.loads(p.read_text())
    if isinstance(d["u"][0][0], dict):
        continue
    res, mode = normalize_z(d["u"], d["v"], d["w"])
    if res is not None:
        ring = "Z" if any(abs(x) >= 2 for leg in res for r in leg for x in r) else "ZT"
        z_records.append(summarize_z({"source": f"fmm/{p.name}", "ring": ring}, *res, mode))
    else:
        failures.append(f"fmm/{p.name}")

# 3. kparasha_best, gg611_r23_Q
d = json.loads((INP / "other" / "kparasha_best.json").read_text())
res, mode = normalize_z(d["u"], d["v"], d["w"])
if res is not None:
    z_records.append(summarize_z({"source": "kparasha_best.json", "ring": "ZT"}, *res, mode))
else:
    failures.append("kparasha_best.json")

d = json.loads((INP / "other" / "gg611_r23_Q.json").read_text())
U = [[int(d["U"][k][t]) for k in range(9)] for t in range(23)]
V = [[int(d["V"][k][t]) for k in range(9)] for t in range(23)]
W = [[int(d["W"][k][t]) for k in range(9)] for t in range(23)]
res, mode = normalize_z(U, V, W)
if res is not None:
    z_records.append(summarize_z({"source": "gg611_r23_Q.json", "ring": "ZT"}, *res, mode))

# 4. All 1,169 selected rank23_3x3_dataset schemes
manifest = json.loads((INP / "rank23_dataset" / "selected_manifest.json").read_text())
sel_dir = INP / "rank23_dataset" / "selected"
for it in manifest:
    p = sel_dir / f"{it['filename']}.json"
    d = json.loads(p.read_text())
    ring = it["ring"]
    meta = {"source": f"r23ds/{it['filename']}", "tag": it["tag"], "ring": ring, "rle": it["rle"], "orig_nnz": it["nnz"]}
    if ring in ("ZT", "Z"):
        res, mode = normalize_z(d["u"], d["v"], d["w"])
        if res is not None:
            z_records.append(summarize_z(meta, *res, mode))
        else:
            failures.append(it["filename"])
    else:
        Uq = [[parse_q(x) for x in r] for r in d["u"]]
        Vq = [[parse_q(x) for x in r] for r in d["v"]]
        Wq = [[parse_q(x) for x in r] for r in d["w"]]
        status, res, mode, scales = verify_q_int_scaled(Uq, Vq, Wq)
        if status == "cleared_Z":
            meta["cleared_from_Q"] = True
            z_records.append(summarize_z(meta, *res, mode))
        elif status == "exact_Q":
            d_q = [len({canon_q(r) for r in leg}) for leg in (Uq, Vq, Wq)]
            dens = sorted({x.denominator for leg in (Uq, Vq, Wq) for r in leg for x in r})
            scale_dens = sorted({s.denominator for s in scales})
            scale_nums = sorted({abs(s.numerator) for s in scales})
            max_abs_q = float(max(abs(x) for leg in (Uq, Vq, Wq) for r in leg for x in r))
            q_records.append({
                **meta, "orient": mode, "d_q": d_q, "sum_d_q": sum(d_q),
                "dens": dens, "scale_dens": scale_dens, "scale_nums": scale_nums,
                "max_abs_q": max_abs_q,
                "L": lcm(*scale_dens),
            })
        else:
            failures.append(it["filename"])

# Save outputs
with open(BASE / "verified_z.jsonl", "w") as f:
    for r in z_records:
        f.write(json.dumps(r) + "\n")
with open(BASE / "verified_q.jsonl", "w") as f:
    for r in q_records:
        f.write(json.dumps(r) + "\n")
with open(BASE / "verified_f2_only.jsonl", "w") as f:
    for r in f2_only_records:
        f.write(json.dumps(r) + "\n")

print(f"Verified Z records: {len(z_records)} (cleared from Q: {sum(1 for r in z_records if r.get('cleared_from_Q'))})")
print(f"Verified Q-only (non-unit term scale) records: {len(q_records)}")
print(f"Verified F2-only records: {len(f2_only_records)}")
print(f"Failures: {len(failures)}", failures[:10])

print("\n=== max_abs distribution across verified Z ===")
print(Counter(r["max_abs"] for r in z_records))

print("\n=== f2_ok and f2_zero_terms distribution ===")
print("f2_ok:", Counter(r["f2_ok"] for r in z_records))
print("f2_zero_terms:", Counter(r["f2_zero_terms"] for r in z_records))

print("\n=== sum_d_z distribution by max_abs==1 vs max_abs>=2 ===")
for lbl, pred in [("binary (max_abs=1)", lambda r: r["max_abs"]==1), ("NON-BINARY (max_abs>=2)", lambda r: r["max_abs"]>=2)]:
    sub = [r for r in z_records if pred(r)]
    c = Counter(r["sum_d_z"] for r in sub)
    print(f"\n{lbl}: n={len(sub)}, min_d_Z={min(c) if c else None}, min_floor={min(r['std_floor'] for r in sub) if sub else None}")
    print("  sum_d_z hist (lowest 15):", sorted(c.items())[:15])
    fc = Counter(r["std_floor"] for r in sub)
    print("  std_floor hist (lowest 10):", sorted(fc.items())[:10])
    sub_sorted = sorted(sub, key=lambda r: (r["sum_d_z"], r["std_floor"], r["nnz"]))
    print("  Top 15 lowest sum_d_z:")
    for r in sub_sorted[:15]:
        print(f"    d_Z={r['d_z']}({r['sum_d_z']}) floor={r['std_floor']:2d} d_F2={r['d_f2']}({r['sum_d_f2']}) f2_ok={r['f2_ok']} zt={r['f2_zero_terms']} max={r['max_abs']} nnz={r['nnz']:3d} {r['source']}")

print("\n=== Q-only summary ===")
if q_records:
    print("d_Q min:", min(r["sum_d_q"] for r in q_records), "hist:", sorted(Counter(r["sum_d_q"] for r in q_records).items())[:12])
    print("L (lcm scale denom) counts:", Counter(r["L"] for r in q_records).most_common(10))
    print("dens top:", Counter(tuple(r["dens"]) for r in q_records).most_common(10))
    print("Top 10 lowest sum_d_q:")
    for r in sorted(q_records, key=lambda r: (r["sum_d_q"], r["L"], r["orig_nnz"]))[:10]:
        print(f"    d_Q={r['d_q']}({r['sum_d_q']}) L={r['L']} dens={r['dens']} nnz={r['orig_nnz']} {r['source']}")

print("\n=== Non-binary Z with f2_zero_terms > 0 (mod-2 rank collapse!) ===")
coll = [r for r in z_records if r["f2_zero_terms"] > 0]
print(f"Count: {len(coll)}")
for r in sorted(coll, key=lambda r: (r["sum_d_z"], r["std_floor"]))[:15]:
    print(f"    d_Z={r['d_z']}({r['sum_d_z']}) floor={r['std_floor']:2d} zt={r['f2_zero_terms']} max={r['max_abs']} f2_ok={r['f2_ok']} {r['source']}")
