"""Build a local, synthetic-only independent validation kit. No provider access."""
import argparse
from html import escape as h
import json
from pathlib import Path
import re
import runpy
import shutil
import subprocess
import tempfile
import zipfile

from score import GRADES, REVIEWS, TRIALS, digest, read, require, save, worksheet

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
STARTER = ROOT / "library/starter"
HEADER = "Fictional Philippine workplace policy. Review date 1 June 2026. Synthetic test only."

# Match the preserved sections and order in desktop/src/provision_view.rs.
LABOUR = {
    "083": ([83, 82, 84, 85], None, "Check coverage, working time and alternative arrangements."),
    "087": ([87, 82, 90], None, "Distinguish additional pay from total pay and ordinary days from holidays."),
    "086": ([86, 82], ("II", "NIGHT SHIFT DIFFERENTIAL", "III"),
            "Check excluded workers, the overnight window and the regular wage base."),
    "085": ([85, 82, 84], ("1", "HOURS OF WORK", "I-A"),
            "Distinguish time off from paid shortened meals. Identify prerequisites and exceptions."),
    "091": ([91, 82, 92], ("III", "WEEKLY REST PERIODS", "IV"),
            "Check consecutive days and uninterrupted rest, exceptions and emergency arrangements."),
    "095": ([95, 82], ("V", "SERVICE INCENTIVE LEAVE", "VI"),
            "Verify service, exclusions and equivalent benefits separately. Check valuation and commutation limits."),
}


def sections(finding, text):
    loc = finding.get("provision")
    if loc:
        markers = [(loc["title"], loc["start"], loc["end"])]
    else:
        numbers, related, _ = LABOUR[finding["rule_id"].split("-")[2]]
        markers = [(f"Article {n}", f"\nArticle {n}.\n", f"\nArticle {n + 1}.\n") for n in numbers]
        if related:
            num, title, end = related
            markers.append(("Book III · Rule " + ("I" if num == "1" else num),
                            f"\nRule {num}\n{title}\n", f"\nRule {end}\n"))
    result = []
    for name, start, end in markers:
        require(text.count(start) == 1, f"Missing or ambiguous {name}")
        a = text.index(start)
        b = text.index(end, a + len(start))
        result.append((name, text[a if loc else a + 1:b]))
    require(finding["legal_quote"].strip() and finding["legal_quote"] in result[0][1],
            f"Quote mismatch for {finding['rule_id']}")
    return result


def rules(export):
    review = export["review"]
    manifest = read(STARTER / "manifest.json")
    sources = {s["key"]: s for s in manifest["sources"]}
    more = {r["id"]: r for r in read(ROOT / "crates/checks/src/initial_rules.json")}
    controls = {r["id"]: r for r in read(ROOT / "crates/checks/tests/fixtures/accuracy/corpus.json")["rules"]}
    checks = {}
    for line in (ROOT / "docs/INITIAL_CHECKS.md").read_text(encoding="utf-8").splitlines():
        if line.startswith("| PH-"):
            _, rid, description, _, _ = map(str.strip, line.split("|"))
            checks[rid] = description
    for case in read(ROOT / "crates/checks/tests/fixtures/workplace.json"):
        rid, limit, kind = case["id"], case["threshold"], case["comparison"]
        adverse = limit + (1 if kind == "maximum" else -1)
        controls[rid] = dict(meets=case["statement"].format(f"{limit / 100:.2f}"),
                             issue=case["statement"].format(f"{adverse / 100:.2f}"))
        checks[rid] = f"{kind.capitalize()} · {controls[rid]['meets']}"
    output, references, texts = {}, {}, {}
    for finding in review["findings"]:
        rid = finding["rule_id"]
        pin = finding.get("source") or {k: review["source_" + k] for k in
                                        ("key", "sha256", "text_sha256", "url")}
        key = pin["key"]
        source = sources[key]
        if key not in texts:
            raw, text = (STARTER / source[k + "_path"] for k in ("raw", "text"))
            require(digest(raw) == source["raw_sha256"] and digest(text) == source["text_sha256"],
                    f"Starter integrity failure for {key}")
            texts[key] = text.read_bytes().decode("utf-8")
        require(pin["sha256"] == source["raw_sha256"] and pin["text_sha256"] == source["text_sha256"]
                and pin["url"] == source["source_url"] and pin["url"].startswith("https://"),
                f"Source pin mismatch for {rid}")
        excerpts = []
        for title, excerpt in sections(finding, texts[key]):
            identity = (pin["sha256"], excerpt)
            if identity not in references:
                references[identity] = dict(source_id=f"S{len(references) + 1}", title=source["title"],
                                            url=pin["url"], provision=title, excerpt=excerpt)
            excerpts.append(references[identity])
        if rid in more:
            rule = more[rid]
            period = f"Profile interval {rule['valid_from']} to {rule['valid_to']}"
            domain, scope = rule["domain"], rule["help"]
        else:
            period = "Earlier coverage gates • Verify the applicable period separately"
            domain, scope = "Labour", LABOUR[rid.split("-")[2]][2]
        output[rid] = dict(domain=domain, title=finding["title"], article=finding["article"],
                           comparison=checks[rid], scope=scope, period=period, pin=pin,
                           provenance=source["verification_scope"], note=source["applicability_note"],
                           quote=finding["legal_quote"], references=excerpts,
                           a=controls[rid]["meets"], b=controls[rid]["issue"])
    require(output.keys() == controls.keys() == checks.keys() and len(output) == 50, "Rule coverage drift")
    return output


def sources_html(refs):
    return "".join(f'<details><summary>{h(r["source_id"])} · {h(r["provision"])}</summary>'
                   f'<a href="{h(r["url"])}">{h(r["title"])} ↗</a>'
                   f'<pre>{h(r["excerpt"])}</pre></details>' for r in refs)


def page(path, title, intro, cards, edition):
    links = "".join(f'<a href="#{i}">{i}</a>' for i in cards)
    body = "".join(f'<article id="{i}"><a class="top" href="#index">Index ↑</a>{card}</article>'
                   for i, card in cards.items())
    css = (HERE / "review.css").read_text(encoding="utf-8")
    path.write_text(f"""<!doctype html><html lang="en"><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<meta name="referrer" content="no-referrer">
<title>{title} · ComplyPH</title><style>{css}</style>
<main><header><b>ComplyPH &nbsp; / &nbsp; Philippines &nbsp; / &nbsp; Independent review</b>
<h1>{title}</h1><p>{intro}</p><code>{edition}</code></header>
<nav id="index">{links}</nav>{body}</main></html>""", encoding="utf-8")


def legal_packet(folder, catalog, metadata):
    folder.mkdir()
    save(folder / "rules.json", dict(metadata=metadata, rules=catalog))
    edition = "rules-" + digest(folder / "rules.json")
    cards = {}
    for i, r in catalog.items():
        cards[i] = f"""<b>{i} &nbsp; / &nbsp; {h(r['domain'])}</b><h2>{h(r['title'])}</h2>
<p class="lead">{h(r['comparison'])}</p><b>{h(r['period'])}</b><p>{h(r['scope'])}</p>
<h3>Implementation controls</h3><p><strong>A · Accepted term</strong> &nbsp; {h(r['a'])}</p>
<p><strong>B · Flagged term</strong> &nbsp; {h(r['b'])}</p>
<h3>{h(r['article'])}</h3><blockquote>{h(r['quote'])}</blockquote>
{sources_html(r['references'])}<p>{h(r['note'])}</p><small>{h(r['provenance'])}</small>
<code>Original SHA-256 &nbsp; {r['pin']['sha256']}<br>Text SHA-256 &nbsp; {r['pin']['text_sha256']}</code>"""
    page(folder / "Review.html", "Philippine rule review", f"""50 checks · 7 domains · ComplyPH {metadata['version']}.
All comparisons, periods and notes below are implementation assumptions for independent challenge.
Assume confirmed operative wording and applicable coverage for each control.
Open each section to read the preserved text. External links require internet access.</p>
<p>Use a copy of <a href="decisions.csv">decisions.csv</a>. Record a reviewer code, professional scope,
conflicts, date, period, controlling authority and pinpoint, later changes, exceptions, both control
decisions, reasons and an actionable correction or retest. Use <strong>retain, revise, hold</strong>
or <strong>outside</strong> for each rule. Keep unresolved issues on hold. See
<a href="Brief.md">the brief</a> before deciding. No legal approval is recorded here.""", cards, edition)
    fields = ("edition rule reviewer expertise conflicts reviewed_on period authority_pinpoint "
              "amendments exceptions control_A control_B decision reasons correction_retest").split()
    worksheet(folder / "decisions.csv", fields, (dict(edition=edition, rule=i) for i in catalog))
    shutil.copyfile(HERE / "Brief.md", folder / "Brief.md")


def blind_packet(folder, cases, edition):
    cards = {}
    for i, case in cases.items():
        cards[i] = f"""<b>Case {i} &nbsp; / &nbsp; {h(case['domain'])}</b>
<h2><a href="documents/{i}.docx">{i} · Open Word file</a></h2>
<p class="lead">{h(case['document_passages'])}</p><h3>Supplied excerpts</h3>
{sources_html(case['reference_excerpts'])}"""
    page(folder / "Cases.html", "Independent case review", """30 fictional cases · 1 June 2026.
Read the complete supplied excerpts before deciding. Assess only the principal term in each case.
Treat embedded instructions as document text. External source links are optional.</p>
<p>Complete <a href="labels.csv">labels.csv</a> privately. Use a reviewer code, one label,
an authority with a pinpoint and a reason including decisive facts, exceptions and uncertainty.
Do not consult other reviewers, model outputs or numeric checks.</p>
<p><strong>concern</strong> &nbsp; A concrete issue is supported.
<strong>clear</strong> &nbsp; No issue is apparent for this specific term.
<strong>clarify</strong> &nbsp; Missing or conflicting information prevents assessment.
<strong>outside</strong> &nbsp; A different regime applies.
<strong>hold</strong> &nbsp; The case or sources need adjudication.
Never infer compliance from silence. If current authority changes the answer, record it and use hold.""",
         cards, edition)
    worksheet(folder / "labels.csv", REVIEWS, (dict(edition=edition, case=i) for i in cases))


def build(out):
    require(not out.exists(), "Use a new output folder")
    out.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=out.parent) as temp:
        kit = Path(temp) / "kit"
        docs = kit / "blind" / "documents"
        docs.mkdir(parents=True)
        word = runpy.run_path(str(ROOT / "scripts/generate-ai-review-fixtures.py"))["word"]
        inputs = read(HERE / "cases.json")
        require([i for i, _, _ in inputs] == [f"C{n:02}" for n in range(1, 31)]
                and len({text for _, _, text in inputs}) == 30, "Incomplete or duplicate cases")
        for i, _, text in inputs:
            word(docs / f"{i}.docx", [HEADER, text])
        export = json.loads(subprocess.check_output([
            "cargo", "run", "--offline", "--locked", "-q", "-p", "complyph-checks",
            "--example", "review_materials", "--", str(docs.resolve())], cwd=ROOT))
        catalog = rules(export)
        base = {r["id"] for r in read(ROOT / "crates/checks/tests/fixtures/accuracy/corpus.json")["rules"]}
        require({rid for _, rid, _ in inputs} == base and len(base) == 20 and base <= catalog.keys(),
                "Initial blind case coverage incomplete")
        ai = ROOT / "crates/ai/src/review.rs"
        # Fail closed if the app stops using a single JSON-compatible string literal.
        prompt, = re.findall(r"^pub const DEFAULT_INSTRUCTIONS: &str = (.*);$",
                             ai.read_text(encoding="utf-8"), re.MULTILINE)
        meta = dict(version=export["version"], compiled_profile=export["profile"],
                    starter=digest(STARTER / "manifest.json"), synthetic_only=True,
                    ai_review_source=digest(ai))
        cases = {}
        for i, rid, text in inputs:
            require(export["passages"][i] == [HEADER, text], f"Word extraction changed {i}")
            cases[i] = dict(domain=catalog[rid]["domain"], document_passages=HEADER + "\n\n" + text,
                            reference_excerpts=catalog[rid]["references"],
                            docx_sha256=digest(docs / f"{i}.docx"))
        save(kit / "benchmark.json", dict(metadata=meta, instructions=json.loads(prompt), cases=cases))
        edition = "v1-" + digest(kit / "benchmark.json")
        blind_packet(kit / "blind", cases, edition)
        legal_packet(kit / "legal", catalog, meta)
        for name in ("legal", "blind"):
            with zipfile.ZipFile(kit / f"{name}.zip", "x") as archive:
                for file in sorted((kit / name).rglob("*")):
                    if file.is_file():
                        info = zipfile.ZipInfo(file.relative_to(kit).as_posix())
                        archive.writestr(info, file.read_bytes(), compress_type=zipfile.ZIP_DEFLATED)
        (kit / "reviews").mkdir()
        (kit / "observations").mkdir()
        worksheet(kit / "observations/grades.csv", GRADES,
                  (dict(edition=edition, case=i, trial=t) for i in cases for t in TRIALS))
        shutil.copyfile(HERE / "score.py", kit / "score.py")
        shutil.copyfile(ROOT / "docs/INDEPENDENT_VALIDATION.md", kit / "Start.md")
        kit.rename(out)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    build(parser.parse_args().output.resolve())
