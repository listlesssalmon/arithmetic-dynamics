#!/usr/bin/env python3
"""Small standard-library verifier for adyn ordered-orbit and invariant-set certificates."""
import argparse, json
from fractions import Fraction as F

def q(x): return F(x)
def ev(c,x):
    y=F(0)
    for a in reversed(c): y=y*x+a
    return y
def main():
    p=argparse.ArgumentParser();p.add_argument('certificate');a=p.parse_args()
    row=json.load(open(a.certificate,encoding='utf8')); typ=row.get('type')
    if typ not in ('ordered_orbit','invariant_set','complete_graph','generated','search_witness'):
        raise SystemExit('independent verifier supports orbit/set/graph/generated/search certificates')
    c=list(map(q,row['polynomial']))
    if typ in ('ordered_orbit','search_witness'):
        pts=list(map(q,row['points'])); assert pts and len(set(pts))==len(pts)
        for x,y in zip(pts,pts[1:]): assert ev(c,x)==y
        cycle = row['cycle'] if typ=='ordered_orbit' else not row['tail']
        assert ev(c,pts[-1]) == (pts[0] if cycle else pts[-1])
    else:
        pts=list(map(q,row['points'])); suc=list(map(q,row['successors']))
        assert pts and len(pts)==len(suc) and len(set(pts))==len(pts)
        assert set(suc)<=set(pts)
        assert all(ev(c,x)==y for x,y in zip(pts,suc))
    print('independent exact arrow verification passed')
if __name__=='__main__':main()
