"""Extract the manuscript tables and check the displayed certificates exactly."""
import argparse
from fractions import Fraction as F
import hashlib
import json
from pathlib import Path
import re

from certificate_math import check_witness, escape, verify_graph

ROOT = Path(__file__).resolve().parents[1]
CATALOGUE = ROOT / "certificates" / "manuscript.json"
TARGETS = ROOT / "certificates" / "targets.json"
DEGREES = set(range(2, 16))


def polynomial(source, denominator, degree):
    source = "".join(source.split()).replace("{", "").replace("}", "").replace("^", "")
    coefficients = [F(0)] * (degree + 1)
    seen = set()
    for term in re.findall(r"[+-]?[^+-]+", source):
        m = re.fullmatch(r"([+-]?)(\d*)(x?)(\d*)", term)
        assert m, term
        sign, magnitude, x, power = m.groups()
        assert x or (magnitude and not power), term
        exponent = int(power or 1) if x else 0
        assert exponent <= degree and exponent not in seen, term
        seen.add(exponent)
        coefficients[exponent] = F(int(magnitude or 1) * (-1 if sign == "-" else 1), int(denominator))
    assert coefficients[-1]
    return coefficients


def table(tex, label):
    marker = re.search(r"\\label\s*\{\s*" + re.escape(label) + r"\s*\}", tex)
    assert marker, f"missing table label {label}"
    body = re.search(r"\\midrule\b(.*?)\\bottomrule\b", tex[marker.end():], re.S)
    assert body, f"missing table body for {label}"
    return body[1]


def table_rows(tex, label):
    body = table(tex, label)
    # Only an outer row starts with a degree followed by a column separator.
    # The aligned numerators have internal line breaks followed by & and a term.
    starts = list(re.finditer(r"(?:\A|(?<=\\\\))\s*(\d+)\s*&", body))
    degrees = [int(m[1]) for m in starts]
    assert len(degrees) == len(DEGREES) and set(degrees) == DEGREES, label
    ends = [m.start() for m in starts[1:]] + [len(body)]
    return [(d, body[m.end():end].strip().removesuffix(r"\\").strip())
            for d, m, end in zip(degrees, starts, ends)]


def table_integer(cell):
    cell = cell.strip()
    if cell.startswith(r"\(") and cell.endswith(r"\)"):
        cell = cell[2:-2].strip()
    bold = re.fullmatch(r"\\textbf\s*\{\s*(\d+)\s*\}", cell)
    if bold:
        cell = bold[1]
    assert re.fullmatch(r"\d+", cell), f"invalid numeric table cell {cell!r}"
    return int(cell)


def validate_count(degree, points, *counts):
    expected = len(points) + 1
    assert all(value == expected for value in counts), (
        f"degree {degree}: expected {expected} projective points, found {counts}")


def validate_length(degree, metric, nodes, annotation, summary):
    expected = len(nodes) - (metric == "tail")
    assert len(set(nodes)) == len(nodes) and annotation == summary == expected, (
        f"degree {degree} {metric}: {len(nodes)} nodes, annotation {annotation}, summary {summary}")


def rational_set(source):
    result = set()
    for group in source.split(r"\cup"):
        m = re.fullmatch(r"(\\pm)?\\\{([^{}]+)\\\}", "".join(group.split()))
        assert m, group
        sign, entries = m.groups()
        values = entries.split(",")
        points = set(map(F, range(int(values[0]), int(values[-1]) + 1))) if r"\ldots" in values else set(map(F, values))
        result.update(points)
        if sign:
            result.update(-x for x in points)
    return result


def parse_tex(path):
    source = path.read_bytes()
    tex = re.sub(r"(?<!\\)%[^\n]*", "", source.decode("utf-8"))
    counts = {}
    metrics = {}
    for d, row in table_rows(tex, "tab:preperiodic-counts"):
        achieved, benchmark, _ = row.split("&", 2)
        counts[d] = (table_integer(achieved), table_integer(benchmark))
    for d, row in table_rows(tex, "tab:orbit-lengths"):
        metrics[d] = [table_integer(cell) for cell in row.split("&")]
        assert len(metrics[d]) == 4, f"expected four orbit metrics in degree {d}"
    points = {}
    for d, row in table_rows(tex, "tab:preperiodic-sets"):
        xs, radius, count = row.rsplit("&", 2)
        xs = xs.strip()
        assert xs.startswith(r"\(") and xs.endswith(r"\)"), xs
        points[d] = (sorted(rational_set(xs[2:-2])), table_integer(radius), table_integer(count))
    certificates = []
    for degree, row in sorted(table_rows(tex, "tab:preperiodic-expanded-slash")):
        expression, displayed = row.rsplit("&", 1)
        match = re.search(r"\\bigl\s*\((.*?)\\bigr\s*\)\s*/\s*(\d+)", expression, re.S)
        assert match, f"missing polynomial in degree {degree}"
        num, den = match.groups()
        num = num.replace(r"\\", "").replace("&", "")
        xs, radius, set_count = points[degree]
        validate_count(degree, xs, counts[degree][0], table_integer(displayed), set_count)
        certificates.append(dict(degree=degree, metric="points", mode="manuscript",
            coefficients=list(map(str, polynomial(num, den, degree))), finite_points=list(map(str, xs)),
            radius=radius, growth="17/16" if degree == 2 else "2", count=set_count))

    paragraphs = re.split(r"\\paragraph\s*\{\s*Degree\s+(\d+)\s*\.\s*\}", tex)
    orbits = {}
    for degree, body in zip(paragraphs[1::2], paragraphs[2::2]):
        degree = int(degree)
        tag = re.search(r"\b(Period|Tail\s+length)\s*:\s*(\d+)\s*\.\s*\\\(\s*\(([^)]+)\)\s*\\\)", body)
        assert tag, f"missing orbit annotation or nodes in degree {degree}"
        tail = tag[1] != "Period"
        metric = "tail" if tail else "period"
        nodes = [F(x.strip()) for x in tag[3].split(",")]
        length = int(tag[2])
        validate_length(degree, metric, nodes, length, metrics[degree][2 if tail else 0])
        formula = re.search(
            r"f\s*\(\s*x\s*\)\s*=\s*\\frac\s*\{\s*1\s*\}\s*\{\s*(\d+)\s*\}"
            r"\s*\\left\s*\(\s*\\begin\s*\{aligned\}(.*?)\\end\s*\{aligned\}", body[tag.end():], re.S)
        assert formula, f"missing {metric} polynomial in degree {degree}"
        den, num = formula.groups()
        assert (metric, degree) not in orbits, f"duplicate degree {degree} {metric}"
        orbits[metric, degree] = dict(degree=degree, metric=metric, mode="tail" if tail else "cycle",
            length=length, orbit=list(map(str, nodes)),
            coefficients=list(map(str, polynomial(num.replace(r"\\", "").replace("&", ""), den, degree))))
    assert set(orbits) == {(m, d) for m in ("period", "tail") for d in DEGREES}
    certificates.extend(orbits[key] for key in sorted(orbits))
    pinned = [{"degree":d, "points":counts[d][1], "period":metrics[d][1], "tail":metrics[d][3]}
              for d in sorted(DEGREES)]
    return {"manuscript":path.name, "tex_sha256":hashlib.sha256(source).hexdigest(),
            "certificates":certificates, "dynabase_v1_polynomial":pinned}


def target_rows(catalogue):
    return [{"degree":w["degree"], "metric":w["metric"], "target":w.get("count", w.get("length"))}
            for w in sorted(catalogue["certificates"], key=lambda w: (w["degree"], w["metric"]))]


def verify(catalogue, targets):
    assert target_rows(catalogue) == targets
    assert len(targets) == 42 and len({(x["degree"],x["metric"]) for x in targets}) == 42
    results = []
    for cert in catalogue["certificates"]:
        p = list(map(F, cert["coefficients"]))
        degree, metric = cert["degree"], cert["metric"]
        assert len(p) == degree + 1 and p[-1]
        if metric == "points":
            growth, radius = F(cert["growth"]), cert["radius"]
            escape(p, radius, growth, strict_constant=True)
            actual, info = verify_graph(p, radius, growth)
            claimed = set(map(F, cert["finite_points"]))
            assert len(claimed) == len(cert["finite_points"]) and actual == claimed
            assert len(actual) + 1 == cert["count"]
            results.append(dict(degree=degree, metric=metric, target=cert["count"], verified=True, **info))
        else:
            info = check_witness(degree, metric, cert, cert["length"])
            results.append(dict(degree=degree, metric=metric, target=cert["length"], **info))
    return results


def main():
    if not __debug__:
        raise SystemExit("Run the verifier without Python -O so exact checks are enabled.")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--tex", type=Path, help="also compare the catalogue with the final manuscript TeX")
    parser.add_argument("--extract-to", type=Path, help="write a newly extracted catalogue and targets to a new directory")
    opts = parser.parse_args()
    if opts.extract_to:
        if opts.tex is None:
            parser.error("--extract-to requires --tex")
        catalogue = parse_tex(opts.tex)
        targets = target_rows(catalogue)
        opts.extract_to.mkdir(parents=True, exist_ok=True)
        for name, data in (("manuscript.json", catalogue), ("targets.json", targets)):
            with (opts.extract_to / name).open("x", encoding="utf-8") as output:
                json.dump(data, output, indent=2)
                output.write("\n")
    else:
        catalogue = json.loads(CATALOGUE.read_text(encoding="utf-8"))
        targets = json.loads(TARGETS.read_text(encoding="utf-8"))
        if opts.tex:
            actual = parse_tex(opts.tex)
            assert all(actual[key]==catalogue[key] for key in ("certificates","dynabase_v1_polynomial"))
    verified = verify(catalogue, targets)
    print(f"Verified all {len(verified)} supplied manuscript examples, including the explicit orbit coefficients.")


if __name__ == "__main__":
    main()
