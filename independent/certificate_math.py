"""Independent exact audit, with direct powers, Lagrange interpolation and graph peeling."""
from collections import deque
from fractions import Fraction as F
from functools import reduce
from math import lcm, prod

def ev(poly,x):
    return sum(a*x**i for i,a in enumerate(poly))

def add(poly,other):
    z=list(poly)+[F(0)]*max(0,len(other)-len(poly))
    for i,a in enumerate(other): z[i]+=a
    while len(z)>1 and not z[-1]: z.pop()
    return z

def multiply(poly,q):
    z=[F(0)]*(len(poly)+len(q)-1)
    for i,a in enumerate(poly):
        for j,b in enumerate(q): z[i+j]+=a*b
    return z

def roots(xs):
    return reduce(lambda p,x:multiply(p,[-x,1]),xs,[F(1)])

def interpolate(xs,ys):
    assert len(xs)==len(ys)==len(set(xs))
    out=[F(0)]
    for i,(x,y) in enumerate(zip(xs,ys)):
        other=[z for j,z in enumerate(xs) if j!=i]
        out=add(out,[b*y/prod(x-z for z in other) for b in roots(other)])
    return out

def shifted(poly,slope,offset):
    out=[F(0)]
    for a in reversed(poly): out=add(multiply(out,[offset,slope]),[a])
    return out

def escape(poly,r,c,strict_constant=False):
    assert r>0 and c>1 and len(poly)>2
    for s in (-1,1):
        p=shifted(poly,s,s*r)
        sg=1 if p[-1]>0 else -1
        delta=add([sg*x for x in p],[-c*r,-c])
        assert all(x>=0 for x in delta),(r,s,delta)
        if strict_constant: assert delta[0]>0,(r,s,delta)
    return r

def verify_graph(poly,r,c,max_grid=4_000_000):
    n=len(poly)-1
    D=lcm(*(a.denominator for a in poly))
    a=[int(x*D) for x in poly]
    # Use the manuscript's looser denominator bound (no Rust prime-refinement code).
    q=abs(a[-1])
    escape(poly,r,c)
    bound=q*r
    assert 2*bound-1<=max_grid,(q,r)
    nums=[z*q**(n-j) for j,z in enumerate(a)]
    denominator=D*q**(n-1)
    terms=[(j,z) for j,z in enumerate(nums) if z]
    edges={}
    for k in range(1-bound,bound):
        v,e=divmod(sum(z*k**j for j,z in terms),denominator)
        if e==0 and -bound<v<bound: edges[k]=v

    # Reverse-delete escaping vertices. Points omitted from edges have already escaped.
    backward={k:[] for k in edges}
    queue=deque()
    for x,y in edges.items():
        if y in edges: backward[y].append(x)
        else: queue.append(x)
    while queue:
        x=queue.popleft()
        del edges[x]
        queue.extend(backward[x])
    # Independently peel the in-trees to identify cycle vertices.
    inc={k:sum(x in edges for x in backward[k]) for k in edges}
    queue=deque(k for k,v in inc.items() if v==0)
    peeled=[]
    while queue:
        x=queue.popleft()
        peeled.append(x)
        y=edges[x]
        inc[y]-=1
        if inc[y]==0: queue.append(y)
    seen=set()
    period=1  # infinity is a fixed point
    cycle_period={}
    for x in edges:
        if inc[x] and x not in seen:
            cycle=[x]
            y=edges[x]
            while y!=x: cycle.append(y); y=edges[y]
            period=max(period,len(cycle))
            seen.update(cycle)
            cycle_period.update((z,len(cycle)) for z in cycle)
    depth={x:0 for x in seen}
    for x in reversed(peeled):
        depth[x]=1+depth[edges[x]]
        cycle_period[x]=cycle_period[edges[x]]
    return set(F(k,q) for k in edges),dict(grid=2*bound-1,radius=r,modulus=q,
        period=period,tail=max(depth.values(),default=0),
        fixed_point_tail=max((t for x,t in depth.items() if cycle_period[x]==1),default=0))

def orbit_poly(orbit,tail=False):
    assert len(orbit)==len(set(orbit)) and len(orbit)>=2
    ys=orbit[1:]+[orbit[-1] if tail else orbit[0]]
    f=interpolate(orbit,ys)
    assert [ev(f,x) for x in orbit]==ys
    return f

def check_witness(d,metric,record,claimed=None):
    f=list(map(F,record['coefficients']))
    assert len(f)==d+1 and f[-1]
    if 'count' in record:
        finite,stats=verify_graph(f,int(record['radius']),F(3,2))
        points=list(map(F,record['finite_points']))
        assert len(points)==len(finite) and set(points)==finite
        assert len(finite)+1==record['count']
        for k in ('period','tail'):
            if k in record: assert stats[k]==record[k],(d,k,stats,record)
        return {'verified':True, 'point_count':len(finite)+1, 'mode':'complete', **stats}
    if 'orbit' in record:
        x=list(map(F,record['orbit']))
        tail=record['mode'] in ('tail','elementary-tail')
        verified=orbit_poly(x,tail)
        assert verified==f and len(x)-tail==record['length']
        if record['mode']=='odd-cycle':
            assert all(c==0 for c in f[::2]) and len(x)%2==0 and x[len(x)//2:]==[-v for v in x[:len(x)//2]]
        extra=set(map(F,record.get('additional_fixed_points',[])))
        assert not extra.intersection(x) and all(ev(f,z)==z for z in extra)
        if claimed is not None: assert claimed==(len(x)+1+len(extra) if metric=='points' else len(x)-tail)
        return {'verified':True,'point_lower_bound':len(x)+1+len(extra),'length':len(x)-tail,'mode':record['mode']}
    if 'invariant_points' in record:
        xs=set(map(F,record['invariant_points']))
        assert xs and len(xs)==len(record['invariant_points']) and len(xs)+1==record['lower_bound']
        assert all(ev(f,x) in xs for x in xs)
        return {'verified':True,'point_lower_bound':len(xs)+1,'mode':'invariant_set'}
    ys=list(map(F,record['interval_images']))
    assert len(ys)+1==record['lower_bound'] and all(y.denominator==1 and 0<=y<len(ys) for y in ys)
    assert [ev(f,F(x)) for x in range(len(ys))]==ys
    return {'verified':True,'point_lower_bound':len(ys)+1,'mode':'interval'}
