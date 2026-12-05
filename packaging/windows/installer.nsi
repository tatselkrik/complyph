Unicode True
!include "MUI2.nsh"
!include "LogicLib.nsh"

!ifndef APP_EXE
  !error "Pass /DAPP_EXE=path-to-complyph.exe"
!endif
!ifndef UPDATER_EXE
  !error "Pass /DUPDATER_EXE=path-to-complyph-updater.exe"
!endif
!ifndef AI_NETWORK_EXE
  !error "Pass /DAI_NETWORK_EXE=path-to-complyph-ai-network.exe"
!endif
!ifndef OUTPUT_FILE
  !define OUTPUT_FILE "ComplyPH-Setup-0.17.5.exe"
!endif
!ifndef NOTICES_FILE
  !error "Pass /DNOTICES_FILE=path-to-THIRD_PARTY_NOTICES.txt"
!endif

!ifndef OCR_UNINSTALL
  !error "Pass /DOCR_UNINSTALL=path-to-runtime-file-list"
!endif

Name "ComplyPH"
OutFile "${OUTPUT_FILE}"
InstallDir "$LOCALAPPDATA\Programs\ComplyPH"
InstallDirRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\ComplyPH" "InstallLocation"
Var LegacyInstallDir
RequestExecutionLevel user
SetCompressor /SOLID lzma
Icon "..\..\assets\icon.ico"
UninstallIcon "..\..\assets\icon.ico"
BrandingText "ComplyPH - Local document review"
VIProductVersion "0.17.5.0"
VIAddVersionKey /LANG=1033 "ProductName" "ComplyPH"
VIAddVersionKey /LANG=1033 "FileDescription" "ComplyPH local legal source installer"
VIAddVersionKey /LANG=1033 "FileVersion" "0.17.5"
VIAddVersionKey /LANG=1033 "LegalCopyright" "2026 ComplyPH contributors"

!define MUI_WELCOMEPAGE_TITLE "Welcome to ComplyPH"
!define MUI_WELCOMEPAGE_TEXT "Install ComplyPH for private document review.$\r$\n$\r$\nInspect document text beside findings, jump to highlighted passages, and open exact supporting provisions offline. Import local legal references with citation URLs, dates and verification notes. Add reviewer notes, track follow-up statuses, and export PDF reports locally. Includes offline OCR for up to 20 PDF pages and optional local folder intake. Twenty focused checks across seven compliance domains and 19 starter references. Windows workspace data uses ProgramData\ComplyPH; old data is copied safely and retained as backup. Approved official URLs can be checked daily while the app is open. Changed downloads are preserved for review. Optional AI review uses an eligible ChatGPT plan after browser sign-in. Only explicitly approved preview text is sent to OpenAI."
!define MUI_FINISHPAGE_RUN "$INSTDIR\ComplyPH.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Open ComplyPH"
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

Function .onInit
  ReadRegStr $LegacyInstallDir HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\LaborLensPH" "InstallLocation"
  StrCmp $LegacyInstallDir "" done
  IfFileExists "$LegacyInstallDir\LaborLensPH.exe" 0 done
  StrCpy $INSTDIR $LegacyInstallDir
  FindWindow $0 "" "LaborLens PH"
  StrCmp $0 0 done
  IfSilent 0 +2
  Abort
  MessageBox MB_OK "Close the earlier app before upgrading to ComplyPH."
  Abort
  done:
FunctionEnd

Section "ComplyPH" SEC_APP
  SetShellVarContext current
  SetOutPath "$INSTDIR"
  StrCmp $INSTDIR $LegacyInstallDir 0 not_legacy_upgrade
  ClearErrors
  Delete "$INSTDIR\LaborLensPH.exe"
  IfErrors 0 +2
  Abort "Close the earlier app and run the installer again."
  Delete "$INSTDIR\LaborLensPH.ico"
  Delete "$SMPROGRAMS\LaborLens PH.lnk"
  Delete "$DESKTOP\LaborLens PH.lnk"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\LaborLensPH"
  not_legacy_upgrade:
  File /oname=ComplyPH.exe "${APP_EXE}"
  File /oname=complyph-updater.exe "${UPDATER_EXE}"
  File /oname=complyph-ai-network.exe "${AI_NETWORK_EXE}"
  File /oname=complyph-reader.exe "${READER_EXE}"
  File /oname=ComplyPH.ico "..\..\assets\icon.ico"
  File /oname=LICENSE.txt "..\..\LICENSE"
  File /oname=Security.md "..\..\SECURITY.md"
  File /oname=FILE_ACCESS.md "..\..\docs\FILE_ACCESS.md"
  File /oname=Security-audit.json "..\..\target\security\dependency-audit.json"
  File /oname=Native-audit.json "..\..\target\security\native-audit.json"
  File /oname=Native-components.spdx.json "..\..\target\security\native-components.spdx.json"
  File /oname=Native-inventory.json "..\native\inventory.json"
  File /oname=Native-reviews.json "..\native\reviews.json"
  File /oname=Native-security.md "..\..\docs\NATIVE_SECURITY.md"
  File /oname=Dependency-maintenance.md "..\..\docs\DEPENDENCY_MAINTENANCE.md"
  File /oname=Lato-OFL.txt "..\..\assets\fonts\OFL.txt"
  File /oname=THIRD_PARTY_NOTICES.txt "${NOTICES_FILE}"
  File /oname=Read-me.txt "..\..\packaging\windows\Read-me.txt"
  File /oname=starter-manifest.json "..\..\library\starter\manifest.json"
  File /oname=Library-notes.md "..\..\library\README.md"
  File /oname=Library-maintenance.md "..\..\docs\LIBRARY_MAINTENANCE.md"
  File /oname=Reports-and-revisions.md "..\..\docs\REPORTS.md"
  File /oname=Reading-quality.md "..\..\docs\READING_QUALITY.md"
  File /oname=Desktop-quality.md "..\..\docs\DESKTOP_QUALITY.md"
  File /oname=AI-review.md "..\..\docs\AI_REVIEW.md"
  File /oname=AI-validation.md "..\..\docs\AI_VALIDATION.md"
  File /oname=Document-sandbox.md "..\..\docs\DOCUMENT_SANDBOX.md"
  File /oname=ADVERSARIAL_INPUTS.md "..\..\docs\ADVERSARIAL_INPUTS.md"
  SetOutPath "$INSTDIR\OCR"
  File /r "..\..\target\ocr-runtime\*"
  SetOutPath "$INSTDIR\Samples"
  File "..\..\examples\*"
  SetOutPath "$INSTDIR"
  CreateShortCut "$SMPROGRAMS\ComplyPH.lnk" "$INSTDIR\ComplyPH.exe" "" "$INSTDIR\ComplyPH.ico"
  CreateShortCut "$DESKTOP\ComplyPH.lnk" "$INSTDIR\ComplyPH.exe" "" "$INSTDIR\ComplyPH.ico"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\ComplyPH" "DisplayName" "ComplyPH"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\ComplyPH" "DisplayVersion" "0.17.5"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\ComplyPH" "Publisher" "ComplyPH contributors"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\ComplyPH" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\ComplyPH" "DisplayIcon" "$INSTDIR\ComplyPH.ico"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\ComplyPH" "UninstallString" '$\"$INSTDIR\Uninstall.exe$\"'
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\ComplyPH" "NoModify" 1
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\ComplyPH" "NoRepair" 1
SectionEnd

Section "Uninstall"
  SetShellVarContext current
  Delete "$SMPROGRAMS\ComplyPH.lnk"
  Delete "$DESKTOP\ComplyPH.lnk"
  Delete "$INSTDIR\ComplyPH.exe"
  Delete "$INSTDIR\complyph-updater.exe"
  Delete "$INSTDIR\complyph-ai-network.exe"
  Delete "$INSTDIR\complyph-reader.exe"
  Delete "$INSTDIR\ComplyPH.ico"
  Delete "$INSTDIR\LICENSE.txt"
  Delete "$INSTDIR\Security.md"
  Delete "$INSTDIR\FILE_ACCESS.md"
  Delete "$INSTDIR\Security-audit.json"
  Delete "$INSTDIR\Native-audit.json"
  Delete "$INSTDIR\Native-components.spdx.json"
  Delete "$INSTDIR\Native-inventory.json"
  Delete "$INSTDIR\Native-reviews.json"
  Delete "$INSTDIR\Native-security.md"
  Delete "$INSTDIR\Dependency-maintenance.md"
  Delete "$INSTDIR\Lato-OFL.txt"
  Delete "$INSTDIR\THIRD_PARTY_NOTICES.txt"
  Delete "$INSTDIR\Read-me.txt"
  Delete "$INSTDIR\starter-manifest.json"
  Delete "$INSTDIR\Library-notes.md"
  Delete "$INSTDIR\Library-maintenance.md"
  Delete "$INSTDIR\Reports-and-revisions.md"
  Delete "$INSTDIR\Reading-quality.md"
  Delete "$INSTDIR\Desktop-quality.md"
  Delete "$INSTDIR\AI-review.md"
  Delete "$INSTDIR\AI-validation.md"
  Delete "$INSTDIR\Document-sandbox.md"
  Delete "$INSTDIR\ADVERSARIAL_INPUTS.md"
  Delete "$INSTDIR\Samples\Synthetic AI review baseline.docx"
  Delete "$INSTDIR\Samples\Synthetic AI review issues.docx"
  Delete "$INSTDIR\Samples\Synthetic AI review ambiguous.docx"
  Delete "$INSTDIR\Samples\expected-ai-review.json"
  Delete "$INSTDIR\Samples\Synthetic sample.pdf"
  Delete "$INSTDIR\Samples\Synthetic sample.docx"
  Delete "$INSTDIR\Samples\Synthetic employment.pdf"
  Delete "$INSTDIR\Samples\Synthetic workplace policy.docx"
  Delete "$INSTDIR\Samples\Synthetic scan.pdf"
  Delete "$INSTDIR\Samples\Synthetic mixed pages.pdf"
  Delete "$INSTDIR\Samples\Synthetic protected.pdf"
  Delete "$INSTDIR\Samples\Synthetic damaged.pdf"
  Delete "$INSTDIR\Samples\Synthetic damaged.docx"
  Delete "$INSTDIR\Samples\Synthetic labour baseline.pdf"
  Delete "$INSTDIR\Samples\Synthetic labour issues.docx"
  Delete "$INSTDIR\Samples\Synthetic labour ambiguous.docx"
  Delete "$INSTDIR\Samples\Synthetic OCR policy.pdf"
  Delete "$INSTDIR\Samples\Synthetic SIL baseline.pdf"
  Delete "$INSTDIR\Samples\Synthetic SIL issues.docx"
  Delete "$INSTDIR\Samples\Synthetic SIL ambiguous.docx"
  Delete "$INSTDIR\Samples\Synthetic SIL excluded.docx"
  Delete "$INSTDIR\Samples\Synthetic SIL unknown service.docx"
  Delete "$INSTDIR\Samples\Synthetic seven-domain baseline.docx"
  Delete "$INSTDIR\Samples\Synthetic seven-domain baseline.pdf"
  Delete "$INSTDIR\Samples\Synthetic seven-domain issues.docx"
  Delete "$INSTDIR\Samples\Synthetic seven-domain ambiguous.docx"
  Delete "$INSTDIR\Samples\Synthetic Pag-IBIG low-income.docx"
  Delete "$INSTDIR\Samples\Synthetic publication listing.html"
  Delete "$INSTDIR\Samples\Synthetic updated publication listing.html"
  Delete "$INSTDIR\Samples\Synthetic revision original.docx"
  Delete "$INSTDIR\Samples\Synthetic revision corrected.docx"
  Delete "$INSTDIR\Samples\Synthetic revision missing term.docx"
  Delete "$INSTDIR\Samples\Synthetic revision original.pdf"
  Delete "$INSTDIR\Samples\Synthetic revision corrected.pdf"
  Delete "$INSTDIR\Samples\expected-revisions.json"
  Delete "$INSTDIR\Samples\Synthetic positioned columns.pdf"
  Delete "$INSTDIR\Samples\Synthetic positioned table.pdf"
  Delete "$INSTDIR\Samples\Synthetic mapped font.pdf"
  Delete "$INSTDIR\Samples\Synthetic mixed image text.pdf"
  Delete "$INSTDIR\Samples\Synthetic Word text boxes.docx"
  Delete "$INSTDIR\Samples\Synthetic Word embedded content.docx"
  Delete "$INSTDIR\Samples\Synthetic sideways scan.pdf"
  Delete "$INSTDIR\Samples\Synthetic faint skew scan.pdf"
  Delete "$INSTDIR\Samples\Synthetic scanned table.pdf"
  Delete "$INSTDIR\Samples\Synthetic unsupported font.pdf"
  Delete "$INSTDIR\Samples\Synthetic irregular columns.pdf"
  Delete "$INSTDIR\Samples\Synthetic blank OCR page.pdf"
  Delete "$INSTDIR\Samples\expected-reading-quality.json"
  Delete "$INSTDIR\Samples\expected-initial.json"
  Delete "$INSTDIR\Samples\expected-sil.json"
  Delete "$INSTDIR\Samples\expected-ocr.json"
  Delete "$INSTDIR\Samples\expected-checks.json"
  Delete "$INSTDIR\Samples\expected-results.json"
  Delete "$INSTDIR\Samples\synthetic-source.json"
  Delete "$INSTDIR\Samples\README.md"
  RMDir "$INSTDIR\Samples"
  !include "${OCR_UNINSTALL}"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\ComplyPH"
  ; Deliberately preserve local workspace data and every original document.
SectionEnd
