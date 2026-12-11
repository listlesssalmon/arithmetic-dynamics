"""Small final-layout fixtures. Run with python -m unittest discover -s tests."""
import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "independent"))
import check_pdf
import manuscript

# A single complete degree exercises each mandatory table and both orbit types.
TEX_TABLES = [
    ("preperiodic-counts", r"2 & 9 & 9 & Four fibres \\"),
    ("orbit-lengths", r"2 & 3 & 3 & 2 & 2 \\"),
    ("preperiodic-expanded-slash", r"2 & \(\bigl(x^{2} -29\bigr)/4\) & 9 \\"),
    ("preperiodic-sets", r"2 & \(\pm\{1,3,5,7\}\) & 8 & 9 \\"),
]
TEX_ORBITS = [
    r"\paragraph{Degree 2.} Period: 3. \( (0,1,2) \)",
    r"\[ f(x)=\frac{1}{2}\left(\begin{aligned}&-3x^{2}+5x+2\end{aligned}\right). \]",
    r"\paragraph{Degree 2.} Tail length: 2. \( (1,2,0) \)",
    r"\[ f(x)=\frac{1}{1}\left(\begin{aligned}&-2x^{2}+4x\end{aligned}\right). \]",
]
PDF_TABLES = [
    "Degree Achieved DynaBase Construction\n2 9 9 Four fibres",
    "Degree Achieved DynaBase Achieved DynaBase\n2 3 3 2 2",
    "d fd(x) Points\n2 x2 − 29 /4 9",
    "d PrePer(fd, Q) Escape radius Points\n2 ±{1, 3, 5, 7} 8 9",
]
PDF_ORBITS = [
    "Degree 2. Period: 3. (0, 1, 2)\nf(x) = 1 2 −3x2 +5x +2 .",
    "Degree 2. Tail length: 2. (1, 2, 0)\nf(x) = 1 1 −2x2 +4x .",
]


def tex_tables(rows):
    return "\n".join(r"\label{tab:" + label + r"} \midrule " + row + r" \bottomrule"
                     for label, row in rows)


class ManuscriptParsers(unittest.TestCase):
    def setUp(self):
        for module in (manuscript, check_pdf):
            self.enter_patch(module)
        catalogue = json.loads(manuscript.CATALOGUE.read_text(encoding="utf-8"))
        self.catalogue = {k: [row for row in catalogue[k] if row["degree"] == 2]
                          for k in ("certificates", "dynabase_v1_polynomial")}
        self.tex = tex_tables(TEX_TABLES) + "\n" + "\n".join(TEX_ORBITS)
        self.pdf = "\n".join(PDF_TABLES + PDF_ORBITS)

    def enter_patch(self, module):
        scope = patch.object(module, "DEGREES", {2})
        scope.start()
        self.addCleanup(scope.stop)

    def parse_tex(self, text):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "example.tex"
            path.write_text(text, encoding="utf-8")
            return manuscript.parse_tex(path)

    def check_tex(self, text):
        parsed = self.parse_tex(text)
        for key, expected in self.catalogue.items():
            self.assertEqual(parsed[key], expected)

    def test_tex_editorial_changes(self):
        self.check_tex(self.tex)
        changed = "\nNew paragraph.\n".join(TEX_ORBITS[2:] + TEX_ORBITS[:2])
        changed += "\n" + tex_tables(reversed(TEX_TABLES))
        changed = changed.replace("Period: 3.", "Period :\n3 .").replace("length:", "\nlength :")
        changed = changed.replace("& 8 &", "& % an editorial comment\n 8\n &")
        changed = changed.replace("& 9", r"& \textbf{9}")
        self.check_tex(changed)

    def test_pdf_editorial_changes(self):
        check_pdf.check_text(self.pdf, self.catalogue)
        changed = "\nRevised caption.\n".join(PDF_ORBITS[::-1] + PDF_TABLES[::-1])
        changed = changed.replace("Tail length:", "Tail\nlength :").replace("0, 1, 2", "0,\n1, 2")
        changed = changed.replace("− 29", "\n2\n\f− 29").replace("3, 5,", "3,\n1\n\f5,")
        check_pdf.check_text(changed, self.catalogue)

    def test_tex_rejects_incorrect_annotations(self):
        for before, after in [(r"/4\) & 9", r"/4\) & 8"), ("& 8 & 9", "& 8 & 8"),
                              ("Period: 3.", "Period: 2."), ("length: 2.", "length: 3.")]:
            with self.subTest(before=before), self.assertRaises(AssertionError):
                self.parse_tex(self.tex.replace(before, after))

    def test_pdf_rejects_incorrect_annotations(self):
        for before, after in [("/4 9", "/4 8"), ("7} 8 9", "7} 8 8"),
                              ("Period: 3.", "Period: 2."), ("length: 2.", "length: 3.")]:
            with self.subTest(before=before), self.assertRaises(AssertionError):
                check_pdf.check_text(self.pdf.replace(before, after), self.catalogue)

    def test_invalid_summary_number_fails(self):
        with self.assertRaisesRegex(AssertionError, "numeric table cell"):
            self.parse_tex(self.tex.replace("& 9 & 9", "& -9 & 9"))

    def test_consistent_miscounts_still_fail(self):
        changed = self.tex.replace("& 9", "& 8")
        with self.assertRaisesRegex(AssertionError, "expected 9 projective points"):
            self.parse_tex(changed)
        changed = self.pdf.replace(" 9", " 8")
        with self.assertRaisesRegex(AssertionError, "expected 9 projective points"):
            check_pdf.check_text(changed, self.catalogue)
        changed = self.tex.replace("Period: 3", "Period: 4").replace("2 & 3 & 3", "2 & 4 & 3")
        with self.assertRaisesRegex(AssertionError, "3 nodes"):
            self.parse_tex(changed)

    def test_missing_annotations_fail(self):
        for text, before, runner in [
            (self.tex, "Period: 3. ", self.parse_tex),
            (self.pdf, "Tail length: 2. ", lambda x: check_pdf.check_text(x, self.catalogue)),
        ]:
            with self.subTest(before=before), self.assertRaises(AssertionError):
                runner(text.replace(before, ""))


if __name__ == "__main__":
    unittest.main()
