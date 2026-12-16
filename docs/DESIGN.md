# Interface design

The default desktop theme uses navy and cream. **Settings → Dark mode** switches to navy and slate with mint primary actions. The choice stays in the local workspace. Existing preferences without a theme setting open in light mode. Both modes use the same controls, focus indicators and labeled outcomes.

## Light palette

| Role | Color | Use |
| --- | --- | --- |
| Primary navy | `#142B49` | Primary actions, headings, and focus indicators |
| Deep navy | `#0F2139` | Navigation background |
| Cream | `#F6F1E7` | Main workspace |
| Ivory | `#FFFCF6` | Document surfaces, inputs, dialogs, and cards |
| Muted slate | `#526174` | Supporting text |
| Warm border | `#DDD6C8` | Decorative dividers and panel outlines |
| Amber | `#8B5C14` | Missing context, maintenance, and unreviewed items |
| Red | `#A33636` | Errors and potential concerns |
| Green | `#32624A` | Successful operations within their stated scope |

Use restrained borders, consistent corners, clear typography, and comfortable spacing. The interface uses locally bundled Lato fonts under the SIL Open Font License. Statuses have text as well as color.

The sidebar exposes Review, Documents, Legal library, Reports, and Settings. The document view presents original-file metadata and review status. Connected review pairs document text with findings; passage actions highlight the saved location and citation actions open complete provisions offline. Narrower windows should retain the review state while adapting panel placement.

Future reviews should allow the user to choose compliance domains within the shared Review workspace. Group findings by domain and show missing evidence and evaluated coverage explicitly. The library should support filtering by domain and issuer, with source freshness and rule coverage shown separately. Keep the shared navigation and navy-and-cream visual language as new domains are added.

File selection uses an egui dialog that follows the application theme. Filename rows act as single clickable controls; text inside a row should not intercept activation. Full paths remain optional and can be selected in document details.

## Review overview

The [overview](screenshots/complyph-overview.png) shows document, review and library counts, up to four recent documents and the latest saved review. The result counts belong to that historical review. **Open saved review** uses the same history checks as Reports. **Choose document** starts a new reading.

The [light Review preview](screenshots/complyph-review.png), [dark Review preview](screenshots/complyph-review-dark.png) and other images here are headless renders of the development UI with a synthetic Word fixture and offline legal sources. Display scaling, assistive technology and drag-and-drop still need checks on a Windows desktop.

The current library supports seven domain filters, metadata search, a bounded source reader, text search within a source, and original export. Source verification details are collapsible; applicability and OCR limits remain visible.

## Connected Review workspace

The top strip counts the automated outcomes in the saved review. It keeps human review, applicability, missing evidence and outside-scope results separate. Filtering the cards leaves these totals unchanged. There is no overall score. The document menu contains file selection, version comparison, return to overview and confirmed removal.

Findings open in priority order. Choose a card header to expand it, **View passage** for the first matched location, or **Evidence and scope** for all locations and recorded assumptions. The teal citation opens the preserved provision offline. **Review finding** opens the local follow-up editor. **Report actions** contains PDF export and JSON copy. Human follow-up never changes the original numeric outcome.

Only compatible reviews with a single unambiguous value and a numeric decision show a comparison. The reference label distinguishes minimums, maximums and exact rates or amounts.

The document header groups search and location navigation. For Word prose, numbered rows show up to four short adjacent paragraphs on each side within the same document part. The footer identifies the current location and its position in the results. Search, tables, text boxes, OCR and chunked readings retain focused navigation. On small windows, **Document text** and **Findings** become tabs. **View passage** switches to the text, and **Show selected passage** returns to the evidence after searching.

## Offline provision viewer

The library and provision viewer share a selectable text layout. Section labels use bold teal type and parenthesized clauses have a first-line indent. Amber marks the citation in a linked provision or the search matches in a library section. Formatting preserves the underlying source text and citation offsets.

![Supporting provision and highlighted quotation](screenshots/complyph-provision.png)

## PDF reports

Review and comparison exports use a shared print palette in both display modes. Each saved review starts with its automated outcome counts. Amber rules mark recorded document excerpts and teal rules mark supporting quotations. Reviewer notes and follow-up status stay separate. Section dividers, page numbers and snapshot labels help readers navigate long exports.
