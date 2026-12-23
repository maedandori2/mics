# Native verification only. Do not run on a production Agent installation.
param([ValidateSet("self-hosted","hosted")][string]$RunnerMode="self-hosted",[switch]$ReleaseMode)
$ErrorActionPreference='Stop'
$toolchain='nightly-2026-12-22'
$root=(Resolve-Path (Join-Path $PSScriptRoot '..')).Path
Set-Location $root
function Check-Exit($message){if($LASTEXITCODE -ne 0){throw $message}}
# Defense in depth: provisioning may occur only on the explicitly selected disposable hosted VM.
if($env:GITHUB_ACTIONS -ne 'true' -or $env:GITHUB_EVENT_NAME -ne 'workflow_dispatch' -or
   $env:GITHUB_REPOSITORY -ne 'maedandori2/mics' -or $env:GITHUB_ACTOR -ne 'maedandori2' -or
   $env:GITHUB_TRIGGERING_ACTOR -ne 'maedandori2'){throw 'Manual trusted dispatch only'}
if($ReleaseMode){
  if($RunnerMode -ne 'hosted' -or $env:GITHUB_REF -ne 'refs/heads/main' -or
     $env:GITHUB_WORKFLOW_REF -ne 'maedandori2/mics/.github/workflows/release-native.yml@refs/heads/main' -or
     $env:MICS_RELEASE_SHA -notmatch '^[a-f0-9]{40}$' -or $env:GITHUB_SHA -cne $env:MICS_RELEASE_SHA){throw 'Release build requires official hosted main workflow and exact approved SHA'}
  $checkedOut=(git rev-parse HEAD).Trim(); Check-Exit 'Cannot determine release checkout'
  if($checkedOut -cne $env:MICS_RELEASE_SHA){throw 'Release checkout SHA mismatch'}
}elseif($env:GITHUB_REF -ne 'refs/heads/feat/native-win7-persistent'){throw 'Verify requires the trusted development branch'}
if($RunnerMode -ne $env:MICS_RUNNER_MODE -or $env:RUNNER_OS -ne 'Windows' -or $env:RUNNER_ARCH -ne 'X64'){
  throw 'Runner mode or architecture mismatch'
}
if($RunnerMode -eq 'hosted'){
  if($env:RUNNER_ENVIRONMENT -ne 'github-hosted'){throw 'Hosted mode requires a GitHub-hosted VM'}
}else{
  if($env:RUNNER_ENVIRONMENT -ne 'self-hosted' -or $env:RUNNER_NAME -ine 'HONSYA172'){throw 'Self-hosted mode requires HONSYA172'}
}
if(!(Test-Path Cargo.lock)){throw 'Committed Cargo.lock required'}
if(!(Get-Command rustup.exe -ErrorAction SilentlyContinue)){
  $cargoBin=if($env:CARGO_HOME){Join-Path $env:CARGO_HOME 'bin'}else{Join-Path $env:USERPROFILE '.cargo\bin'}
  if(!(Test-Path (Join-Path $cargoBin 'rustup.exe'))){throw 'Provision the pinned Rust toolchain for the runner service; no signing runner fallback'}
  $env:PATH="$cargoBin;$env:PATH"
}
if($RunnerMode -eq 'hosted'){
  rustup toolchain install $toolchain --profile minimal --component rust-src
  Check-Exit 'Hosted pinned Rust/rust-src installation failed'
}
rustup run $toolchain rustc --version; Check-Exit 'Pinned Rust toolchain missing'
$sysroot=rustup run $toolchain rustc --print sysroot; Check-Exit 'Cannot identify pinned Rust sysroot'
if(!(Test-Path (Join-Path $sysroot 'lib/rustlib/src/rust/library/std/Cargo.toml'))){throw 'Install rust-src for the pinned nightly before Verify'}
$targetList=rustup run $toolchain rustc --print target-list
Check-Exit 'Cannot read Rust target list'
foreach ($triple in @('i686-win7-windows-msvc','x86_64-win7-windows-msvc')){if($targetList -notcontains $triple){throw "Win7 target missing: $triple"}}
$vswhere=Join-Path ([Environment]::GetEnvironmentVariable('ProgramFiles(x86)')) 'Microsoft Visual Studio\Installer\vswhere.exe'
if(!(Test-Path $vswhere)){throw 'Visual Studio Build Tools not found'}
$vs=& $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
if($LASTEXITCODE -ne 0 -or !$vs){throw 'MSVC x86/x64 toolchains not found'}
# Rust and cc select the installed MSVC linker and C compiler by target.
# Resolve dumpbin explicitly; don't rely on fragile cmd/PowerShell quoting or
# mutate the service's PATH globally.
$msvc=Get-ChildItem (Join-Path $vs 'VC\Tools\MSVC') -Directory |
  Sort-Object { [version]$_.Name } -Descending | Select-Object -First 1
if(!$msvc){throw 'Installed MSVC tools directory missing'}
$dumpbin=Join-Path $msvc.FullName 'bin\Hostx64\x64\dumpbin.exe'
foreach($tool in @($dumpbin,(Join-Path $msvc.FullName 'bin\Hostx64\x86\cl.exe'),(Join-Path $msvc.FullName 'bin\Hostx64\x64\cl.exe'))){
  if(!(Test-Path $tool)){throw 'Both x86 and x64 MSVC tools are required'}
}
$kitsRoot=Join-Path ([Environment]::GetEnvironmentVariable('ProgramFiles(x86)')) 'Windows Kits\10'
$kitVersions=Get-ChildItem (Join-Path $kitsRoot 'Lib') -Directory -ErrorAction SilentlyContinue
$kit=$kitVersions | Where-Object {
  $lib=$_.FullName
  $include=Join-Path $kitsRoot ('Include\'+$_.Name)
  (Test-Path (Join-Path $lib 'um\x86\kernel32.lib')) -and
  (Test-Path (Join-Path $lib 'um\x64\kernel32.lib')) -and
  (Test-Path (Join-Path $lib 'ucrt\x86\libucrt.lib')) -and
  (Test-Path (Join-Path $lib 'ucrt\x64\libucrt.lib')) -and
  (Test-Path (Join-Path $include 'um\windows.h'))
} | Sort-Object {[version]$_.Name} -Descending | Select-Object -First 1
if(!$kit){throw 'Windows SDK x86/x64 headers or static CRT libraries missing'}
Write-Host ("Verified MSVC tools "+$msvc.Name+" and Windows SDK "+$kit.Name)
if(!(Get-Command node.exe -ErrorAction SilentlyContinue) -or !(Get-Command npm.cmd -ErrorAction SilentlyContinue)){throw 'Provision Node.js 22 and npm for local-web assets'}
# Windows PowerShell 5.1 strips nested quotes in native command arguments.
# Parse actual version output; do not pass a JS expression via node -p.
$nodeVersion=(node --version).Trim(); Check-Exit 'Node unavailable'
if($nodeVersion -notmatch '^v22\.\d+\.\d+$'){throw 'Node 22 required'}
Write-Host ("Node "+$nodeVersion)
Push-Location local-vue
try{
  npm.cmd ci --no-audit --no-fund; Check-Exit 'npm ci failed; committed package-lock.json required'
  npm.cmd run build; Check-Exit 'Local web build failed'
}finally{Pop-Location}
$localTests=Get-ChildItem local-vue/tests -Filter '*.test.mjs' | ForEach-Object FullName
node --test @localTests; Check-Exit 'Local web regressions failed'
rustup run $toolchain cargo test --locked; Check-Exit 'Rust host tests failed'

# Actual native Settings/Core lifecycle on a unique offline disabled fixture.
# No registry writes, existing credentials, production URL or production port.
$fixture=Join-Path $env:RUNNER_TEMP ('mics-native-smoke-'+[guid]::NewGuid().ToString('N'))
$originalAppData=$env:LOCALAPPDATA
$originalTest=$env:MICS_NATIVE_TEST
try{
  rustup run $toolchain cargo build --locked --features native-ci-loopback --bins; Check-Exit 'CI-only lifecycle build failed'
  New-Item -ItemType Directory -Path $fixture | Out-Null
  Copy-Item target/debug/mics-core.exe,target/debug/mics-settings.exe -Destination $fixture
  Copy-Item www -Destination (Join-Path $fixture 'www') -Recurse
  @"
[mics]
enabled=0
agent_id=fixture-disabled
host=127.0.0.1
port=3050
database=fixture
user=READONLY
coordinator_url=
interval_seconds=30
"@ | Set-Content -LiteralPath (Join-Path $fixture 'mics.ini') -Encoding ascii
  $env:LOCALAPPDATA=Join-Path $fixture 'localappdata'
  New-Item -ItemType Directory -Path $env:LOCALAPPDATA | Out-Null
  $env:MICS_NATIVE_TEST='isolated'
  $smoke=Start-Process -FilePath (Join-Path $fixture 'mics-settings.exe') -ArgumentList '--native-self-test' -WorkingDirectory $fixture -PassThru
  if(!$smoke.WaitForExit(300000)){throw 'Native Settings smoke timed out'}
  if($smoke.ExitCode -ne 0){throw 'Native Settings/DPAPI/Core smoke failed'}
}finally{
  $env:LOCALAPPDATA=$originalAppData
  $env:MICS_NATIVE_TEST=$originalTest
  # On test failure, terminate only a process whose executable is inside this unique fixture.
  Get-Process -Name mics-core,mics-settings -ErrorAction SilentlyContinue | Where-Object {$_.Path -and $_.Path.StartsWith(($fixture+'\'),[StringComparison]::OrdinalIgnoreCase)} | Stop-Process -Force -ErrorAction SilentlyContinue
  if(Test-Path $fixture){Remove-Item -LiteralPath $fixture -Recurse -Force}
}

New-Item -ItemType Directory -Force dist | Out-Null
foreach($spec in @(
 @{arch='x86';dev='x86';triple='i686-win7-windows-msvc';machine='14C'},
 @{arch='x64';dev='x64';triple='x86_64-win7-windows-msvc';machine='8664'}
)){
  $envName='CARGO_TARGET_'+$spec.triple.Replace('-','_').ToUpperInvariant()+'_RUSTFLAGS'
  [Environment]::SetEnvironmentVariable($envName,'-C target-feature=+crt-static','Process')
  # Tier-3 Win7 std is built from pinned rust-src, not modern Windows std.
  rustup run $toolchain cargo build -Z build-std=std,panic_abort --locked --release --target $spec.triple --bins
  Check-Exit ("Win7 build failed: "+$spec.triple)
  [Environment]::SetEnvironmentVariable($envName,$null,'Process')
  $from=Join-Path target ($spec.triple+'/release')
  $package=Join-Path dist ('MICS-native-win7-'+$spec.arch)
  if(Test-Path $package){Remove-Item -LiteralPath $package -Recurse -Force}
  New-Item -ItemType Directory -Force $package | Out-Null
  foreach($name in @('mics-core.exe','mics-settings.exe')){
    $exe=Join-Path $from $name
    if(!(Test-Path $exe)){throw "Missing expected executable $exe"}
    $headers=(& $dumpbin /headers $exe | Out-String); Check-Exit 'dumpbin headers failed'
    $imports=(& $dumpbin /imports $exe | Out-String); Check-Exit 'dumpbin imports failed'
    if($headers -notmatch ('(?im)^\s*'+$spec.machine+'\s+machine\b')){throw "Unexpected PE architecture: $name"}
    $subsystem=[regex]::Match($headers,'(?im)^\s*(\d+)\.(\d+)\s+subsystem version')
    if(!$subsystem.Success -or [int]$subsystem.Groups[1].Value -gt 6 -or ([int]$subsystem.Groups[1].Value -eq 6 -and [int]$subsystem.Groups[2].Value -gt 1)){throw "PE subsystem exceeds Windows 7: $name"}
    # Preliminary denylist; not a complete Win7 export allowlist or runtime test.
    $forbidden='(?i)\b(ProcessPrng|GetSystemTimePreciseAsFileTime|GetThreadDescription|SetThreadDescription|WaitOnAddress|WakeByAddressAll|WakeByAddressSingle|GetDpiForWindow|GetDpiForSystem|AdjustWindowRectExForDpi|GetSystemMetricsForDpi|CreateFile2|GetCurrentPackageId|GetCurrentPackageFullName|GetSystemTimeAdjustmentPrecise|GetOverlappedResultEx|DiscardVirtualMemory|VirtualAlloc2|IsWow64Process2|WebView2Loader\.dll|api-ms-win-crt-[\w-]+\.dll|ucrtbase\.dll|vcruntime\d+[_\w]*\.dll|msvcp\d+[_\w]*\.dll)\b'
    Write-Host ("PE audit: "+$spec.arch+" "+$name+" machine="+$spec.machine+" subsystem="+$subsystem.Groups[1].Value+"."+$subsystem.Groups[2].Value)
    if($imports -match $forbidden){throw "Unsupported or externally required import in $name : $($Matches[0])"}
    $file=Join-Path dist ($spec.arch+'-'+$name+'-imports.txt')
    ($headers+[Environment]::NewLine+$imports) | Set-Content -LiteralPath $file -Encoding UTF8
    Copy-Item $exe -Destination $package
  }
  Copy-Item mics.ini.example,README.md -Destination $package
  Copy-Item www -Destination (Join-Path $package 'www') -Recurse
  $exeNames=@(Get-ChildItem $package -Filter '*.exe' -Recurse | ForEach-Object Name | Sort-Object)
  if(($exeNames -join '|') -ne 'mics-core.exe|mics-settings.exe'){throw 'Package must contain exactly two EXEs'}
  Get-FileHash (Join-Path $package 'mics-core.exe'),(Join-Path $package 'mics-settings.exe') -Algorithm SHA256 | Format-Table -AutoSize
  Compress-Archive -Path (Join-Path $package '*') -DestinationPath ($package+'.zip') -Force
}
$checkLines=@()
foreach($zipName in @('MICS-native-win7-x86.zip','MICS-native-win7-x64.zip')){
  $zip=Get-Item (Join-Path dist $zipName)
  $hash=(Get-FileHash -LiteralPath $zip.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
  $checkLines+=($hash+'  '+$zipName)
  Write-Host ("ZIP "+$zipName+" bytes="+$zip.Length+" SHA256="+$hash)
}
$checkLines | Set-Content -LiteralPath (Join-Path dist 'SHA256SUMS.txt') -Encoding ascii
git diff --exit-code HEAD; Check-Exit 'Tracked source changed during verification build'
Write-Host ("Candidate builds verified on Windows runner mode: "+$RunnerMode+". Real Windows 7 SP1 x86/x64 runtime verification still required.")
