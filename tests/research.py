"""Run with python3 tests/research.py /absolute/path/to/adyn."""
import json
import subprocess
import sys
import tempfile
from fractions import Fraction as Q
from pathlib import Path

exe = str(Path(sys.argv[1]).resolve())
with tempfile.TemporaryDirectory() as work:
    def call(*args):
        return json.loads(subprocess.check_output([exe,*args],cwd=work))

    def send(data):
        proc.stdin.write(json.dumps(data)+'\n')
        proc.stdin.flush()
        return json.loads(proc.stdout.readline())

    proc = subprocess.Popen([exe,'evaluate','batch','--include-graphs'],cwd=work,
                            stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True)
    assert send({'coefficients':['1/0']})['status']=='error'
    assert send({'coefficients':['0','1']})['status']=='error'
    cases=[
        ('7',0,{0:0,3:-3,5:-5,8:8},120,0,10),
        ('2,16,21',25,{25:25,5:5,14:5,23:5,24:5,12:-12},60540480,-625,19),
        ('9,25,31,37,43,49',-11,{1:9,5:7,7:1,11:-29,29:7},814147600121856000,55,23),
        ('11,15,19,23,27,31',-31,{1:9,5:17,9:-11,17:-23,25:23},2142493684531200,23,23),
        ('1,23,27,35,47,59',35,{5:47,17:59,37:23,41:1,49:23},14654656802193408000,-2305,23)]
    for i,(roots,c,arrows,den,b,count) in enumerate(cases):
        xs,ys=zip(*list(arrows.items())[:2])
        base=['fibre','cofactor','--roots',roots,'--image',str(c),'--inputs',','.join(map(str,xs))]
        targets=','.join(map(str,ys))
        f=call(*base,'--outputs',targets)
        assert list(map(Q,f['cofactor_in_x_squared']))==[Q(b,den),Q(1,den)]
        r=send(dict(f,id=i))
        assert r['id']==i and r['projective_count']==count,r
        cert=r['certificate']
        edges=dict(zip(cert['points'],cert['successors']))
        for x,y in {**arrows,**dict.fromkeys(map(int,roots.split(',')),c)}.items():
            assert edges[str(x)]==edges[str(-x)]==str(y)
        if i==2:
            assert 5 in r['cycle_lengths']
            targets='1,7,9,-11,-29'
        scan=call(*base,'--targets',targets,'--count','100','--min-points',str(count))
        assert any(w['polynomial']==f['coefficients'] for w in scan['results']['complete_graphs'])
        print(i,count,r['cycle_lengths'])
    proc.stdin.close()
    assert proc.wait()==0
    for i,f in enumerate(['x^2+1','x^2+2','(x+1)^2']):
        call('points',f,'--certificate',str(i),'--json')
    call('catalogue','import','legacy','0','--json')
    call('catalogue','migrate','legacy','--dry-run')
    call('catalogue','migrate','legacy','--output','multi')
    for _ in range(2):
        call('catalogue','import','multi','0','1','2','--source','trial')
    stats=call('catalogue','stats','multi')
    assert (stats['graphs'],stats['classes'],stats['representatives'])==(1,2,3),stats
    assert len(call('catalogue','export','multi','--representatives'))==3
    batch=['evaluate','batch','--catalogue','multi','--min-points','2','--include-graphs']
    def stream(text,*args):
        return subprocess.run([exe,*batch,*args],input=text,capture_output=True,text=True,cwd=work)
    assert stream('').stdout==''
    bad='bad\n'
    good='{"id":4,"coefficients":["1","0","1","0"]}\n'
    rows=list(map(json.loads,stream(bad+good).stdout.splitlines()))
    assert rows[0]['status']=='error' and rows[1]['id']==4
    assert not rows[1]['novel'] and not rows[1]['meets_minimum']
    assert stream(bad+good,'--fail-fast').returncode!=0
    huge=str(10**80)
    r=json.loads(stream(json.dumps({'coefficients':[huge,'0','1']})).stdout)
    assert not r['complete']
    original=Path(work,'multi').read_bytes()
    wrong=call('catalogue','export','multi')[0]
    wrong['points']=['1']
    wrong['successors']=['1']
    Path(work,'false.json').write_text(json.dumps(wrong))
    assert subprocess.run([exe,'catalogue','import','multi','false.json'],cwd=work,capture_output=True).returncode
    assert original==Path(work,'multi').read_bytes()
    for xs,ys in [('7,1','0,1'),('1,-1','1,2'),('1,2','0,0')]:
        assert subprocess.run([exe,'fibre','cofactor','--roots','7','--image','0','--inputs',xs,'--outputs',ys],cwd=work,capture_output=True).returncode
    # Independent quadratic interpolation and single-map enumeration oracle.
    targets=range(-2,3)
    expected=set()
    for a in targets:
        for b in targets:
            v=Q(-a,4)
            u=Q(-b,3)-v
            if not u:
                continue
            result=call('points',f'(x^2-4)*(({u})*x^2+({v}))','--json','--signature','ordinary')
            if {'0','1'} <= set(result['graph']['points']):
                expected.add(result['signature'])
    args=['fibre','cofactor','--roots','2','--image','0','--inputs','0,1',
          '--targets','-2,-1,0,1,2','--count','100']
    def signatures(report):
        Path(work,'scan.json').write_text(json.dumps(report))
        return set(subprocess.check_output([exe,'verify','scan.json','--signature','ordinary'],cwd=work,text=True).splitlines())
    first=call(*args,'--budget','12')
    second=call(*args,'--offset',str(first['next_offset']))
    assert signatures(first)|signatures(second)==expected==signatures(call(*args))
    for flag in ([],['--irreducible']):
        hit=call(*args,*flag)
        for w in hit['results']['complete_graphs']:
            coeff=list(map(Q,w['polynomial']))
            if flag:
                from math import isqrt
                z=coeff[0]/(4*coeff[4])
                assert z<0 or isqrt(z.numerator)**2!=z.numerator or isqrt(z.denominator)**2!=z.denominator
    source=Path(work,'candidates.jsonl')
    source.write_text(good)
    subprocess.run([exe,'evaluate','batch','--input',str(source),'--output','results.jsonl','--include-graphs'],cwd=work,check=True)
    assert call('catalogue','import','copy','results.jsonl','--json')['added']==1
    assert call('catalogue','count','copy','--json')=={'2':1}
    inferred=call('fibre','cofactor','--roots','9,25,31,37,43,49',
                  '--inputs','1,5,7','--outputs','9,7,1')
    assert inferred['image']=='-11' and inferred['cofactor_in_x_squared'][1]=='1/814147600121856000'

    # Tuple (9,7,1) has base-three index 012 = 5.
    recovered=call('fibre','cofactor','--roots','9,25,31,37,43,49',
                   '--inputs','1,5,7','--targets','9,7,1','--offset','5','--budget','1')
    assert recovered['total_assignments']==27 and recovered['next_offset']==6
    assert recovered['results']['complete_graphs'][0]['polynomial']==inferred['coefficients']
    multi=args[:2]+['--root-sets','2;3']+args[4:]
    other=args[:3]+['3']+args[4:]
    combined=call(*multi)
    assert combined['total_assignments']==combined['next_offset']==50
    assert signatures(combined)==expected|signatures(call(*other))
    assert signatures(call(*multi,'--offset','25'))==signatures(call(*other))
    limited=call(*multi,'--grid-limit','1','--unresolved-limit','1','--offset','25','--budget','5')
    assert limited['unresolved_assignments']>1 and len(limited['unresolved'])==1
    detail=limited['unresolved'][0]
    assert detail['root_set']==1 and 25<=detail['index']<30 and detail['error']
