# Synthetic accuracy fixtures

All files here are fictional technical test inputs. They are not employment
templates, client records, or legal opinions.

`corpus.json` contains hand-authored statements, exact expected values and
document outcomes for the existing twenty-check profile. The generator does not
import or run the checking engine to obtain expected answers.

The seventeen Word/PDF documents are test-only files. They are not added to the
installed Samples. See [the profile](../../../../../docs/SYNTHETIC_ACCURACY.md)
for coverage, failures reproduced, commands and interpretation limits.

Verify fixture bytes with:

```text
python scripts/generate-accuracy-fixtures.py --check
```
