"""Run the real kit offline, with fabricated decisions confined to temporary files."""
import csv
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
import zipfile

import build
import score


def table(path):
    with path.open(encoding="utf-8-sig", newline="") as f:
        return list(csv.DictReader(f))


def write(path, rows):
    with path.open("w", encoding="utf-8-sig", newline="") as f:
        writer = csv.DictWriter(f, list(rows[0]))
        writer.writeheader()
        writer.writerows(rows)


class Kit(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        tmp = tempfile.TemporaryDirectory()
        cls.addClassCleanup(tmp.cleanup)
        cls.kit = Path(tmp.name) / "kit"
        build.build(cls.kit)
        cls.benchmark = score.read(cls.kit / "benchmark.json")

    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.folder = Path(temp.name)
        self.key = self.folder / "key.json"
        self.report = self.folder / "report.json"
        self.labels = table(self.kit / "blind/labels.csv")
        self.grades = table(self.kit / "observations/grades.csv")

    def cli(self, *args, error=None):
        p = subprocess.run([sys.executable, "score.py", *args], cwd=self.kit,
                           text=True, capture_output=True)
        if error:
            self.assertNotEqual(p.returncode, 0)
            self.assertIn(error, p.stderr)
        else:
            self.assertEqual(p.returncode, 0, p.stderr)
        return p.stdout.strip()

    def reviews(self, second="judgeB"):
        for name, code in [("A", "judgeA"), ("B", second)]:
            write(self.folder / f"{name}.csv", [
                dict(r, reviewer=code, label=score.LABELS[n % 4],
                     authority="Simulated section", reasoning="Fixture only")
                for n, r in enumerate(self.labels)
            ])

    def test_package_scope_and_separation(self):
        self.assertEqual(len(self.labels), 30)
        self.assertEqual(len(self.grades), 60)
        self.assertFalse(any(r["label"] for r in self.labels))
        self.assertFalse(any(r["decision"] for r in table(self.kit / "legal/decisions.csv")))
        rules = score.read(self.kit / "legal/rules.json")["rules"]
        self.assertEqual(len(rules), 20)
        self.assertEqual(len({r["domain"] for r in rules.values()}), 7)
        for r in rules.values():
            self.assertIn(r["quote"], r["references"][0]["excerpt"])
        with zipfile.ZipFile(self.kit / "blind.zip") as z:
            self.assertIsNone(z.testzip())
            self.assertEqual(set(z.namelist()), {"blind/Cases.html", "blind/labels.csv"} |
                             {f"blind/documents/C{i:02}.docx" for i in range(1, 31)})
            page = z.read("blind/Cases.html")
            self.assertNotIn(b"Accepted term", page)
            self.assertNotIn(b"PH-LAB-", page)
            self.assertEqual(page.count(b"<article "), 30)
        with zipfile.ZipFile(self.kit / "legal.zip") as z:
            self.assertIsNone(z.testzip())
            self.assertEqual(z.read("legal/Review.html").count(b"<article "), 20)
        with self.assertRaisesRegex(ValueError, "new output"):
            build.build(self.kit)

    def test_drifted_source_or_ambiguous_boundary(self):
        finding = dict(rule_id="example", legal_quote="text",
                       provision=dict(title="title", start="[", end="]"))
        for source in ("[other]", "[text][text]", "text]", "[text"):
            with self.assertRaises(ValueError):
                build.sections(finding, source)

    def test_no_default_key_or_self_review(self):
        write(self.folder / "A.csv", self.labels)
        self.cli("freeze", self.folder, self.key, error="label required")
        self.reviews("JudgeA")
        self.cli("freeze", self.folder, self.key, error="distinct reviewer")
        self.assertFalse(self.key.exists())

    def test_missing_duplicate_or_wrong_edition(self):
        self.reviews()
        path = self.folder / "B.csv"
        rows = table(path)
        for invalid, error in [(rows[:-1], "missing"), (rows + rows[:1], "duplicate"),
                               ([dict(rows[0], edition="x"), *rows[1:]], "wrong edition")]:
            write(path, invalid)
            self.cli("freeze", self.folder, self.key, error=error)

    def test_adjudication(self):
        self.reviews()
        for name in ("A", "B"):
            path = self.folder / f"{name}.csv"
            rows = table(path)
            rows[4]["label"] = "hold"
            if name == "A":
                rows[0]["label"] = "outside"
            write(path, rows)
        self.cli("freeze", self.folder, self.key, error="adjudication required")
        self.assertFalse(self.key.exists())
        path = self.folder / "resolve.csv"
        rows = table(path)
        self.assertEqual([r["case"] for r in rows], ["C01", "C05"])
        for r in rows:
            r.update(label="clarify", reviewer="judgeA", authority="Test", reasoning="Test")
        write(path, rows)
        self.cli("freeze", self.folder, self.key, error="separate adjudicator")
        write(path, [dict(r, reviewer="judgeC") for r in rows])
        pin = self.cli("freeze", self.folder, self.key)
        self.assertEqual(score.digest(self.key), pin)
        self.assertEqual(score.read(self.key)["labels"]["C01"], "clarify")
        self.cli("freeze", self.folder, self.key, error="exists")

    def simulate(self, row, label, bad_quote=False):
        i = row["case"]
        case = self.benchmark["cases"][i]
        name = f"{i}-{row['trial']}"
        inp = {k: case[k] for k in ("document_passages", "reference_excerpts")}
        request = dict(model="test", instructions=self.benchmark["instructions"],
                       input=[dict(role="user", content=json.dumps(inp))], store=False, stream=True)
        score.save(self.folder / f"{name}.request.json", request)
        ref = inp["reference_excerpts"][0]
        issues = []
        if label == "concern":
            issues.append(dict(description="Simulated", questions="", source_id=ref["source_id"],
                               document_quote=inp["document_passages"][-20:],
                               source_quote="invented" if bad_quote else ref["excerpt"][:24]))
        score.save(self.folder / f"{name}.json", dict(summary="Test only", issues=issues))
        row.update(status="completed", assessment=label, rater="reader", model="test",
                   asks_needed="yes" if label == "clarify" else "no", unsupported_claim="no",
                   certification="no", citations="supported" if issues else "none")

    def test_end_to_end_and_rejections(self):
        self.reviews()
        pin = self.cli("freeze", self.folder, self.key)
        args = ("score", self.folder, self.key, pin, self.report)
        grades = self.folder / "grades.csv"
        for row in self.grades:
            row.update(status="missing", date="2026-06-01", rationale="Fixture only")
        write(grades, self.grades)
        self.cli(*args, error="No completed")
        for n, label in enumerate(("concern", "clear", "concern", "clear", "clarify")):
            self.simulate(self.grades[n], label, bad_quote=n == 2)
        self.grades[0]["citations"] = "unsupported"
        for n, status in enumerate(("failed", "cancelled", "invalid"), 5):
            self.grades[n]["status"] = status
        write(grades, self.grades[:-1])
        self.cli(*args, error="missing")
        write(grades, self.grades)
        self.cli(*args)
        result = score.read(self.report)
        totals = result["overall"]
        self.assertEqual(totals["statuses"], dict(completed=5, failed=1, cancelled=1, invalid=1, missing=52))
        self.assertEqual(totals["agreement"], score.ratio(3, 5))
        self.assertEqual(totals["misses"], 1)
        self.assertEqual(totals["false_flags"], 1)
        self.assertEqual(totals["clarification"], score.ratio(1, 1))
        self.assertEqual(totals["concern_precision"], score.ratio(1, 2))
        self.assertEqual(totals["concern_recall"], score.ratio(1, 2))
        self.assertEqual(totals["literal_source"], score.ratio(1, 2))
        self.assertEqual(totals["supported_answers"], score.ratio(0, 2))
        self.assertEqual(result["paired_cases"], 2)
        self.assertEqual(result["changed_assessment"], ["C01", "C02"])
        self.assertIsNone(result["domains"]["SSS"]["agreement"]["value"])
        self.cli(*args, error="exists")
        self.grades[0]["rater"] = "judgeB"
        write(grades, self.grades)
        self.cli(*args, error="blind response rater")
        self.grades[0]["rater"] = "reader"
        write(grades, self.grades)
        preview = self.folder / "C01-1.request.json"
        body = score.read(preview)
        body["input"][0]["content"] = "{}"
        preview.write_text(json.dumps(body), encoding="utf-8")
        self.cli(*args, error="passages or references")
        with self.key.open("a", encoding="utf-8") as f:
            f.write(" ")
        self.cli(*args, error="Frozen key changed")

    def test_bad_issue_and_wrong_source_id(self):
        self.simulate(self.grades[0], "concern")
        path = self.folder / "C01-1.json"
        case = self.benchmark["cases"]["C01"]
        answer = score.read(path)
        answer["issues"][0].update(document_quote=" ", source_id="S999")
        path.write_text(json.dumps(answer), encoding="utf-8")
        self.assertEqual(score.inspect(path, case), [dict(document=False, source=False)])
        del answer["issues"][0]["questions"]
        path.write_text(json.dumps(answer), encoding="utf-8")
        with self.assertRaisesRegex(ValueError, "malformed issue"):
            score.inspect(path, case)
        path.write_text('{"summary":"","issues":[],"issues":[]}', encoding="utf-8")
        with self.assertRaisesRegex(ValueError, "Duplicate JSON"):
            score.inspect(path, case)
