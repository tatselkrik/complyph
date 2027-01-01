"""Exercise the additional workplace checks in an isolated installed Windows workspace."""
from pathlib import Path
import hashlib
import json
import runpy
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]


def require(ok, detail):
    if not ok:
        raise ValueError(detail)


def verify(app, folder):
    def run(name, *args):
        target = folder / name
        subprocess.run([app, *args, "--output", target, "--data-dir", folder / "data"],
                       check=True, timeout=120)
        return target if target.suffix == ".pdf" else json.loads(target.read_bytes())

    controls = json.loads((ROOT / "crates/checks/tests/fixtures/workplace.json").read_bytes())
    ids = {row["id"] for row in controls}
    require(len(ids) == len(controls) == 30, "Incomplete workplace controls")
    word = runpy.run_path(str(ROOT / "scripts/generate-ai-review-fixtures.py"))["word"]
    scope = dict(coverage="covered", exceptions_reviewed=True, review_on="2027-01-01",
                 basis="Synthetic examples only. Independent scenarios and stated bases assumed.")
    context = folder / "scope.json"
    context.write_text(json.dumps(dict(
        normal_hours="unknown", ordinary_overtime="unknown", night_differential="unknown",
        operative_terms_confirmed=True, additional_checks=dict.fromkeys(sorted(ids), scope)
    )), encoding="utf-8")
    expected_hash = hashlib.sha256((ROOT / "crates/checks/src/initial_rules.json").read_bytes()).hexdigest()
    for adverse in (False, True):
        lines = ["Fictional workplace controls. Each term is an independent scenario.",
                 "Read the workplace privacy notice and anti-sexual harassment policy."]
        for row in controls:
            amount = row["threshold"]
            if adverse:
                amount += 1 if row["comparison"] == "maximum" else -1
            lines.append(row["statement"].format(f"{amount / 100:.2f}"))
        doc = folder / f"synthetic-{adverse}.docx"
        word(doc, lines)
        original = doc.read_bytes()
        saved = run(f"review-{adverse}.json", "--check-file", doc, "--context", context)
        review = saved["review"]
        require(review["rule_pack_sha256"] == expected_hash and doc.read_bytes() == original,
                "Pack mismatch or document changed")
        expanded = review["findings"][20:]
        require({f["rule_id"] for f in expanded} == ids and len(expanded) == 30, "Missing workplace terms")
        expected = "potential_issue" if adverse else "stated_term_meets_minimum"
        for f in expanded:
            require(f["outcome"] == expected and len(f["evidence"]) == 1 and f["source"]["key"]
                    and f["provision"]["start"] and f["provision"]["end"],
                    f"{f['rule_id']}: {f['outcome']} instead of {expected}")
        titles = {p["title"] for p in review["hr_prompts"]}
        require({"Employee information", "Harassment and Safe Spaces"} <= titles, "Missing HR topics")
    pdf = run("workplace.pdf", "--export-review-pdf", str(saved["id"]))
    result = run("export.json", "--read-file", pdf)
    text = " ".join(" ".join(u["text"] for u in result["report"]["units"]).split())
    for item in [*sorted(ids), "Questions for HR", "Harassment and Safe Spaces", "ra-11210"]:
        require(item in text, f"Missing PDF item: {item}")
    print("Installed workplace controls passed for 30 pairs, HR prompts and exported evidence.")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as temp:
        verify(Path(sys.argv[1]).resolve(strict=True), Path(temp))
