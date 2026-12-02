param([switch]$Ocr)
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true') { throw 'Disposable Windows CI only.' }
$traceRoot = Join-Path $env:RUNNER_TEMP 'complyph-reader-loader-trace'
New-Item -ItemType Directory -Force $traceRoot | Out-Null
$archive = Join-Path $traceRoot 'ProcessMonitor.zip'
Invoke-WebRequest 'https://download.sysinternals.com/files/ProcessMonitor.zip' -OutFile $archive
Expand-Archive -LiteralPath $archive -DestinationPath $traceRoot
$monitor = Join-Path $traceRoot 'Procmon64.exe'
$signature = Get-AuthenticodeSignature -LiteralPath $monitor
if ($signature.Status -ne 'Valid' -or $signature.SignerCertificate.Subject -notmatch 'CN=Microsoft Corporation') { throw 'Microsoft Process Monitor signature verification failed.' }
Write-Output ('Microsoft Process Monitor SHA256: ' + (Get-FileHash -LiteralPath $monitor -Algorithm SHA256).Hash)
cargo build -p complyph-reader --locked
if ($LASTEXITCODE -ne 0) { throw 'Reader preparation failed.' }
$pml = Join-Path $traceRoot 'startup.pml'
$csv = Join-Path $traceRoot 'startup.csv'
$etl = Join-Path $traceRoot 'activation.etl'
$activation = Join-Path $traceRoot 'activation.txt'
# Distinguish manifest activation from file mapping without changing any LPAC
# policy. This system diagnostic runs only on this disposable synthetic CI test.
& "$env:SystemRoot/System32/sxstrace.exe" Trace "-logfile:$etl" -nostop
if ($LASTEXITCODE -ne 0) { throw 'Synthetic activation tracing could not start.' }
$process = Start-Process -FilePath $monitor -ArgumentList '/AcceptEula','/Quiet','/Minimized','/BackingFile',$pml -PassThru
try {
    $idle = Start-Process -FilePath $monitor -ArgumentList '/WaitForIdle' -PassThru
    if (!$idle.WaitForExit(20000)) { throw 'Process Monitor was not ready for the synthetic trace.' }
    if ($Ocr) { cargo test -p complyph-reader --test isolation confined_ocr_uses_prepared_code_and_model_and_preserves_originals --locked }
    else { cargo test -p complyph-reader --test isolation canaries_are_denied --locked }
    $readerResult = $LASTEXITCODE
    Start-Sleep -Milliseconds 750
} finally {
    $stop = Start-Process -FilePath $monitor -ArgumentList '/Terminate' -Wait -PassThru
    & "$env:SystemRoot/System32/sxstrace.exe" StopTrace
    if (!$process.WaitForExit(15000)) { throw 'Process Monitor did not finish its synthetic trace.' }
}
& "$env:SystemRoot/System32/sxstrace.exe" Parse "-logfile:$etl" "-outfile:$activation"
if ($LASTEXITCODE -eq 0 -and (Test-Path -LiteralPath $activation)) {
    # Only records naming our generated public runtime; no unrelated captures.
    (Get-Content -LiteralPath $activation -Raw) -split '(?m)^={10,}\s*$' | Where-Object { $_ -match 'ComplyPH-Reader-[^\\]+\\runtime\\OCR\\' } | Select-Object -First 16 | ForEach-Object { $_ -split '\r?\n' | Select-Object -First 50 | Write-Output }
}
Remove-Item -LiteralPath $etl,$activation -Force -ErrorAction SilentlyContinue
$convert = Start-Process -FilePath $monitor -ArgumentList '/AcceptEula','/Quiet','/OpenLog',$pml,'/SaveAs',$csv -Wait -PassThru
Write-Output ('Trace conversion exit: ' + $convert.ExitCode + '; capture exists: ' + (Test-Path -LiteralPath $pml) + '; CSV exists: ' + (Test-Path -LiteralPath $csv))
if ($convert.ExitCode -ne 0 -or !(Test-Path -LiteralPath $csv)) { throw 'Startup trace conversion failed.' }
try {
    # Only this synthetic helper's operation/path/result metadata. No value data,
    # command lines, unrelated processes or raw capture are printed or uploaded.
    $all = @(Import-Csv -LiteralPath $csv)
    $events = @($all | Where-Object { $_.'Process Name' -eq 'complyph-reader.exe' })
    # Image mapping may execute in a system worker; include only our generated
    # public runtime DLL paths, never other processes' unrelated file activity.
    $all | Where-Object { $_.Path -match 'ComplyPH-Reader-[^\\]+\\runtime\\OCR\\.*\.dll$' } | Select-Object -Last 200 | ForEach-Object { Write-Output (($_ | Select-Object 'PID','Operation','Path','Result') | ConvertTo-Json -Compress) }
    $events | Group-Object 'PID' | ForEach-Object {
        Write-Output ('Synthetic reader process: ' + $_.Name)
        $_.Group | Where-Object { $_.Result -match 'ACCESS DENIED|PRIVILEGE|BAD' } | Select-Object -Last 70 | ForEach-Object { Write-Output (($_ | Select-Object 'PID','Operation','Path','Result') | ConvertTo-Json -Compress) }
        $_.Group | Select-Object -Last 50 | ForEach-Object { Write-Output (($_ | Select-Object 'PID','Operation','Path','Result') | ConvertTo-Json -Compress) }
    }
} finally {
    Remove-Item -LiteralPath $csv,$pml -Force
}
if ($Ocr -and $readerResult -ne 0) {
    # Paired public-binary experiment only: toggle the documented PE manifest
    # lookup bit in disposable copies. Never package these modified files or
    # treat this as a pass of the original runtime gate.
    $originalRuntime = $env:COMPLYPH_OCR_DIR
    $variant = Join-Path $traceRoot 'manifest-lookup-comparison'
    Copy-Item -LiteralPath $originalRuntime -Destination $variant -Recurse
    @'
import pathlib,struct,sys
root=pathlib.Path(sys.argv[1])
for path in root.glob('*.dll'):
    if path.name.lower()=='pdfium.dll': continue
    data=bytearray(path.read_bytes())
    pe=struct.unpack_from('<I',data,0x3c)[0]
    assert data[pe:pe+4]==b'PE\0\0'
    assert struct.unpack_from('<H',data,pe+4)[0]==0x8664
    assert struct.unpack_from('<H',data,pe+24)[0]==0x20b
    position=pe+24+70
    before=struct.unpack_from('<H',data,position)[0]
    struct.pack_into('<H',data,position,before|0x200)
    path.write_bytes(data)
    print('Synthetic manifest lookup comparison:',path.name,hex(before),hex(before|0x200))
'@ | python - $variant
    if ($LASTEXITCODE -ne 0) { throw 'Synthetic public-header comparison preparation failed.' }
    try {
        $env:COMPLYPH_OCR_DIR = $variant
        cargo test -p complyph-reader --test isolation confined_ocr_uses_prepared_code_and_model_and_preserves_originals --locked
        Write-Output ('Synthetic manifest lookup comparison exit: ' + $LASTEXITCODE)
    } finally {
        $env:COMPLYPH_OCR_DIR = $originalRuntime
        Remove-Item -LiteralPath $variant -Force -Recurse
    }
}
if ($readerResult -ne 0) { throw 'The original confined startup gate remains failed.' }
