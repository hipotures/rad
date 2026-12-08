"""Validity, overlap spectrum, conflict, GF(2)-hull and augmentation statistics for A(31,14,15) neighbor seeds.

Usage: python3 neighbor_seed_stats.py <neighbor_seed_dir> <reference_seed.hex>
Parameters n=31, d=14, w=15 are hard-coded.
"""
import sys, glob, os, itertools, collections
N,D,W=31,14,15; MAXOV=W-D//2  # 8
def load(p):
    return [int(l,16) for l in open(p) if l.strip() and not l.startswith('$')]
def rank(vs):
    basis=[];
    for v in vs:
        for b in basis: v=min(v,v^b)
        if v: basis.append(v)
    return basis
def affine_basis(ws):
    return rank([w^ws[0] for w in ws[1:]])
def in_aff(x,base0,basis):
    v=x^base0
    for b in basis: v=min(v,v^b)
    return v==0
def stats(ws):
    pairs=collections.Counter(); conf=[]; E=0
    for i,j in itertools.combinations(range(len(ws)),2):
        o=bin(ws[i]&ws[j]).count('1'); pairs[o]+=1
        if o>MAXOV: conf.append((i,j,o)); E+=o-MAXOV
    return pairs,conf,E
def colw(ws,n): return [sum((w>>b)&1 for w in ws) for b in range(n)]
d=sys.argv[1]; ref=load(sys.argv[2])
rb=affine_basis(ref); print("ref M=%d hull_dim=%d"%(len(ref),len(rb)))
pr,cr,Er=stats(ref); print(" ref overlap dist",dict(sorted(pr.items())))
print(" ref colw", sorted(colw(ref,N)))
files=sorted(glob.glob(d+'/*.hex'))
codes={os.path.basename(f):load(f) for f in files}
for name,ws in codes.items():
    bad=[w for w in ws if bin(w).count('1')!=W or w>>N]
    pr,conf,E=stats(ws); hb=affine_basis(ws)
    ooh=sum(not in_aff(w,ref[0],rb) for w in ws)
    print("\n==",name,"M=",len(ws),"dup=",len(ws)-len(set(ws)),"badw=",len(bad))
    print("  overlap dist",dict(sorted(pr.items())))
    print("  conflicts=%d E=%d hull_dim=%d ooh_vs_ref=%d"%(len(conf),E,len(hb),ooh))
    cw=colw(ws,N); print("  colw min/max",min(cw),max(cw), "zero cols",[b for b in range(N) if cw[b]==0])
    if 'aug' in name:
        tag=name.split('_augM')[0]
        base=[v for k,v in codes.items() if k.startswith(tag+'_M')][0]
        added=[w for w in ws if w not in set(base)]
        idx={w:i for i,w in enumerate(ws)}
        cwords=collections.Counter()
        for i,j,o in conf: cwords[i]+=1; cwords[j]+=1
        addset={idx[w] for w in added}
        print("  base M=%d added=%d base-kept=%d"%(len(base),len(added),len(ws)-len(added)))
        print("  conflicts added-added=%d added-base=%d base-base=%d"%(
            sum(i in addset and j in addset for i,j,o in conf),
            sum((i in addset)!=(j in addset) for i,j,o in conf),
            sum(i not in addset and j not in addset for i,j,o in conf)))
        print("  words in conflict=%d (added %d); clean added=%d"%(len(cwords),sum(1 for k in cwords if k in addset),len(addset)-sum(1 for k in cwords if k in addset)))
        print("  max excess per pair",max((o-MAXOV for *_,o in conf),default=0), "conf overlaps",collections.Counter(o for *_,o in conf))
        # min vertex cover-ish: greedy delete words to reach valid
        rem=set(range(len(ws))); cl=[(i,j) for i,j,o in conf]
        dele=0
        while True:
            c=collections.Counter()
            for i,j in cl:
                if i in rem and j in rem: c[i]+=1;c[j]+=1
            if not c: break
            k=c.most_common(1)[0][0]; rem.discard(k); dele+=1
        print("  greedy deletions to valid: %d -> M=%d"%(dele,len(rem)))
        # how many added words are compatible with base fully
        bset=[w for w in base]
        print("  added words compatible with whole base:",sum(all(bin(a&b).count('1')<=MAXOV for b in bset) for a in added))
