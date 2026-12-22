# Build and package ComplyPH

Use the toolchain pinned in `rust-toolchain.toml`. Install [Git](https://git-scm.com/downloads) and [Rust](https://rustup.rs). On Windows, install the Microsoft Visual Studio Build Tools with **Desktop development with C++** and a Windows SDK, and use the MSVC Rust toolchain. Add native Windows Perl (such as Strawberry Perl) to PATH for the OpenSSL build bundled with SQLCipher. Linux development requires a C compiler, `pkg-config`, X11/Wayland development libraries and OpenGL support. SQLite and application fonts are bundled. The Windows OCR package also includes native PDFium/Tesseract libraries and English recognition data. Their licences accompany the runtime.

```sh
git clone https://github.com/tatselkrik/complyph.git
cd complyph
cargo build --workspace --locked
cargo run --locked
```

Prepare OCR dependencies for tests. On Windows run `scripts/prepare-ocr-windows.ps1`. On Linux install CMake, Ninja, `pkg-config` and the Leptonica development package, then run `bash scripts/prepare-ocr-linux.sh`. Both build the pinned Tesseract 5.5.5 source. Set `COMPLYPH_OCR_DIR` to the absolute `target/ocr-runtime` directory for debug builds/tests. Runtime resources are downloaded only during this explicit developer setup.

Build matching helpers before running the desktop tests. Run the project checks from the repository root.

```sh
cargo fmt --all --check
cargo build --locked -p complyph-reader -p complyph-updater -p complyph-ai-network
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo build --workspace --release --locked
```

The Windows interface is `target/release/complyph.exe`. Keep `complyph-reader.exe`, `complyph-updater.exe`, `complyph-ai-network.exe` and the OCR folder alongside it. Build the complete workspace. The full `ci.yml` workflow in a fork reproduces the installer and its installed Windows checks.

For local packaging, install the free NSIS 3 tools, Python 3.11+ and the MSVC x64 tools with DUMPBIN, and prepare OCR as above. Copy `native-audit.json` and `native-components.spdx.json` from the successful `complyph-security` artifact for the exact checkout into `target/security`. The native report must be less than 24 hours old. It can also be generated on Linux with the explicit public-metadata scanner setup below. Allow several GB for the database.

```sh
export GRYPE_DB_CACHE_DIR="$PWD/target/native-advisory-db"
bash scripts/prepare-native-audit.sh target/native-tools
python3 scripts/audit-native.py --grype target/native-tools/grype --output-directory target/security
```

Then generate the matching Rust dependency report and package on Windows.

```powershell
New-Item -ItemType Directory -Force target/security | Out-Null
python scripts/audit-dependencies.py --output target/security/dependency-audit.json
python scripts/verify_native_report.py --directory target/security
.\scripts\package-windows.ps1
```

Developers can use `--data-dir PATH` for isolated storage. The Windows CI workflow builds with MSVC, tests installation/upgrades and publishes verification evidence with release packages. See [verification](VERIFICATION.md) and [architecture](ARCHITECTURE.md).

| Component | Purpose |
| --- | --- |
| `crates/desktop` | Native interface, reader broker and connected review |
| `crates/reader` | Dedicated parser/OCR helper, readiness protocol and OS confinement |
| `crates/core` | Private workspace, text cache, reports and migrations |
| `crates/extract` | Memory-only PDF/DOCX parsing |
| `crates/reports` | Offline PDF layout, bundled-font embedding and new-file export |
| `crates/ocr` | Bounded local PDF rendering, recognition and confidence metadata |
| `crates/checks` | Deterministic rules and applicability gates |
| `crates/library` | Public source snapshots, provenance and integrity |
| `crates/paths` | Workspace discovery and permissions |
| `crates/updater` | Public-catalog coordinator and isolated source downloader |
| `crates/ai` | Local AI preview, redaction and saved connection handling |
| `crates/ai-network` | Separate AI transport with live submission disabled |
