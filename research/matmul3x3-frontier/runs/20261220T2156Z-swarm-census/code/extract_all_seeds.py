"""Extract one seed per unique raw F_2 component from classes.jsonl and nonbin catalogs."""
import json

out_lines = []
seen_keys = set()

def emit(label, f2):
    out_lines.append(f"{label} " + " ".join(f"{f2[0][t]} {f2[1][t]} {f2[2][t]}" for t in range(23)))

# 1. classes.jsonl (all 179 entries -> screen_f2 deduplicates exact raw components!)
c_cnt = 0
for i, line in enumerate(open("runs/20261220T2138Z-deep-plus-5m/results/classes.jsonl")):
    if not line.strip(): continue
    d = json.loads(line)
    sz = d["comp_size"]
    h = d["f2_hash"]
    emit(f"cls_sz{sz}_{h}", d["f2"])
    c_cnt += 1

# 2. nonbin verified_z.jsonl & verified_f2_only.jsonl (paired with eval_results.jsonl for dedup by (sz, min_d, prof, h))
ev = {}
for line in open("work/swarm-nonbin/eval_results.jsonl"):
    if not line.strip(): continue
    d = json.loads(line)
    key = (d["source"], d.get("tag", ""))
    ev[key] = d

nb_seen = set()
nb_cnt = 0
for fname in ("work/swarm-nonbin/verified_z.jsonl", "work/swarm-nonbin/verified_f2_only.jsonl"):
    for line in open(fname):
        if not line.strip(): continue
        d = json.loads(line)
        if not d.get("f2_ok", True): continue
        if d.get("f2_zero_terms", 0) != 0: continue
        key = (d["source"], d.get("tag", ""))
        meta = ev.get(key)
        bucket = (meta["comp_size"], meta["comp_min_d_f2"], tuple(sorted(meta["comp_min_profile"]))) if meta else None
        if bucket in seen_keys:
            continue
        if meta:
            # Keep 1 per distinct f2_hash if bucket <= 3500 or first 2 per (sz, min_d, prof)
            if bucket in nb_seen:
                continue
            nb_seen.add(bucket)
            label = f"nb_sz{meta['comp_size']}_d{meta['comp_min_d_f2']}_{meta['f2_hash']}"
        else:
            label = f"nb_{d['source'].replace('/', '_')[:30]}"
        emit(label, d["f2"])
        nb_cnt += 1

with open("work/swarm-oneshot54/all_seeds.txt", "w") as f:
    for line in out_lines:
        f.write(line + "\n")

print(f"Wrote {len(out_lines)} seeds ({c_cnt} from classes.jsonl, {nb_cnt} distinct buckets from nonbin)")
