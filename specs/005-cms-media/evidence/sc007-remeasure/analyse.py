import json,sys,math
S=sys.argv[1]
def pool(names):
    out={}
    for n in names:
        for e in json.load(open(f"{S}/{n}.json"))['results']:
            d=out.setdefault(e['path'],[])
            d+= [r['metrics']['lcp'] for r in e['runs']]
    return out
def p(v,q): s=sorted(v); return s[max(0,math.ceil(q*len(s))-1)]
for label,cn,bn in [("MEASURED",[f"cms{i}" for i in range(1,6)],[f"base{i}" for i in range(1,6)]),("WARM-UP (information)",["warm-cms"],["warm-base"])]:
    B=pool(bn);C=pool(cn); print(label); worst=None
    for path in B:
        b,c=B[path],C[path]; m=(p(c,.5)/p(b,.5)-1)*100; q=(p(c,.95)/p(b,.95)-1)*100
        ok = p(c,.95) <= 1.10*p(b,.95)
        if worst is None or q>worst[1]: worst=(path,q)
        print(f"| `{path}` | {len(b)}/{len(c)} | {p(b,.5):,} | {p(c,.5):,} | {m:+.1f}% | {p(b,.95):,} | {p(c,.95):,} | {q:+.1f}% | {'ok' if ok else 'OVER'} |")
    print("worst",worst)
