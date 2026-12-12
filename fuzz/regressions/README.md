Keep minimized synthetic failures under `reader_frames/`, `reader_readiness/`
or `reading_metadata/`,
with an explanation of the defect/fix here. Stable replay and the smoke campaign
include those directories when present. No discovered failures are recorded yet.

Preserve the original failure in the local/CI artifact first. Reproduce and
minimize it with the same pinned toolchain before committing it. Never add real
documents, user paths, credentials or private content as seeds or regressions.
