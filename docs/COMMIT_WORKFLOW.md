# Signed development commits

Every new ComplyPH commit must be signed. GitHub signature verification and CI
results are separate gates: a candidate must pass both before moving to `main`.
Existing unsigned commits remain part of the preserved history.

## Publication path

GitHub's GraphQL
[`createCommitOnBranch`](https://docs.github.com/en/graphql/reference/commits#createcommitonbranch)
mutation supports automatically signed commits. Use an authenticated GitHub CLI
session to invoke it, or another signing-capable path. The connector's plain
Git-data `create_commit` operation is not a signing substitute.

1. Review the complete local change, fixtures and publication privacy boundary.
   Run the checks required by `AGENTS.md`. Before publication, run the fast native
   OSV preflight from the repository root, using a new ignored evidence path:
   `python scripts/preflight-native-osv.py --output dist/security/native-osv-preflight.json`.
   Assess unresolved matches and service/validation failures before publishing.
   The diagnostic preflight does not qualify packaging or replace full CI.
   After Windows dependency, feature or linker changes, run
   `python scripts/windows_imports.py target/release` on the four optimized
   executables before signing. Review new imports with MSVC DUMPBIN /IMPORTS.
   Repeat against the packaged directory in CI.
   Record the reviewed tree and parent.
2. Check `gh auth status --hostname github.com`. If authentication has expired,
   the account owner renews it locally with
   `gh auth login --hostname github.com --git-protocol https --web --scopes workflow`.
   The workflow scope permits the reviewed CI-file changes.
   Keep credentials in the CLI's local credential storage; never put them in
   repository files, command arguments or chat.
3. Create a development branch from the reviewed parent. The GraphQL mutation
   needs an existing branch. Supply its exact `expectedHeadOid` and the reviewed
   file additions/deletions in one request. Do not create an unsigned temporary
   commit or fall back to a different API after failure.
4. Verify the returned commit's parent, tree and GitHub signature record against
   the reviewed candidate. Check Git modes as well as bytes; the mutation has
   no file-mode input. Changes requiring unsupported modes need another signed
   publication path.
5. Fetch the signed object and align the local development branch without
   discarding unrelated work. Open a draft PR and require all four CI jobs,
   including **Test, build, and install**, to pass for that exact commit.
6. Promote the exact passing signed commit to `main` using a checked fast-forward.
   Verify the new main CI run before reporting success. Tags, releases and
   release assets retain their separate authorization and verification gates.

GitHub documents server-side signing as supported by the API, but the actual
returned verification record is still required. If signing or authentication
is unavailable, resolve it before publishing.

## Early CI signature check

The security job checks the PR's actual head SHA, rather than the generated
merge commit. Push and manual runs check `github.sha`. Before advisory scans
and the Windows job, it fetches fresh GitHub commit metadata and requires:

- the response SHA to match the exact candidate;
- `commit.verification.verified` to be the boolean `true`;
- `commit.verification.reason` to be `valid`.

Only the SHA, verification flag and reason are retained in
`dist/security/commit-signature.json`. The check does not retain author contact
details, signature payloads or authentication credentials. API failures,
unsigned commits and incomplete verification fail the job.

`scripts/verify_commit_signature.py` validates that API record. It relies on
metadata fetched from GitHub; a hand-written JSON fixture is not evidence of a
real signed publication. Local regression tests use synthetic records and do
not create commits or contact GitHub:

```text
python -m unittest discover -s scripts/tests -p test_commit_signature.py
```

See GitHub's [signature verification fields](https://docs.github.com/en/rest/commits/commits#get-a-commit)
and [CLI authentication procedure](https://cli.github.com/manual/gh_auth_login).

## Windows recovery checks

Use synthetic data only. Run the optimized desktop with
`--protect-workspace --data-dir PATH` on an existing test workspace, then
`--verify-workspace --data-dir PATH` on both the active folder and the backup.
Compare saved review state, omitting only the diagnostic capture time.
Close other desktop and diagnostic processes before running import tests.
