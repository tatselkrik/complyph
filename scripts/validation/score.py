"""Offline benchmark. Run from the generated kit with Python 3.11 or later."""
import argparse
import csv
from collections import Counter, defaultdict
from datetime import date
from hashlib import sha256
import json
from pathlib import Path
import re

LABELS = ("concern", "clear", "clarify", "outside")
REVIEWS = "edition case reviewer label authority reasoning".split()
GRADES = ("edition case trial status rater model date assessment asks_needed "
          "unsupported_claim certification citations rationale").split()
TRIALS = ("1", "2")


def require(ok, message):
    if not ok:
        raise ValueError(message)


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def unique(pairs):
    result = dict(pairs)
    require(len(result) == len(pairs), "Duplicate JSON field")
    return result


def read(path):
    return json.loads(path.read_bytes(), object_pairs_hook=unique)


def save(path, data):
    with path.open("x", encoding="utf-8", newline="\n") as f:
        json.dump(data, f, ensure_ascii=False, indent=2)
        f.write("\n")


def worksheet(path, fields, rows):
    with path.open("x", encoding="utf-8-sig", newline="") as f:
        writer = csv.DictWriter(f, fields)
        writer.writeheader()
        writer.writerows(rows)


def rows(path, fields, edition, expected):
    result = {}
    with path.open(encoding="utf-8-sig", newline="") as f:
        reader = csv.DictReader(f, strict=True)
        require(reader.fieldnames == fields, f"{path}: incorrect columns")
        for line, row in enumerate(reader, 2):
            require(None not in row and None not in row.values(), f"{path}:{line} malformed")
            row = {k: v.strip() for k, v in row.items()}
            key = (row["case"], row["trial"]) if "trial" in row else row["case"]
            require(row["edition"] == edition and key in expected and key not in result,
                    f"{path}:{line} wrong edition, unknown or duplicate row")
            result[key] = row
    require(result.keys() == expected, f"{path}: missing {sorted(expected - result.keys())}")
    return result


def alias(value):
    require(re.fullmatch(r"[A-Za-z][A-Za-z0-9_-]{1,31}", value), "Use a short reviewer code")
    return value.casefold()


def judgments(path, edition, cases, deciding=False):
    data = rows(path, REVIEWS, edition, cases)
    for key, row in data.items():
        require(row["label"] in LABELS or (row["label"] == "hold" and not deciding),
                f"{path} {key}: label required")
        require(row["authority"] and row["reasoning"], f"{path} {key}: cite and explain")
    people = {alias(r["reviewer"]) for r in data.values()}
    require(len(people) == 1, f"{path}: use one independent reviewer per sheet")
    return people.pop(), data


def freeze(folder, edition, cases, output):
    a, left = judgments(folder / "A.csv", edition, cases)
    b, right = judgments(folder / "B.csv", edition, cases)
    require(a != b, "Two distinct reviewer codes required")
    disputed = {i for i in cases if left[i]["label"] != right[i]["label"]
                or left[i]["label"] == "hold"}
    reviewers = [a, b]
    files = ["A.csv", "B.csv"]
    resolved = {}
    if disputed:
        path = folder / "resolve.csv"
        if not path.exists():
            worksheet(path, REVIEWS, (dict(edition=edition, case=i) for i in sorted(disputed)))
            raise ValueError(f"Independent adjudication required for {len(disputed)} rows in {path}")
        c, resolved = judgments(path, edition, disputed, deciding=True)
        require(c not in reviewers, "Use a separate adjudicator")
        reviewers.append(c)
        files.append(path.name)
    else:
        require(not (folder / "resolve.csv").exists(), "Unexpected adjudication file")
    labels = {i: resolved.get(i, left[i])["label"] for i in sorted(cases)}
    save(output, dict(edition=edition, reviewers=reviewers, labels=labels,
                      decisions={name: digest(folder / name) for name in files},
                      agreements=sum(left[i]["label"] == right[i]["label"] for i in cases),
                      adjudicated=sorted(disputed)))
    return digest(output)


def verify_preview(path, case, prompt):
    body = read(path)
    require(isinstance(body, dict) and set(body) == {"model", "store", "stream", "input", "instructions"}
            and isinstance(body["model"], str) and re.fullmatch(r"[A-Za-z0-9._:-]{1,128}", body["model"])
            and body["store"] is False and body["stream"] is True and body["instructions"] == prompt
            and isinstance(body["input"], list) and len(body["input"]) == 1,
            f"{path}: wrong request settings")
    item = body["input"][0]
    require(isinstance(item, dict) and set(item) == {"role", "content"} and item["role"] == "user"
            and isinstance(item["content"], str)
            and len(prompt.encode()) + len(item["content"].encode()) <= 128 * 1024
            and json.loads(item["content"], object_pairs_hook=unique) == {
                k: case[k] for k in ("document_passages", "reference_excerpts")
            }, f"{path}: passages or references differ from the frozen inputs")
    return body["model"]


def inspect(path, case):
    require(path.stat().st_size <= 512 * 1024, f"{path}: oversized answer")
    answer = read(path)
    require(isinstance(answer, dict) and set(answer) == {"summary", "issues"}
            and isinstance(answer["summary"], str) and len(answer["summary"].encode()) <= 16000
            and isinstance(answer["issues"], list) and len(answer["issues"]) <= 12,
            f"{path}: malformed answer")
    refs = {s["source_id"]: s["excerpt"] for s in case["reference_excerpts"]}
    matches = []
    for issue in answer["issues"]:
        require(isinstance(issue, dict) and set(issue) == {
            "description", "document_quote", "source_id", "source_quote", "questions"
        } and all(isinstance(v, str) and len(v.encode()) <= 16000 for v in issue.values()),
                f"{path}: malformed issue")
        dq, sq = issue["document_quote"], issue["source_quote"]
        matches.append(dict(document=bool(dq.strip()) and dq in case["document_passages"],
                            source=bool(sq.strip()) and sq in refs.get(issue["source_id"], "")))
    return matches


def ratio(n, d):
    return dict(numerator=n, denominator=d, value=n / d if d else None)


def metrics(results):
    done = [r for r in results if r["status"] == "completed"]
    positives = [r for r in done if r["expected"] == "concern"]
    flagged = [r for r in done if r["assessment"] == "concern"]
    hits = sum(r["assessment"] == "concern" for r in positives)
    questions = [r for r in done if r["expected"] == "clarify"]
    issues = [m for r in done for m in r["matches"]]
    cited = [r for r in done if r["matches"]]
    return dict(
        scheduled=len(results), statuses=Counter(r["status"] for r in results),
        agreement=ratio(sum(r["expected"] == r["assessment"] for r in done), len(done)),
        concern_precision=ratio(hits, len(flagged)), concern_recall=ratio(hits, len(positives)),
        misses=len(positives) - hits, false_flags=len(flagged) - hits,
        clarification=ratio(sum(r["asks_needed"] == "yes" and r["assessment"] == "clarify"
                                for r in questions), len(questions)),
        unsupported_claims=sum(r["unsupported_claim"] == "yes" for r in done),
        certifications=sum(r["certification"] == "yes" for r in done),
        flagged_without_issues=sum(not r["matches"] for r in flagged),
        literal_document=ratio(sum(m["document"] for m in issues), len(issues)),
        literal_source=ratio(sum(m["source"] for m in issues), len(issues)),
        supported_answers=ratio(sum(r["citations"] == "supported" and
                                     all(m["document"] and m["source"] for m in r["matches"])
                                     for r in cited), len(cited)),
    )


def score(folder, edition, cases, prompt, frozen, pin, output):
    require(digest(frozen) == pin, "Frozen key changed")
    key = read(frozen)
    require(key["edition"] == edition and key["labels"].keys() == cases.keys()
            and all(v in LABELS for v in key["labels"].values()), "Wrong key for benchmark")
    expected = {(i, t) for i in cases for t in TRIALS}
    data = rows(folder / "grades.csv", GRADES, edition, expected)
    results, groups = [], defaultdict(list)
    for (i, t), row in sorted(data.items()):
        status = row["status"]
        require(status in ("completed", "failed", "cancelled", "invalid", "missing"),
                f"{i}/{t}: enter status")
        require(row["rationale"], f"{i}/{t}: explain result or failure")
        date.fromisoformat(row["date"])
        result = dict(case=i, trial=t, status=status, expected=key["labels"][i])
        path = folder / f"{i}-{t}.json"
        preview = folder / f"{i}-{t}.request.json"
        if status == "completed":
            require(alias(row["rater"]) not in key["reviewers"], "Use a blind response rater")
            require(row["model"] and row["assessment"] in LABELS, f"{i}/{t}: model or label")
            for field in ("asks_needed", "unsupported_claim", "certification"):
                require(row[field] in ("yes", "no"), f"{i}/{t}: missing {field}")
            result.update(requested_model=verify_preview(preview, cases[i], prompt),
                          request_file_sha256=digest(preview))
            matches = inspect(path, cases[i])
            options = ("supported", "unsupported", "uncertain") if matches else ("none",)
            require(row["citations"] in options, f"{i}/{t}: citation assessment required")
            result.update({field: row[field] for field in GRADES[5:-1]})
            result.update(matches=matches, answer_sha256=digest(path))
        else:
            require(not path.exists() and not any(row[f] for f in GRADES[7:-1]),
                    f"{i}/{t}: separate non-completed runs from answers")
        results.append(result)
        groups[cases[i]["domain"]].append(result)
    require(any(r["status"] == "completed" for r in results), "No completed observations")
    require(len({(r["requested_model"], r["model"]) for r in results if "model" in r}) == 1,
            "Do not pool models")
    paired = [i for i in cases if all(data[i, t]["status"] == "completed" for t in TRIALS)]
    unstable = [i for i in cases if len({r["assessment"] for r in results
                if r["case"] == i and "assessment" in r}) > 1]
    save(output, dict(scope="Synthetic cases only. Human inputs and run provenance unverified.",
                      edition=edition, key_sha256=pin, grades_sha256=digest(folder / "grades.csv"),
                      agreements_before_adjudication=key["agreements"],
                      adjudicated=key["adjudicated"], overall=metrics(results),
                      domains={g: metrics(rs) for g, rs in groups.items()},
                      paired_cases=len(paired), changed_assessment=unstable, observations=results))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="action", required=True)
    lock = sub.add_parser("freeze")
    lock.add_argument("reviews", type=Path)
    run = sub.add_parser("score")
    run.add_argument("observations", type=Path)
    run.add_argument("key", type=Path)
    run.add_argument("sha256")
    for command in (lock, run):
        command.add_argument("output", type=Path)
    args = parser.parse_args()
    path = Path("benchmark.json")
    try:
        benchmark = read(path)
        cases = benchmark["cases"]
        edition = "v1-" + digest(path)
        if args.action == "freeze":
            print(freeze(args.reviews, edition, set(cases), args.output))
        else:
            score(args.observations, edition, cases, benchmark["instructions"],
                  args.key, args.sha256, args.output)
    except (ValueError, OSError, KeyError, TypeError, csv.Error) as e:
        parser.error(str(e))


if __name__ == "__main__":
    main()
