"""Reproduce the 42 targets from an isolated, answer-free source tree."""
import argparse
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from datetime import datetime, timezone
import hashlib
import json
import os
from pathlib import Path
import platform
import shutil
import subprocess
import sys
import tempfile
import time

from project import ROOT, processor_name

sys.path.insert(0, str(ROOT / "independent"))
from certificate_math import check_witness
from controls import cancellation_control, orbit_controls
from manuscript import CATALOGUE, TARGETS, parse_tex, verify

INPUTS = ("pte.tsv", "extra-pte.tsv", "cycles-sets.tsv", "tails-sets.tsv")


def read(path):
    return json.loads(path.read_text(encoding="utf-8"))


def write(path, data):
    path.write_text(json.dumps(data, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def stage(directory):
    for name in ("Cargo.toml","Cargo.lock","README.md","build.rs"):
        shutil.copyfile(ROOT / name, directory / name)
    shutil.copytree(ROOT / "src", directory / "src")
    (directory / "data").mkdir()
    for name in INPUTS:
        shutil.copyfile(ROOT / "data" / name, directory / "data" / name)
    return {p.relative_to(directory).as_posix():sha(p) for p in sorted(directory.rglob("*")) if p.is_file()}


def execute(binary, parent, target, catalogue):
    d, metric, goal = (target[key] for key in ("degree","metric","target"))
    directory = parent / f"d{d:02d}-{metric}"
    directory.mkdir()
    args = ["search","--degree",str(d),"--"+metric,str(goal)]
    start = time.monotonic()
    result = dict(**target, command=["arithmetic-dynamics",*args], success=False)
    run_path = directory
    try:
        process = subprocess.run([binary,*args], cwd=directory, capture_output=True, text=True,
                                 encoding="utf-8", timeout=150)
        result["elapsed_seconds"] = time.monotonic() - start
        result["exit_code"] = process.returncode
        summary = json.loads(process.stdout.splitlines()[-1])
        run_path = Path(summary["run_directory"])
        jobs = []
        for path in sorted(run_path.glob("job-*")):
            job = read(path / "job.json")
            outcome = path / "outcome.json"
            if outcome.exists():
                job["outcome"] = read(outcome)
            job["setup_log"] = [line for line in (path/"stdout.log").read_text(
                encoding="utf-8", errors="replace").splitlines() if line.startswith(("setup ", "scanned "))]
            jobs.append(job)
        result.update(status=summary["status"], termination=summary["termination"], jobs=jobs,
                      charged_work=summary["charged_work"], internal_errors=summary["errors"])
        best = summary["best"]
        if best:
            result["witness"] = best
            assert best["origin"] == "current_execution"
            assert best["reproduction_level"] == (2 if metric == "points" else 3)
            proof = check_witness(d, metric, best["certificate"], best["value"])
            result["independent_verification"] = proof
            value = proof["point_count"] if metric == "points" else proof["length"]
            result["literal_manuscript_polynomial"] = best["certificate"]["coefficients"] == catalogue[d,metric]["coefficients"]
            assert value == best["value"] and value >= goal
            assert process.returncode == 0 and summary["target_reached"] and summary["errors"] == 0
            result["success"] = True
        else:
            result["diagnostic"] = process.stderr[-4000:]
    except (ValueError, OSError, IndexError, KeyError, AssertionError, subprocess.TimeoutExpired) as error:
        result["elapsed_seconds"] = time.monotonic() - start
        result["diagnostic"] = f"{type(error).__name__}: {error}"
    result["run"] = run_path.relative_to(parent).as_posix()
    print(f'{d:2} {metric:6} {goal:2} {"pass" if result["success"] else "FAIL"} {result["elapsed_seconds"]:.3f}s',
          flush=True)
    return result


def report_text(report):
    rows = report["reconstruction"]
    passed = sum(r["success"] for r in rows)
    levels = Counter(r["witness"]["reproduction_level"] for r in rows if r["success"])
    lines = [
        "# Release acceptance", "",
        f"- Host: {report['environment']['platform']}",
        f"- Toolchain: {report['environment']['rustc']}",
        f"- Answer-free reconstruction: {passed}/{len(rows)}",
        f"- Supplied manuscript certificates independently verified: {len(report['historical_certificates'])}/42",
        f"- Reproduction levels: {levels[2]} from retained arithmetic, {levels[3]} from unordered nodes",
        f"- Exhaustive and transformed-input orbit controls: {len(report['orbit_controls'])}",
        f"- Parent-only termination control: {report['cancellation_control']['status']}", "",
        "| Degree | Metric | Target | Outcome | Wall time (s) | Worker |",
        "| --- | --- | ---: | --- | ---: | --- |",
    ]
    for r in rows:
        task = r.get("witness",{}).get("task",{})
        lines.append(f"| {r['degree']} | {r['metric']} | {r['target']} | "
                     f"{'pass' if r['success'] else 'FAIL'} | {r['elapsed_seconds']:.3f} | {task.get('method','—')} |")
    return "\n".join(lines) + "\n"


def main():
    if not __debug__:
        raise SystemExit("Run the verifier without Python -O so exact checks are enabled.")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", required=True, type=Path, help="new folder for the evidence")
    parser.add_argument("--jobs", type=int, default=2, help="parallel independent target invocations")
    parser.add_argument("--offline", action="store_true")
    parser.add_argument("--tex", type=Path, help="also compare the displayed TeX certificates with the catalogue")
    opts = parser.parse_args()
    if not 1 <= opts.jobs <= 8:
        parser.error("--jobs must be 1–8")
    output = opts.output.resolve()
    output.mkdir(parents=True)
    catalogue, targets = read(CATALOGUE), read(TARGETS)
    historical = verify(catalogue, targets)
    if opts.tex:
        tex = parse_tex(opts.tex)
        assert tex["certificates"] == catalogue["certificates"]
        assert tex["dynabase_v1_polynomial"] == catalogue["dynabase_v1_polynomial"]
    expected = {(x["degree"],x["metric"]):x for x in catalogue["certificates"]}
    run_root = output / "runs"
    run_root.mkdir()
    with tempfile.TemporaryDirectory(prefix="arithmetic-answer-free-") as tmp:
        directory = Path(tmp)
        source = stage(directory)
        cargo = ["cargo","build","--release","--locked","--no-default-features"]
        if opts.offline:
            cargo.append("--offline")
        started = time.monotonic()
        env = {**os.environ, "CARGO_TARGET_DIR":str(directory/"target")}
        with (output/"build.log").open("w", encoding="utf-8") as log:
            subprocess.run(cargo, cwd=directory, env=env, stdout=log, stderr=subprocess.STDOUT, check=True)
        build_seconds = time.monotonic() - started
        binary = directory / "target" / "release" / ("arithmetic-dynamics.exe" if os.name=="nt" else "arithmetic-dynamics")
        build_id = subprocess.check_output([binary,"--version"], text=True).strip()
        assert "manuscript-certificates=false" in build_id
        # Smoke-test embedded-data absence as well as the physical source allowlist.
        raw = binary.read_bytes()
        assert not (directory/"certificates").exists()
        retained = b"\n".join((directory/"data"/name).read_bytes() for name in INPUTS)
        for name in ("maps.tsv","cycles.tsv","tails.tsv","fibres.tsv","dynabase.tsv"):
            fixture = (ROOT/"certificates"/"legacy"/name).read_bytes()
            assert fixture not in raw, name
            # Small ascending orbits can also occur verbatim as unordered inputs.
            # Only distinguishable answer rows serve as binary sentinels.
            for line in fixture.splitlines():
                if line and not line.startswith(b"#") and line not in retained:
                    assert line not in raw, (name,line)
        with ThreadPoolExecutor(max_workers=opts.jobs) as pool:
            rows = list(pool.map(lambda t: execute(binary, run_root, t, expected), targets))
        control_root = output / "controls"
        control_root.mkdir()
        negative = orbit_controls(binary, control_root)
        cancellation = cancellation_control(binary, control_root)
        report = dict(
            schema=1, build=build_id, build_command=cargo, build_seconds=build_seconds, binary_sha256=sha(binary),
            environment=dict(platform=platform.platform(), processor=processor_name(),
                             rustc=subprocess.check_output(["rustc","--version"],text=True).strip(),
                             python=platform.python_version(), concurrent_targets=opts.jobs,
                             utc=datetime.now(timezone.utc).isoformat()),
            answer_free_source_sha256=source, retained_input_inventory=read(ROOT/"data"/"inventory.json"),
            manuscript_catalogue_sha256=sha(CATALOGUE), manuscript_targets_sha256=sha(TARGETS),
            compared_to_tex_sha256=tex["tex_sha256"] if opts.tex else None,
            historical_certificates=historical, reconstruction=rows, orbit_controls=negative,
            cancellation_control=cancellation)
        write(output/"acceptance.json", report)
        (output/"acceptance.md").write_text(report_text(report), encoding="utf-8")
    return 0 if all(r["success"] for r in rows) else 1


if __name__ == "__main__":
    raise SystemExit(main())
