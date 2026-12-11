"""Compare the manuscript's displayed tables and orbit certificates with the catalogue."""
import argparse
from fractions import Fraction
import json
from pathlib import Path
import re
import subprocess
import unicodedata

from manuscript import CATALOGUE, DEGREES, polynomial, validate_count, validate_length


def rational_set(text):
    out = set()
    for chunk in text.split("∪"):
        match = re.fullmatch(r"(±)?\{([^}]+)\}", "".join(chunk.split()))
        assert match, chunk
        sym, values = match.groups()
        terms = values.split(",")
        if "..." in terms:
            assert len(terms) == 4 and terms[2] == "..." and int(terms[1]) == int(terms[0]) + 1
            points = set(range(int(terms[0]), int(terms[-1]) + 1))
        else:
            points = set(map(Fraction, terms))
        out.update(points)
        if sym:
            out.update(-x for x in points)
    return out


def table_rows(text, header, fields, description=False):
    """Consume rows after their column headings, independent of float position."""
    start = re.search(header, text)
    assert start, f"missing PDF table heading: {header}"
    row = re.compile(r"\s*(\d+)\s+" + fields + r"(?=\s|$)")
    pos = start.end()
    result = {}
    for index in range(len(DEGREES)):
        match = row.match(text, pos)
        assert match, f"incomplete PDF table after {header}, row {index + 1}"
        degree = int(match[1])
        assert degree in DEGREES and degree not in result, f"unexpected PDF row {degree}"
        result[degree] = match.groups()[1:]
        pos = match.end()
        if description and index + 1 < len(DEGREES):
            # The last cell is free prose and may wrap across several lines.
            following = re.search(r"\n[ \t]*(?=\d+\s+\d+\s+\d+\s)", text[pos:])
            assert following, f"missing row after degree {degree}"
            pos += following.end()
    return result


def check_text(raw, catalogue):
    # Poppler's raw order keeps the right-hand point count outside the numerator
    # even for aligned, multiline formulae. Remove centered page footers before
    # joining pages so a page number cannot become a coefficient or an orbit node.
    pages = [re.sub(rf"(?:^|\n)[ \t]*{i}[ \t]*\n?\Z", "", page)
             for i, page in enumerate(raw.split("\f"), start=1)]
    text = "\n".join(pages).replace("−", "-").replace("\x01", "")
    text = "".join(c for c in text if unicodedata.category(c) != "Co")
    counts = table_rows(text, r"Degree\s+Achieved\s+DynaBase\s+Construction",
                        r"(\d+)\s+(\d+)", description=True)
    lengths = table_rows(text, r"Degree\s+Achieved\s+DynaBase\s+Achieved\s+DynaBase",
                         r"(\d+)\s+(\d+)\s+(\d+)\s+(\d+)")
    maps = table_rows(text, r"\bd\s+f\s*d\s*\(\s*x\s*\)\s+Points\b",
                      r"([x\d\s+\-()]+?)/\s*(\d+)\s+(\d+)")
    sets = table_rows(text, r"Escape\s+radius\s+Points\b",
                      r"([±{}\d,./\s∪\-]+?})\s+(\d+)\s+(\d+)")

    certs = {(w["degree"], w["metric"]): w for w in catalogue["certificates"]}
    pinned = {w["degree"]: w for w in catalogue["dynabase_v1_polynomial"]}
    for d in DEGREES:
        c = certs[d, "points"]
        num, den, map_count = maps[d]
        xs, radius, set_count = sets[d]
        finite = rational_set(xs)
        validate_count(d, finite, int(map_count), int(set_count), int(counts[d][0]), c["count"])
        assert polynomial(num.replace("(", "").replace(")", ""), den, d) == list(map(Fraction, c["coefficients"]))
        assert finite == set(map(Fraction, c["finite_points"])) and int(radius) == c["radius"]
        assert int(counts[d][1]) == pinned[d]["points"]
        assert list(map(int, lengths[d])) == [certs[d, "period"]["length"], pinned[d]["period"],
                                              certs[d, "tail"]["length"], pinned[d]["tail"]]

    entries = re.split(r"\bDegree\s+(\d+)\s*\.\s*(?=Period\b|Tail\s+length\b)", text)
    seen = set()
    for degree, body in zip(entries[1::2], entries[2::2]):
        d = int(degree)
        heading = re.match(r"(Period|Tail\s+length)\s*:\s*(\d+)\s*\.\s*\(([^)]+)\)", body)
        assert heading, f"invalid orbit annotation in degree {d}"
        metric = "period" if heading[1] == "Period" else "tail"
        assert (d, metric) not in seen, f"duplicate degree {d} {metric}"
        seen.add((d, metric))
        nodes = [Fraction(x.strip()) for x in heading[3].split(",")]
        validate_length(d, metric, nodes, int(heading[2]), int(lengths[d][0 if metric == "period" else 2]))
        c = certs[d, metric]
        assert nodes == list(map(Fraction, c["orbit"]))
        formula = re.search(r"f\s*\(\s*x\s*\)\s*=\s*1\s+(\d+)\s+([x\d\s()+!\-]+?)\s*\.", body[heading.end():])
        assert formula, f"missing {metric} polynomial in degree {d}"
        num = re.sub(r"[()!]", "", formula[2])
        assert polynomial(num, formula[1], d) == list(map(Fraction, c["coefficients"]))
    assert seen == {(d, metric) for d in DEGREES for metric in ("period", "tail")}


def main():
    if not __debug__:
        raise SystemExit("Run the verifier without Python -O so exact checks are enabled.")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("pdf", type=Path)
    path = parser.parse_args().pdf
    raw = subprocess.check_output(["pdftotext", "-raw", "-enc", "UTF-8", path, "-"], encoding="utf-8")
    check_text(raw, json.loads(CATALOGUE.read_text(encoding="utf-8")))
    print("All 42 displayed certificates, including point counts and annotated orbit lengths, agree with the catalogue.")


if __name__ == "__main__":
    main()
