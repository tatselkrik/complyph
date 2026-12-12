# ComplyPH

Read the project-root `memory.md` once before substantive work. Treat its entries as historical evidence, with current user instructions and current source taking precedence.

Maintain project memory by appending a short dated entry only for a new reusable project-specific preference, decision or verified lesson. Check for duplicates first. Keep temporary progress and test results in task checkpoints. Exclude credentials, contact details, private links, client or participant information, raw transcripts and hidden reasoning. Preserve useful superseded history in `memory.archive.md` before removing it from active memory.

Use the existing README, security documentation and GitHub workflows for build and release requirements. Preserve unrelated user changes and existing review history. Use synthetic documents for automated acceptance checks.

## CI habit

- Before publishing a development commit, run the relevant local formatting, tests and warning checks for the changed code. Validate changed test helpers and fixtures too. Include Windows ownership, ACL, runtime and installer checks when affected.
- Run quick syntax, fixture and targeted regression checks before expensive builds and installation tests. Add an early regression check when a newly found failure can be caught there.
- Before publishing, run `python scripts/preflight-native-osv.py --output <new-ignored-report-path>` from the repository root to catch native source-advisory drift early. Unresolved matches or validation/service failures block publication until assessed. This diagnostic check never replaces the full native advisory gate or exact-source CI.
- Keep development changes on a branch. Move a candidate to `main` only after all required CI jobs, including **Test, build, and install**, pass for that exact commit. Preserve the existing exact-main and release-verification gates.
- Record checks that cannot run locally and verify them in the appropriate CI environment. Investigate failures and fix their causes; report only checks that actually passed.

## Commit signatures

- Sign every future commit. Use a signing-capable publication path and confirm GitHub reports `commit.verification.verified` is true for the exact candidate before promoting it to `main`. If signing is unavailable, resolve it before creating or publishing commits; do not fall back to unsigned commits.

Follow [the signed publication workflow](docs/COMMIT_WORKFLOW.md). CI must check the actual PR head or pushed commit, not only a generated merge commit.
