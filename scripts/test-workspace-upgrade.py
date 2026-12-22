"""Exercise the 0.18.0 to protected Windows workspace upgrade on fictional data."""
import argparse
import hashlib
import json
import shutil
import sqlite3
import subprocess
import zipfile
from pathlib import Path


RELEASE_SHA256 = "d6a6b17626e29af806c6ba819262c064048d1bdd2fef7beae5727fa5df2407c7"
DATABASE = Path("private/workspace.sqlite3")
NOTE = "Fictional follow-up for the earlier agreement only."


def require(ok, message):
    if not ok:
        raise RuntimeError(message)


def digest(path):
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def unpack(archive, work):
    # Bind the checked bytes to the binaries that create the old workspace.
    with archive.open("rb") as f:
        require(hashlib.file_digest(f, "sha256").hexdigest() == RELEASE_SHA256,
                "Unexpected 0.18.0 archive")
        f.seek(0)
        with zipfile.ZipFile(f) as bundle:
            bundle.extractall(work / "baseline")
    return work / "baseline/ComplyPH/ComplyPH.exe"


def run(app, data, *args):
    subprocess.run([app, *args, "--data-dir", data], check=True, timeout=120)


def diagnostic(app, data, output, *args, request=None):
    if request is not None:
        metadata = output.with_suffix(".request.json")
        metadata.write_text(json.dumps(request), encoding="utf-8")
        args = (*args, "--metadata", metadata)
    run(app, data, *args, "--output", output)
    return json.loads(output.read_bytes())


def comparison(app, data, work, label, request):
    result = diagnostic(app, data, work / f"{label}.json", "--document-action",
                        request={"action": "compare", "request": request})
    # Ignore only the time each diagnostic view was generated, never saved times.
    result.pop("captured_at")
    for side in ("left", "right"):
        result[side]["review"]["workflow"].pop("captured_at")
    return result


def seed(archive, work):
    work.mkdir(parents=True, exist_ok=False)
    old = unpack(archive, work)
    data = work / "workspace"
    samples = old.parent / "Samples"
    expected = json.loads((samples / "expected-revisions.json").read_bytes())
    scope = work / "scope.json"
    scope.write_text(json.dumps(expected["context"]), encoding="utf-8")
    files = {}
    reviews = []
    for name in ("original", "corrected"):
        doc = work / f"Fictional agreement - {name}.docx"
        shutil.copyfile(samples / f"Synthetic revision {name}.docx", doc)
        files[doc] = digest(doc)
        if reviews:
            first_id = reviews[0]["document_id"]
            group = diagnostic(old, data, work / "initial.json", "--document-action",
                               request={"action": "history", "document_id": first_id})
            diagnostic(old, data, work / "linked.json", "--document-action", request={
                "action": "add_revision", "document_id": first_id, "path": str(doc),
                "expected_group_id": group["group_id"]})
        review = diagnostic(old, data, work / f"{name}.json", "--check-file", doc,
                            "--context", scope)
        findings = review["review"]["findings"]
        require(len(findings) == 20 and [f["outcome"] for f in findings[:5]]
                == expected[f"{name}_outcomes"], "Unexpected baseline findings")
        reviews.append(review)

    review_id = str(reviews[0]["id"])
    state = diagnostic(old, data, work / "initial-state.json", "--review-state", review_id)
    rule = expected["rules"][0]
    diagnostic(old, data, work / "resolved.json", "--review-action", review_id, request={
        "review_fingerprint": state["review_fingerprint"], "rule_id": rule,
        "expected_revision": 0, "reviewer": "Synthetic reviewer", "note": NOTE,
        "status": "resolved"})
    history = diagnostic(old, data, work / "history.json", "--document-action",
                         request={"action": "history", "document_id": reviews[0]["document_id"]})
    readers = {r["id"]: r["reading_id"] for v in history["versions"] for r in v["reviews"]}
    request = {}
    for side, review in zip(("left", "right"), reviews):
        request[f"{side}_review_id"] = review["id"]
        request[f"{side}_reading_id"] = readers[review["id"]]
    before = comparison(old, data, work, "before", request)
    by_rule = {f["rule_id"]: f for f in before["findings"]}
    events = before["left"]["review"]["workflow"]["events"]
    require([by_rule[r]["change"] for r in expected["rules"]] == expected["corrected_changes"]
            and by_rule[rule]["left_status"] == "resolved"
            and by_rule[rule]["right_status"] == "unresolved"
            and len(events) == 1 and events[0]["note"] == NOTE
            and not before["right"]["review"]["workflow"]["events"],
            "Reviewer history was not isolated by version")
    for side, sha in zip(("left", "right"), files.values()):
        require(before[side]["reading"]["saved"]["sha256"] == sha
                and before[side]["review"]["exact_reading"], "Missing exact reading")
    require((data / DATABASE).read_bytes().startswith(b"SQLite format 3\0"),
            "The released fixture must start as plain SQLite")
    return data, files, request, before


def verify_copy(app, data, work, label, request, before):
    run(app, data, "--verify-workspace")
    database = data / DATABASE
    require((data / "private/workspace.key").is_file() and database.is_file(),
            "Missing protected workspace files")
    raw = database.read_bytes()
    require(not raw.startswith(b"SQLite format 3") and NOTE.encode() not in raw,
            "Private data is still readable")
    db = sqlite3.connect(database.as_uri() + "?mode=ro", uri=True)
    try:
        db.execute("SELECT count(*) FROM sqlite_master").fetchone()
    except sqlite3.DatabaseError as exc:
        if exc.sqlite_errorcode != sqlite3.SQLITE_NOTADB:
            raise
    else:
        raise RuntimeError("Plain SQLite opened protected history")
    finally:
        db.close()
    require(comparison(app, data, work, label, request) == before,
            f"Saved readings, comparison or reviewer history changed in {label}")


def source_digest(catalog):
    # New checks register current rule profiles. Preserve source versions,
    # citations and their exact offline text and bytes independently of that metadata.
    db = sqlite3.connect(catalog.as_uri() + "?mode=ro", uri=True)
    try:
        digest = hashlib.sha256()
        for table in ("sources", "source_versions", "source_snapshots", "active_source_versions"):
            for row in db.execute(f"SELECT * FROM {table} ORDER BY 1"):
                for value in row:
                    raw = value if isinstance(value, bytes) else json.dumps(value).encode()
                    digest.update(len(raw).to_bytes(8, "big"))
                    digest.update(raw)
        return digest.hexdigest()
    finally:
        db.close()


def upgrade(app, archive, work):
    data, files, request, before = seed(archive, work)
    catalog = data / "library/catalog.sqlite3"
    public_hash = digest(catalog)
    # A historical comparison must work even if one original is no longer there.
    original = next(iter(files))
    moved = work / "Moved fictional agreement.docx"
    original.rename(moved)
    try:
        run(app, data, "--protect-workspace")
        backup, = (data / "backups").glob("private-*")
        run(app, data, "--protect-workspace")
        require(list((data / "backups").glob("private-*")) == [backup],
                "Repeated protection created a second migration backup")
        verify_copy(app, data, work, "upgraded", request, before)
        pdf = work / "historical.pdf"
        run(app, data, "--export-review-pdf", str(request["left_review_id"]), "--output", pdf)
        require(pdf.read_bytes().startswith(b"%PDF-"), "Historical PDF export failed")
    finally:
        moved.rename(original)
    require(digest(catalog) == public_hash, "Private migration changed the public catalog")
    sources = source_digest(catalog)
    # A new save must be writable and independent of both retained decisions.
    fresh = diagnostic(app, data, work / "fresh.json", "--check-file", original,
                       "--context", work / "scope.json")
    require(fresh["id"] not in (request["left_review_id"], request["right_review_id"]),
            "New review reused an existing ID")
    state = diagnostic(app, data, work / "fresh-state.json", "--review-state", str(fresh["id"]))
    require(not state["events"] and state["saved"] == fresh, "Unexpected fresh review history")
    verify_copy(app, data, work, "after-save", request, before)
    verify_copy(app, backup, work, "recovered", request, before)
    history = diagnostic(app, backup, work / "backup-history.json", "--document-action",
                         request={"action": "history", "document_id": fresh["document_id"]})
    require(sorted(r["id"] for v in history["versions"] for r in v["reviews"])
            == sorted([request["left_review_id"], request["right_review_id"]]),
            "Recovery snapshot includes changes made after migration")
    require(all(digest(path) == sha for path, sha in files.items()), "An original changed")
    require(source_digest(catalog) == sources, "New review changed saved legal sources")
    return {"post_upgrade_save_passed": True, "profile": "workspace-upgrade-0.18.0-v1", "archive_sha256": RELEASE_SHA256,
            "exact_readings": len(files), "checks_per_review": 20,
            "review_history_preserved": True, "encrypted_recovery_passed": True,
            "originals_preserved": True, "catalog_preserved": True, "offline_export_passed": True}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ("app", "archive", "work", "output"):
        parser.add_argument("--" + arg, required=True, type=Path)
    args = parser.parse_args()
    require(not args.output.exists(), "Use an unused output path")
    result = upgrade(args.app.resolve(strict=True), args.archive, args.work.resolve())
    with args.output.open("x", encoding="utf-8") as out:
        json.dump(result, out, indent=2)
    print("0.18.0 linked revisions, HR history, protected recovery and offline export passed.")
