# AI review · Future preview

This development build supports local previews only. Live sign-in, model refresh and sending are disabled. No new AI result will be generated. The twenty offline checks remain available.

1. Open a document and select **AI preview**.
2. Expand **Select passages and legal excerpts locally**, choose the text to inspect, then select **Prepare selected text and redact locally**.
3. Read the edited text and check for missed identifiers. Add extra names or identifiers one per line and apply redaction again if needed.
4. Open **AI review history** for a previously saved result. Ordinary document storage still applies. This preview does not create a private session.

Use **Settings → AI review · Future preview** to sign out of a previously saved connection. This removes local credentials and asks OpenAI to revoke the connection. No document is included.

## Earlier releases through 0.18.0

The following describes historical controls. The sign-in and submission steps are unavailable in this development build.

ComplyPH 0.16.0 adds an optional AI review action. Offline checking remains the default and needs no account or subscription. AI suggestions are separate from the twenty numeric checks and do not certify compliance.

To test your account without opening a document, choose **Settings → ChatGPT connection… → Continue with ChatGPT**. Leave ComplyPH open and finish in the browser. If the first code is rejected, choose **Retry sign-in** in that same window. This starts a new request using the registration held in memory. Closing the window discards the retry. Never share a browser return link.

## Review with ChatGPT

1. Read a local document and inspect its extracted text. An offline review supplies candidate legal excerpts from that report's exact preserved references.
2. Select **AI review… → Continue with ChatGPT**. Complete sign-in in the system browser, then return to ComplyPH. Signing in does not send a document.
3. Select a model from the connected account's model list. **Refresh models** deliberately contacts OpenAI. A signed-in identity without plan-use permission cannot send; **Enable plan usage** requests consent.
4. Expand **Select passages and legal excerpts locally**. Choose only relevant passages and complete supporting provisions, then **Prepare selected text and redact locally**. Nothing is selected automatically. Without supporting excerpts the AI lacks an established legal basis; it should ask questions rather than invent law.
5. Inspect and edit document passages, instructions and each legal excerpt. Add names or identifiers to the manual redaction list, one literal per line, and apply redaction again if needed. Pattern recognition handles labelled names/identifiers, email and Philippine mobile numbers; it cannot detect every sensitive detail or guarantee anonymity.
6. Inspect **Exact outgoing JSON body**, the account and the model. Confirm the approval checkbox and select **Send to OpenAI**. Editing an outgoing field, changing account or changing model invalidates approval. No import, folder event, sign-in or preview action sends document content.
7. Read the separate **AI review history**. Each entry retains its approved request, account label, model, source versions and completed response or failure. Completed suggestions require human review. Cancelling stops the connection but cannot recall text already received by OpenAI.

The API body contains only the chosen model, editable instructions, one user input containing approved passages/reference excerpts, and `store:false, stream:true`. The JSON display is formatted for reading; the sent serialization is compact with the same fields and values. A local SHA-256 fingerprint binds that serialization to the approved request. The bearer credential travels separately in the authorization header. No original PDF/DOCX, file path, filename, private reviewer notes, hidden full-document context, tools or conversation history is attached. Anything left in the editable outgoing fields is sent, including identifiers missed by redaction.

## ChatGPT plans, availability and costs

The app uses OpenAI's documented [open-source, locally hosted plan-usage integration](https://developers.openai.com/siwc/token-sharing-open-source). Eligible Go, **Plus**, Pro and Business accounts may use their ChatGPT plan, subject to current preview availability, workspace/account policy, model availability and shared plan/app limits. Plus does not provide general-purpose API credits. This integration does not use an API key, silently fall back to API billing, or post into an existing ChatGPT/Codex conversation.

The interface shows **Using ChatGPT plan**, available account models and **Manage plan usage**. Review limits and any optional credit settings at [ChatGPT usage settings](https://chatgpt.com/settings/usage). Allowances may be shared with other applications; an existing subscription is not unlimited or a guarantee that the current integration is enabled. Sign-in, eligibility and usage failures preserve the local draft. Retry only deliberately.

OpenAI receives approved text and connection/request metadata. Applicable OpenAI/account data policies and controls govern processing and retention. `store:false` is a request setting, not a guarantee of zero retention or anonymity. Check [OpenAI's privacy policy](https://openai.com/policies/privacy-policy/) and your account/workspace controls before sending sensitive material. ComplyPH has no hosted application backend and makes no claim to control OpenAI's handling of submitted information.

## Connections and privacy

OAuth uses a system-browser authorization-code flow, PKCE S256, fresh state/nonce and a bounded `127.0.0.1` callback. Tokens are exchanged with the issued registration ID, and RS256 OpenID signatures, issuer, audience, lifetime, nonce and returning account identity are validated. The callback listener starts before the browser opens. The stable host UUID is reused across restarts/sign-out. Multiple account/workspace registrations remain distinct, including when their email labels match.

Connections are stored outside the portable document workspace in the OS account's local `ComplyPH-Connections` directory. Windows encrypts connection records with current-user DPAPI and protects the directory's ACL. Linux source builds use owner-only directories/files; that file is not application-encrypted. Keep it private. File locks serialize token rotation; successful rotations are saved atomically. Sign-out clears local tokens and attempts remote revocation; a network failure explicitly reports that revocation was not confirmed. Registration IDs remain for returning sign-in. Uninstall preserves connection data; use **Sign out** first when desired.

AI submissions and results use private workspace schema 7; the public legal catalog remains schema 5. They contain approved private excerpts and must be protected like local reports. They do not contain bearer/refresh tokens. Removing a document removes its local AI history with its other retained readings/reviews. Exports, backups, SQLite remnants and information already sent to OpenAI are not erased by that action. Offline report exports retain their existing numeric-review scope; AI history is inspected separately.

## Network boundary and evidence

A separate `complyph-ai-network` executable has no private-store, legal-catalog or document-parser dependency. Its coordinator receives a bounded typed request through pipes. Only its confined child creates HTTP, with fixed official OpenAI endpoints, public-address DNS checks, HTTPS certificate validation, no redirects/proxy credentials, response bounds and deadlines. Windows uses a distinct **ComplyPH.AIReview** AppContainer; supported Linux uses Landlock/seccomp. Missing confinement fails closed. Source updates keep their separate public-GET protocol and **ComplyPH.SourceUpdates** profile; private text is never an updater input.

Streaming must reach `response.completed`. Partial output, late usage failures, interrupted streams and cancellation never become completed suggestions. No automatic retry occurs. Model lists are account-provided and preserve server ordering. Quotation checks compare document quotes with approved passages and legal quotes with both the submitted excerpt and exact retained original. Matched wording does not establish correct interpretation, completeness, effectivity or applicability. Unmatched/invented citations remain unverified. **Open exact offline legal excerpt** refuses unavailable/ambiguous preserved versions rather than substituting a current source. Nonconforming responses are retained as unverified plain text; no AI-produced commands, links or tools are executed.

Verification uses public synthetic signing keys, mock/synthetic streams, local audit fixtures, OS confinement canaries and headless desktop preview checks. It does not sign into a real account or submit real documents. Live Plus/plan access and physical Windows sign-in/display behavior require testing on an eligible user's installation. Independent legal/AI evaluation remains roadmap item 6; no GPT-equivalent reliability claim is made.

## Local safeguard checks and evaluation samples

Version 0.16.1 adds **Settings → Run local AI checks** and a copyable 24-case synthetic report. The check opens no documents or saved connection and makes no OpenAI request. Three fictional Word documents and independent review expectations support later explicit live testing. See [AI validation](AI_VALIDATION.md); passing the local profile does not demonstrate model accuracy or legal reliability.
