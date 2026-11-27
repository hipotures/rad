#!/usr/bin/env python3
"""Cross-check the report's rank table against public catalogs.

Inputs (from code/fetch_sources.sh): Lille fmm_sota.json, Perminov docs/ranks.md,
MMC per-field comparison JSON for F2 and Z, plus fixtures/report-rank-table.csv.
Writes one CSV row per format with report values, catalog values and flags.
Usage: crosscheck_tables.py <fetched-dir> <report-table.csv> <output.csv>
"""
import csv
import json
import re
import sys
from pathlib import Path


def key(dims):
    return 'x'.join(map(str, sorted(dims)))


def lille(path):
    return {key(e['format']): e['rank'] for e in json.load(open(path))['entries']}


def perminov(path):
    table = {}
    pattern = re.compile(r'\|\s*`(\d+)x(\d+)x(\d+)`\s*\|\s*([\d-]+)\s*\|\s*([\d-]+)\s*\|\s*([\d-]+)\s*\|')
    for line in open(path):
        m = pattern.match(line)
        if m:
            table[key(map(int, m.groups()[:3]))] = m.groups()[3:]
    return table


def mmc(path):
    """Best rank per format over all provenance columns (ints only, not bools)."""
    table = {}
    for row in json.load(open(path))['rows']:
        vals = [v for k, v in row.items()
                if k != 'format' and not k.startswith('_') and type(v) is int]
        if vals:
            k = key(row['format'])
            table[k] = min(vals + ([table[k]] if k in table else []))
    return table


def main():
    src, report_csv, out_csv = Path(sys.argv[1]), sys.argv[2], sys.argv[3]
    L = lille(src / 'lille-fmm_sota.json')
    P = perminov(src / 'perminov-ranks.md')
    F2 = mmc(src / 'mmc-compare-F2.json')
    Z = mmc(src / 'mmc-compare-Z.json')
    rows = []
    for r in csv.DictReader(open(report_csv)):
        f = r['format']
        p_zt, p_z, p_q = P.get(f, ('', '', ''))
        best_int = min(int(x) for x in (p_z, Z.get(f)) if x not in ('', None, '-'))
        flags = []
        if r['report_QC'] and int(r['report_QC']) != L.get(f):
            flags.append('QC differs from Lille')
        if r['report_Z'] and int(r['report_Z']) > best_int:
            flags.append(f'report Z stale (catalog Z={best_int})')
        if r['report_F2'] and int(r['report_F2']) > best_int:
            flags.append(f'report F2 above an integer scheme (F2<=Z={best_int})')
        if r['report_F2'] and F2.get(f) is not None and int(r['report_F2']) < F2[f]:
            flags.append('report F2 below MMC F2 (F2-only record missing in MMC)')
        rows.append({**r, 'lille_char0': L.get(f), 'perminov_ZT': p_zt, 'perminov_Z': p_z,
                     'perminov_Q': p_q, 'mmc_F2': F2.get(f), 'mmc_Z': Z.get(f),
                     'flags': '; '.join(flags)})
    with open(out_csv, 'w', newline='') as fh:
        w = csv.DictWriter(fh, fieldnames=list(rows[0]), lineterminator='\n')
        w.writeheader()
        w.writerows(rows)
    for row in rows:
        if row['flags']:
            print(row['format'], '->', row['flags'])


if __name__ == '__main__':
    main()
