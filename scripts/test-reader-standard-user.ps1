param([Parameter(Mandatory)][string]$Reader, [Parameter(Mandatory)][string]$Output)
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true') { throw 'Disposable Windows CI only.' }
Add-Type -TypeDefinition @'
using System;
using System.Text;
using System.Runtime.InteropServices;
using System.ComponentModel;
public static class ComplyPHStandardUser {
 [StructLayout(LayoutKind.Sequential)] struct SA { public IntPtr Sid; public uint Attributes; }
 [StructLayout(LayoutKind.Sequential, CharSet=CharSet.Unicode)] struct SI { public uint cb; public string reserved, desktop, title; public uint x,y,xSize,ySize,xCount,yCount,fill,flags; public ushort show,reserved2; public IntPtr reservedBytes,input,output,error; }
 [StructLayout(LayoutKind.Sequential)] struct PI { public IntPtr process,thread; public uint pid,tid; }
 [DllImport("kernel32.dll")] static extern IntPtr GetCurrentProcess();
 [DllImport("kernel32.dll",SetLastError=true)] static extern bool CloseHandle(IntPtr h);
 [DllImport("kernel32.dll")] static extern IntPtr LocalFree(IntPtr h);
 [DllImport("kernel32.dll",SetLastError=true)] static extern uint WaitForSingleObject(IntPtr h,uint timeout);
 [DllImport("kernel32.dll",SetLastError=true)] static extern bool GetExitCodeProcess(IntPtr h,out uint code);
 [DllImport("advapi32.dll",SetLastError=true)] static extern bool OpenProcessToken(IntPtr p,uint access,out IntPtr token);
 [DllImport("advapi32.dll",CharSet=CharSet.Unicode,SetLastError=true)] static extern bool ConvertStringSidToSidW(string s,out IntPtr sid);
 [DllImport("advapi32.dll",CharSet=CharSet.Unicode,SetLastError=true)] static extern bool ConvertStringSecurityDescriptorToSecurityDescriptorW(string text,uint revision,out IntPtr descriptor,out uint size);
 [DllImport("advapi32.dll",SetLastError=true)] static extern bool GetSecurityDescriptorDacl(IntPtr descriptor,out bool present,out IntPtr dacl,out bool defaulted);
 [DllImport("advapi32.dll")] static extern uint GetLengthSid(IntPtr sid);
 [DllImport("advapi32.dll",SetLastError=true)] static extern bool CopySid(uint n,IntPtr target,IntPtr source);
 [DllImport("advapi32.dll",SetLastError=true)] static extern bool CreateRestrictedToken(IntPtr token,uint flags,uint disabled,[In]SA[] groups,uint privileges,IntPtr privilegeList,uint restricted,IntPtr restrictions,out IntPtr result);
 [DllImport("advapi32.dll",SetLastError=true)] static extern bool SetTokenInformation(IntPtr token,int kind,IntPtr data,uint length);
 [DllImport("advapi32.dll",CharSet=CharSet.Unicode,SetLastError=true)] static extern bool CreateProcessAsUserW(IntPtr token,string app,StringBuilder command,IntPtr psec,IntPtr tsec,bool inherit,uint flags,IntPtr environment,string directory,ref SI startup,out PI process);
 static void Check(bool ok) { if(!ok) throw new Win32Exception(Marshal.GetLastWin32Error()); }
 public static int Run(string app,string encoded,string directory,string environment,string userSid) {
  IntPtr source=IntPtr.Zero,token=IntPtr.Zero,admin=IntPtr.Zero,medium=IntPtr.Zero,label=IntPtr.Zero,env=IntPtr.Zero,user=IntPtr.Zero,descriptor=IntPtr.Zero,defaultInfo=IntPtr.Zero;
  PI process=new PI();
  try {
   Check(OpenProcessToken(GetCurrentProcess(),0x008B,out source));
   Check(ConvertStringSidToSidW("S-1-5-32-544",out admin));
   Check(CreateRestrictedToken(source,1,1,new SA[]{new SA{Sid=admin,Attributes=0}},0,IntPtr.Zero,0,IntPtr.Zero,out token));
   // Standard-user object ownership/default DACL; inherited administrator-only
   // defaults would make this artificial restricted token fail before the test.
   Check(ConvertStringSidToSidW(userSid,out user));
   defaultInfo=Marshal.AllocHGlobal(IntPtr.Size);
   Marshal.WriteIntPtr(defaultInfo,user);
   Check(SetTokenInformation(token,4,defaultInfo,(uint)IntPtr.Size));
   uint descriptorSize;bool present,defaulted;IntPtr dacl;
   Check(ConvertStringSecurityDescriptorToSecurityDescriptorW("D:(A;;GA;;;SY)(A;;GA;;;"+userSid+")",1,out descriptor,out descriptorSize));
   Check(GetSecurityDescriptorDacl(descriptor,out present,out dacl,out defaulted));
   if(!present || dacl==IntPtr.Zero) throw new Exception("Missing standard-user token DACL.");
   Marshal.WriteIntPtr(defaultInfo,dacl);
   Check(SetTokenInformation(token,6,defaultInfo,(uint)IntPtr.Size));
   Check(ConvertStringSidToSidW("S-1-16-8192",out medium));
   uint length=(uint)Marshal.SizeOf<SA>()+GetLengthSid(medium);
   label=Marshal.AllocHGlobal((int)length);
   IntPtr sid=IntPtr.Add(label,Marshal.SizeOf<SA>());
   Check(CopySid(GetLengthSid(medium),sid,medium));
   Marshal.StructureToPtr(new SA{Sid=sid,Attributes=0x20},label,false);
   Check(SetTokenInformation(token,25,label,length));
   env=Marshal.StringToHGlobalUni(environment);
   SI startup=new SI{cb=(uint)Marshal.SizeOf<SI>()};
   Check(CreateProcessAsUserW(token,app,new StringBuilder("\""+app+"\" -NoLogo -NoProfile -NonInteractive -EncodedCommand "+encoded),IntPtr.Zero,IntPtr.Zero,false,0x08000400,env,directory,ref startup,out process));
   if(WaitForSingleObject(process.process,120000)!=0) { System.Diagnostics.Process.GetProcessById((int)process.pid).Kill(true); throw new Exception("Standard-user reader deadline exceeded."); }
   uint code; Check(GetExitCodeProcess(process.process,out code));return (int)code;
  } finally {
   if(process.thread!=IntPtr.Zero)CloseHandle(process.thread);
   if(process.process!=IntPtr.Zero)CloseHandle(process.process);
   if(source!=IntPtr.Zero)CloseHandle(source);if(token!=IntPtr.Zero)CloseHandle(token);
   if(admin!=IntPtr.Zero)LocalFree(admin);if(medium!=IntPtr.Zero)LocalFree(medium);
   if(label!=IntPtr.Zero)Marshal.FreeHGlobal(label);if(env!=IntPtr.Zero)Marshal.FreeHGlobal(env);
   if(user!=IntPtr.Zero)LocalFree(user);if(descriptor!=IntPtr.Zero)LocalFree(descriptor);
   if(defaultInfo!=IntPtr.Zero)Marshal.FreeHGlobal(defaultInfo);
  }
 }
}
'@
$reader = [IO.Path]::GetFullPath($Reader)
$root = Join-Path $env:PUBLIC ('ComplyPH-Standard-CI-' + [Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $root | Out-Null
try {
    $acl = [Security.AccessControl.DirectorySecurity]::new()
    $acl.SetAccessRuleProtection($true,$false)
    foreach ($sid in @([Security.Principal.WindowsIdentity]::GetCurrent().User.Value,'S-1-5-18','S-1-5-32-544')) {
        $acl.AddAccessRule([Security.AccessControl.FileSystemAccessRule]::new([Security.Principal.SecurityIdentifier]::new($sid),'FullControl','ContainerInherit,ObjectInherit','None','Allow'))
    }
    Set-Acl -LiteralPath $root -AclObject $acl
    $helper = Join-Path $root 'complyph-reader.exe'
    Copy-Item -LiteralPath $reader -Destination $helper
    if ((Get-FileHash $reader).Hash -ne (Get-FileHash $helper).Hash) { throw 'Synthetic standard-user helper copy mismatch.' }
    $result = Join-Path $root 'result.json'
    $escapedRoot = $root.Replace("'","''"); $escapedHelper = $helper.Replace("'","''"); $escapedResult = $result.Replace("'","''")
    $code = @"
`$ErrorActionPreference='Stop'
try {
 `$principal=[Security.Principal.WindowsPrincipal]::new([Security.Principal.WindowsIdentity]::GetCurrent())
 if (`$principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) { throw 'The test process still has administrator rights.' }
 `$env:TEMP=Join-Path '$escapedRoot' 'Temp'; `$env:TMP=`$env:TEMP
 New-Item -ItemType Directory -Path `$env:TEMP | Out-Null
 `$files=1..4 | ForEach-Object { `$path=Join-Path '$escapedRoot' ('Synthetic-'+`$_+'.fixture'); [IO.File]::WriteAllText(`$path,'SYNTHETIC STANDARD USER CANARY'); `$path }
 `$arguments=@('--self-test-isolation'); foreach(`$file in `$files){ `$arguments+=@('--probe-file',`$file) }
 `$info=[Diagnostics.ProcessStartInfo]::new()
 `$info.FileName='$escapedHelper'; `$info.UseShellExecute=`$false
 `$info.RedirectStandardOutput=`$true; `$info.RedirectStandardError=`$true
 `$info.CreateNoWindow=`$true
 foreach(`$argument in `$arguments){ `$info.ArgumentList.Add(`$argument) }
 `$child=[Diagnostics.Process]::Start(`$info)
 `$stdout=`$child.StandardOutput.ReadToEnd(); `$stderr=`$child.StandardError.ReadToEnd()
 if(!`$child.WaitForExit(45000)){ `$child.Kill(`$true); throw 'Standard-user helper deadline exceeded.' }
 if(`$child.ExitCode -ne 0){ throw ('Confined standard-user helper failed: '+`$stderr+' '+`$stdout) }
 `$proof=`$stdout|ConvertFrom-Json
 @{ profile='standard-user-reader-v1'; version='0.17.2'; synthetic_only=`$true; administrator=`$false; medium_token=`$true; evidence=`$proof }|ConvertTo-Json -Depth 8|Set-Content -LiteralPath '$escapedResult' -Encoding utf8NoBOM
 exit 0
} catch { [IO.File]::WriteAllText('$escapedResult',`$_.Exception.Message); exit 2 }
"@
    $encoded = [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($code))
    $environment = @('APPDATA','LOCALAPPDATA','SystemRoot','USERPROFILE','WINDIR') | Sort-Object | ForEach-Object { if ([Environment]::GetEnvironmentVariable($_)) { $_ + '=' + [Environment]::GetEnvironmentVariable($_) } }
    $environment = ($environment -join [char]0) + [char]0 + [char]0
    $exit = [ComplyPHStandardUser]::Run((Join-Path $PSHOME 'pwsh.exe'),$encoded,$root,$environment,[Security.Principal.WindowsIdentity]::GetCurrent().User.Value)
    if ($exit -ne 0) { if (Test-Path $result) { Write-Output (Get-Content $result -Raw) }; throw ('Standard-user reader test failed with exit status 0x{0:X8}.' -f $exit) }
    $proof = Get-Content -LiteralPath $result -Raw | ConvertFrom-Json
    if ($proof.profile -ne 'standard-user-reader-v1' -or $proof.administrator -ne $false -or $proof.evidence.all_files_denied -ne $true -or $proof.evidence.files_tested -ne 4) { throw 'Invalid standard-user reader evidence.' }
    New-Item -ItemType Directory -Force -Path (Split-Path -Parent ([IO.Path]::GetFullPath($Output))) | Out-Null
    $proof | Add-Member -NotePropertyName source_commit -NotePropertyValue ((git rev-parse HEAD).Trim())
    $proof | Add-Member -NotePropertyName helper_sha256 -NotePropertyValue ((Get-FileHash -LiteralPath $reader -Algorithm SHA256).Hash.ToLowerInvariant())
    $proof | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath $Output -Encoding utf8NoBOM
    Write-Output 'Standard-user reader denial checks passed with medium integrity and no administrator rights.'
} finally {
    for ($attempt=0; $attempt -lt 20 -and (Test-Path -LiteralPath $root); $attempt++) {
        try { Remove-Item -LiteralPath $root -Recurse -Force -ErrorAction Stop } catch { Start-Sleep -Milliseconds 150 }
    }
    if (Test-Path -LiteralPath $root) { Write-Warning 'The disposable synthetic test folder remained locked; the runner will discard it.' }
}
