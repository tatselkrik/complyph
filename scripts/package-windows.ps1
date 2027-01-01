param([string]$OutputDirectory = 'dist/windows')
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$output = [IO.Path]::GetFullPath((Join-Path $root $OutputDirectory))
$application = Join-Path $root 'target/release/complyph.exe'
$updater = Join-Path $root 'target/release/complyph-updater.exe'
$aiNetwork = Join-Path $root 'target/release/complyph-ai-network.exe'
$reader = Join-Path $root 'target/release/complyph-reader.exe'
if (!(Test-Path -LiteralPath $reader)) { throw 'Build the complete workspace so the isolated document reader is included.' }
if (!(Test-Path -LiteralPath $application)) { throw 'Build the Windows release with cargo first.' }
if (!(Test-Path -LiteralPath $updater)) { throw 'Build the complete workspace so the isolated updater is included.' }
if (!(Test-Path -LiteralPath $aiNetwork)) { throw 'Build the complete workspace so the isolated AI transport is included.' }
$makensis = 'C:\Program Files (x86)\NSIS\makensis.exe'
if (!(Test-Path -LiteralPath $makensis)) {
    $command = Get-Command makensis -ErrorAction SilentlyContinue
    if (!$command) { throw 'Install the free NSIS 3 packaging tools.' }
    $makensis = $command.Source
}
$version = '0.22.0'
$securityPath = Join-Path $root 'target/security/dependency-audit.json'
$security = Get-Content -LiteralPath $securityPath -Raw | ConvertFrom-Json
if ($security.profile -ne 'dependency-advisories-v2' -or $security.vulnerabilities.Count -ne 0 -or $security.direct_maintenance_warnings.Count -ne 0 -or $security.lock_sha256 -ne (Get-FileHash -LiteralPath (Join-Path $root 'Cargo.lock') -Algorithm SHA256).Hash.ToLowerInvariant()) { throw 'The dependency audit does not match this lockfile or contains a blocking advisory.' }
$nativePath = Join-Path $root 'target/security/native-audit.json'
python (Join-Path $root 'scripts/verify_native_report.py') --directory (Join-Path $root 'target/security')
if ($LASTEXITCODE -ne 0) { throw 'The native dependency assessment does not qualify this package.' }
$native = Get-Content -LiteralPath $nativePath -Raw | ConvertFrom-Json
$stage = Join-Path $root 'target/windows-package/ComplyPH'
if (Test-Path -LiteralPath $stage) { Remove-Item -LiteralPath $stage -Recurse -Force }
New-Item -ItemType Directory -Force -Path $output, $stage, (Join-Path $stage 'Samples') | Out-Null
Copy-Item -LiteralPath $application -Destination (Join-Path $stage 'ComplyPH.exe')
Copy-Item -LiteralPath $updater -Destination (Join-Path $stage 'complyph-updater.exe')
Copy-Item -LiteralPath $aiNetwork -Destination (Join-Path $stage 'complyph-ai-network.exe')
Copy-Item -LiteralPath $reader -Destination (Join-Path $stage 'complyph-reader.exe')
Copy-Item -LiteralPath (Join-Path $root 'assets/icon.ico') -Destination (Join-Path $stage 'ComplyPH.ico')
Copy-Item -LiteralPath (Join-Path $root 'LICENSE') -Destination (Join-Path $stage 'LICENSE.txt')
Copy-Item -LiteralPath (Join-Path $root 'SECURITY.md') -Destination (Join-Path $stage 'Security.md')
Copy-Item -LiteralPath (Join-Path $root 'docs/FILE_ACCESS.md') -Destination (Join-Path $stage 'FILE_ACCESS.md')
Copy-Item -LiteralPath $securityPath -Destination (Join-Path $stage 'Security-audit.json')
Copy-Item -LiteralPath $nativePath -Destination (Join-Path $stage 'Native-audit.json')
Copy-Item -LiteralPath (Join-Path $root 'target/security/native-components.spdx.json') -Destination (Join-Path $stage 'Native-components.spdx.json')
Copy-Item -LiteralPath (Join-Path $root 'packaging/native/inventory.json') -Destination (Join-Path $stage 'Native-inventory.json')
Copy-Item -LiteralPath (Join-Path $root 'packaging/native/reviews.json') -Destination (Join-Path $stage 'Native-reviews.json')
Copy-Item -LiteralPath (Join-Path $root 'docs/NATIVE_SECURITY.md') -Destination (Join-Path $stage 'Native-security.md')
Copy-Item -LiteralPath (Join-Path $root 'docs/DEPENDENCY_MAINTENANCE.md') -Destination (Join-Path $stage 'Dependency-maintenance.md')
Copy-Item -LiteralPath (Join-Path $root 'assets/fonts/OFL.txt') -Destination (Join-Path $stage 'Lato-OFL.txt')
Copy-Item -LiteralPath (Join-Path $root 'packaging/windows/THIRD_PARTY_NOTICES.txt') -Destination $stage
Copy-Item -LiteralPath (Join-Path $root 'packaging/windows/Read-me.txt') -Destination $stage
Get-ChildItem -LiteralPath (Join-Path $root 'examples') -File | ForEach-Object { Copy-Item -LiteralPath $_.FullName -Destination (Join-Path $stage 'Samples') }
$library = Get-Content -LiteralPath (Join-Path $root 'library/starter/manifest.json') -Raw | ConvertFrom-Json
Copy-Item -LiteralPath (Join-Path $root 'library/starter/manifest.json') -Destination (Join-Path $stage 'starter-manifest.json')
Copy-Item -LiteralPath (Join-Path $root 'library/README.md') -Destination (Join-Path $stage 'Library-notes.md')
Copy-Item -LiteralPath (Join-Path $root 'docs/LIBRARY_MAINTENANCE.md') -Destination (Join-Path $stage 'Library-maintenance.md')
Copy-Item -LiteralPath (Join-Path $root 'docs/REPORTS.md') -Destination (Join-Path $stage 'Reports-and-revisions.md')
Copy-Item -LiteralPath (Join-Path $root 'docs/READING_QUALITY.md') -Destination (Join-Path $stage 'Reading-quality.md')
Copy-Item -LiteralPath (Join-Path $root 'docs/DESKTOP_QUALITY.md') -Destination (Join-Path $stage 'Desktop-quality.md')
Copy-Item -LiteralPath (Join-Path $root 'docs/AI_REVIEW.md') -Destination (Join-Path $stage 'AI-review.md')
Copy-Item -LiteralPath (Join-Path $root 'docs/AI_VALIDATION.md') -Destination (Join-Path $stage 'AI-validation.md')
Copy-Item -LiteralPath (Join-Path $root 'docs/DOCUMENT_SANDBOX.md') -Destination (Join-Path $stage 'Document-sandbox.md')
Copy-Item -LiteralPath (Join-Path $root 'docs/ADVERSARIAL_INPUTS.md') -Destination $stage
Copy-Item -LiteralPath (Join-Path $root 'library/starter/manifest.json') -Destination (Join-Path $output 'starter-library-manifest.json')
$ocr = Join-Path $root 'target/ocr-runtime'
foreach ($required in @('pdfium.dll','tesseract.dll','eng.traineddata','runtime-manifest.json','licenses')) {
    if (!(Test-Path -LiteralPath (Join-Path $ocr $required))) { throw 'Run scripts/prepare-ocr-windows.ps1 before packaging.' }
}
Copy-Item -LiteralPath $ocr -Destination (Join-Path $stage 'OCR') -Recurse -Force
python (Join-Path $root 'scripts/windows_imports.py') $stage
if ($LASTEXITCODE -ne 0) { throw 'Verify the Windows executable imports before packaging.' }
# Exact uninstall list: preserve any user-added files, even inside the runtime folder.
$uninstallOcr = Join-Path $root 'target/ocr-uninstall.nsh'
$commands = @()
Get-ChildItem $ocr -File -Recurse | ForEach-Object {
    $relative = [IO.Path]::GetRelativePath($ocr,$_.FullName).Replace('/','\')
    $commands += 'Delete "$INSTDIR\OCR\' + $relative + '"'
}
Get-ChildItem $ocr -Directory -Recurse | Sort-Object { $_.FullName.Length } -Descending | ForEach-Object {
    $relative = [IO.Path]::GetRelativePath($ocr,$_.FullName).Replace('/','\')
    $commands += 'RMDir "$INSTDIR\OCR\' + $relative + '"'
}
$commands += 'RMDir "$INSTDIR\OCR"'
$commands | Set-Content -LiteralPath $uninstallOcr -Encoding utf8NoBOM
$installer = Join-Path $output "ComplyPH-Setup-$version.exe"
$notices = Join-Path $root 'packaging/windows/THIRD_PARTY_NOTICES.txt'
& $makensis '/V2' "/DAPP_EXE=$application" "/DUPDATER_EXE=$updater" "/DAI_NETWORK_EXE=$aiNetwork" "/DREADER_EXE=$reader" "/DOUTPUT_FILE=$installer" "/DNOTICES_FILE=$notices" "/DOCR_UNINSTALL=$uninstallOcr" (Join-Path $root 'packaging/windows/installer.nsi')
if ($LASTEXITCODE -ne 0) { throw 'Installer packaging failed.' }
$zip = Join-Path $output "ComplyPH-Windows-x64-$version.zip"
Compress-Archive -LiteralPath $stage -DestinationPath $zip -Force
$sourceCommit = (git -C $root rev-parse HEAD).Trim()
$compiled = [Security.Cryptography.IncrementalHash]::CreateHash([Security.Cryptography.HashAlgorithmName]::SHA256)
try {
    foreach ($path in @('crates/checks/src/lib.rs','crates/checks/src/initial.rs','crates/checks/src/initial_rules.json')) {
        $compiled.AppendData([IO.File]::ReadAllBytes((Join-Path $root $path)))
    }
    $compiledHash = [Convert]::ToHexString($compiled.GetHashAndReset()).ToLowerInvariant()
} finally { $compiled.Dispose() }
$manifest = [ordered]@{
    file_access_profile = 'file-access-loading-v1'; installed_file_access_profile = 'file-access-installed-v1'
    installed_file_access_negative_cases = 6; windows_default_dll_search = 'System32'; windows_held_runtime_copies = $true
    project = 'ComplyPH'; version = $version; milestone = 'Automatic flags and protected workspaces'
    adversarial_input_profile = 'document-input-regressions-v1'; duplicate_docx_parts_rejected = $true
    word_reading_profile = 'word-xml-3'; legacy_word_cache_revalidation = $true
    hostile_input_cases = 22; hostile_mutation_cases = 24; native_ocr_hostile_cases = 3
    post_readiness_fault_cases = 7; post_readiness_fault_platform = 'Linux protocol fixtures'
    installed_hostile_check_profile = 'hostile-document-installed-v1'
    reader_profile_coordination = 'per-user-global-mutex-v1'
    reader_profile_queue_cancellable = $true; reader_profile_cross_process_cases = 4
    native_grype_fingerprint_profile = $native.grype_fingerprint_profile
    dependency_maintenance_profile = 'direct-dependency-maintenance-v1'
    date_library = 'jiff-1.1.0'; report_font_library = 'skrifa-0.50.0'
    direct_maintenance_gate = $true; direct_maintenance_warnings = $security.direct_maintenance_warnings.Count
    native_advisory_gate = $true; native_audit_profile = $native.profile; native_components = $native.components
    native_inventory_sha256 = $native.inventory_sha256; native_sbom_sha256 = $native.sbom_sha256
    native_audit_sha256 = (Get-FileHash -LiteralPath $nativePath -Algorithm SHA256).Hash.ToLowerInvariant()
    native_reviews_sha256 = $native.reviews_sha256; native_reviewed_matches = $native.reviewed_matches.Count
    native_unresolved_matches = $native.vulnerabilities.Count; native_tesseract_version = '5.5.5'
    reader_isolation = $true; reader_isolation_profile = 'document-reader-isolation-v1'
    reader_windows_policy = 'ephemeral capability-free LPAC'; reader_ready_before_input = $true
    reader_standard_user_tested = $true; reader_standard_user_profile = 'standard-user-reader-v1'
    reader_private_desktop = $true; reader_launcher_closes_document_pipes = $true
    reader_isolation_modes = 2; reader_private_file_probes = 4; reader_original_paths_sent = $false
    security_profile = 'initial-security-hardening-v1'; url_dependency = '2.5.9'
    linked_private_directories_rejected = $true; dependency_advisory_gate = $true
    dependency_audit_lock_sha256 = $security.lock_sha256; dependency_audit_sha256 = (Get-FileHash -LiteralPath $securityPath -Algorithm SHA256).Hash.ToLowerInvariant()
    known_dependency_vulnerabilities = 0; dependency_maintenance_warnings = $security.maintenance_warnings.Count
    optional_ai_review = $false; ai_review_availability = 'future_preview'; ai_review_profile = 'complyph-ai-review-1'; ai_offline_default = $true
    ai_explicit_preview_send = $false; ai_local_redaction = $true; ai_local_audit_history = $true
    ai_plan_auth = 'disabled'; ai_api_key_fallback = $false
    ai_network_isolation = 'Windows AppContainer ComplyPH.AIReview'; ai_live_account_tested = $false
    ai_safety_profile = 'ai-safeguards-v1'; ai_safety_case_count = 24; synthetic_ai_fixture_count = 3
    ai_connected_layout_cases = 12; ai_history_layout_cases = 24; ai_safety_settings_cases = 12
    ai_legal_accuracy_evaluated = $false
    source_commit = $sourceCommit; target = 'x86_64-pc-windows-msvc'; signing = 'unsigned'
    desktop_quality = $true; desktop_quality_profile = 'initial-desktop-quality-v1'
    desktop_layout_cases = 12; desktop_scenarios_per_layout = 14; desktop_keyboard_cases = 5; desktop_recovery_cases = 3
    compact_review = $true; keyboard_navigation = $true; bounded_dialogs = $true
    interactive_windows_display_tested = $false; qualified_legal_review = $false
    document_text_reading = 'offline PDF and DOCX'; private_schema = 7
    document_version_history = $true; retained_document_readings = $true; document_version_comparison = $true; finding_comparison = $true
    comparison_pdf_export = $true; comparison_json_export = $true; comparison_engine = 'complyph-document-comparison-1'
    revision_workflow_cases = 6; synthetic_revision_fixture_count = 5
    reading_quality = $true; spatial_pdf_reading = $true; word_text_boxes = $true; ocr_rotation = $true; ocr_scan_enhancement = $true; ocr_layout_controls = $true; reading_warning_gates = $true; reading_provenance_export = $true
    quality_profile = 'initial-reading-quality-v1'; quality_workflow_cases = 6; synthetic_quality_fixture_count = 12; ocr_processing_profile = 'complyph-raster-1'
    local_ocr = $true; ocr_engine = 'complyph-ocr-2'; ocr_renderer = 'pdfium-8165'; ocr_language = 'eng'; synthetic_ocr_fixture_count = 3; ocr_max_pages = 20
    folder_monitoring = $true; folder_quiet_seconds = 10
    reviewer_tracking = $true; pdf_export = $true; pdf_engine = 'complyph-pdf-1'
    connected_review = $true; offline_exact_provisions = $true
    manual_legal_source_import = $true; public_schema = 5
    library_maintenance = $true; source_metadata_editing = $true; source_version_comparison = $true; reviewed_source_adoption = $true
    official_publication_discovery = $true; rule_revalidation_tracking = $true; linux_downloader_support = $true
    library_maintenance_workflow_cases = 6; synthetic_publication_fixture_count = 2; compiled_rule_profile_sha256 = $compiledHash
    source_update_checks = $true; downloader_isolation = 'Windows AppContainer InternetClient'; update_schedule = 'daily while desktop is open, approved URLs only'; source_change_review = $true
    synthetic_fixture_count = 7; reader_engine = 'complyph-text-2'
    legal_checking = '20 base and 30 topic-specific numeric checks across seven domains'; rule_engine = 'complyph-rules-1'; validated_check_count = 50; validated_domain_count = 7; initial_pack_id = 'initial-seven-domain-v1'; synthetic_initial_fixture_count = 5; rule_pack_sha256 = (Get-FileHash -LiteralPath (Join-Path $root 'crates/checks/src/initial_rules.json') -Algorithm SHA256).Hash.ToLowerInvariant(); synthetic_check_fixture_count = 3; synthetic_sil_fixture_count = 5; sil_eligibility_gates = $true; workspace_default = 'C:\ProgramData\ComplyPH'; automatic_downloads = 'approved public source URLs only'
    starter_source_count = $library.sources.Count; starter_domain_count = $library.domains.Count
    starter_bundle_id = $library.bundle_id; verification_scope = $library.verification_scope
    artifacts = @($installer, $zip) | ForEach-Object {
        [ordered]@{ name = (Split-Path $_ -Leaf); bytes = (Get-Item -LiteralPath $_).Length; sha256 = (Get-FileHash -LiteralPath $_ -Algorithm SHA256).Hash.ToLowerInvariant() }
    }
}
$manifest | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath (Join-Path $output 'release-manifest.json') -Encoding utf8
$checksums = @($installer, $zip, (Join-Path $output 'release-manifest.json'), (Join-Path $output 'starter-library-manifest.json')) | ForEach-Object {
    '{0}  {1}' -f (Get-FileHash -LiteralPath $_ -Algorithm SHA256).Hash.ToLowerInvariant(), (Split-Path $_ -Leaf)
}
$checksums | Set-Content -LiteralPath (Join-Path $output 'SHA256SUMS.txt') -Encoding ascii
Write-Output "Packaged ComplyPH $version from $sourceCommit"
