`lato-metrics.json` captures the previous renderer's interpretation of the
unchanged bundled Lato Regular/Bold fonts using ttf-parser 0.25.1, before the
Skrifa migration. It records units, line/bounding metrics, and every mapped
Unicode codepoint's glyph ID and horizontal advance. It is comparison data;
the test and application do not depend directly on the old parser.

The parity test checks all Unicode scalar values, including absent mappings,
so the migration cannot silently change supported text, glyph encoding or PDF
line widths. The old parser's U+FFFF sentinel mapping to glyph zero is explicitly
rejected: it is a missing-glyph symbol rather than displayable report text.
Font files and their OFL license remain in `assets/fonts`.
