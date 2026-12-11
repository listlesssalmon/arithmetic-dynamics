"""Small exhaustive reference searches for the public orbit engines."""
from fractions import Fraction as F
from itertools import permutations, product
import json
from pathlib import Path
import subprocess
import sys
import time

from certificate_math import check_witness, orbit_poly

CASES = [
    ("cycle",2,[0,1,2]), ("cycle",2,[0,1,2,3]), ("cycle",2,[0,1,2,4]),
    ("cycle",3,[0,1,2,3,4]), ("cycle",3,[0,1,2,3,5]),
    ("tail",2,[0,1,2]), ("tail",2,[0,1,2,3]), ("tail",2,[0,1,3,4]),
    ("tail",2,[0,1,2,4]), ("tail",3,[0,1,2,3,4]),
    ("cycle",3,[F(-8,9),F(2,7),F(2,3),F(3,2),F(14,9)]),
    ("tail",3,[F(-8,9),F(2,7),F(2,3),F(3,2),F(14,9)]),
    ("odd-cycle",3,[1,2]), ("odd-cycle",3,[1,2,3]), ("odd-cycle",3,[1,3,5]),
    ("odd-cycle",5,[1,2,3]), ("odd-cycle",5,[1,2,3,4]), ("odd-cycle",5,[1,2,4,9]),
]


def brute(mode, degree, values):
    nodes = tuple(map(F, values))
    if mode == "tail":
        paths = permutations(nodes)
    elif mode == "cycle":
        paths = ((nodes[0], *p) for p in permutations(nodes[1:]))
    else:
        paths = (tuple(s*x for s,x in zip((1,*signs), (nodes[0],*p)))
                 for p in permutations(nodes[1:])
                 for signs in product((-1,1), repeat=len(nodes)-1))
    tested = hits = 0
    for path in paths:
        if mode == "odd-cycle":
            path += tuple(-x for x in path)
        tested += 1
        hits += len(orbit_poly(list(path), mode == "tail")) == degree + 1
    return tested, hits


def orbit_controls(binary, cwd):
    results = []
    transformed = [
        (mode, degree, [F(3,2)*x + (0 if mode=="odd-cycle" else F(5,7)) for x in reversed(values)])
        for mode, degree, values in (CASES[3], CASES[5], CASES[12])
    ]
    for mode, degree, values in [*CASES, *transformed]:
        nodes = ",".join(map(str, values))
        args = [mode,"--degree",str(degree),"--points",nodes,"--width","24"]
        run = subprocess.run([binary,*args], cwd=cwd, capture_output=True, text=True, timeout=10)
        assert run.returncode == 0, run.stderr
        hits = [json.loads(s) for s in run.stdout.splitlines() if s.startswith("{")]
        tested, expected = brute(mode, degree, values)
        assert bool(hits) == bool(expected), (args, expected)
        if not expected:
            assert "exhausted=true" in run.stdout
        verification = [check_witness(degree, "tail" if mode=="tail" else "period", w, w["length"]) for w in hits]
        results.append(dict(arguments=args, brute_tested=tested, brute_hits=expected,
                            rust_hits=len(hits), independently_verified=verification))
    return results


def cancellation_control(binary, cwd):
    if not sys.platform.startswith("linux") or not Path("/proc/self/task").is_dir():
        return {"status":"skipped","reason":"parent-only termination observation uses Linux procfs"}
    with subprocess.Popen([binary,"search","--degree","13","--tail","15",
                           "--strategy","reproduce","--jobs","1"], cwd=cwd,
                          stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL) as parent:
        children = Path(f"/proc/{parent.pid}/task/{parent.pid}/children")
        pids = []
        until = time.monotonic() + 4
        while not pids and time.monotonic() < until and parent.poll() is None:
            pids = list(map(int, children.read_text().split()))
            time.sleep(0.01)
        try:
            assert pids, "coordinator did not launch a worker"
        finally:
            if parent.poll() is None:
                parent.terminate()
                parent.wait(timeout=5)
        names = {pid: Path(f"/proc/{pid}/cmdline") for pid in pids}
        def live():
            active = []
            for pid, path in names.items():
                try:
                    if Path(binary).name.encode() in path.read_bytes():
                        active.append(pid)
                except FileNotFoundError:
                    pass
            return active
        until = time.monotonic() + 2
        while live() and time.monotonic() < until:
            time.sleep(0.01)
        assert not live(), "worker survived parent-only termination"
        return {"status":"passed","worker_count":len(pids),"parent_exit":parent.returncode}
