# SPDX-License-Identifier: GPL-3.0-or-later
<#
.SYNOPSIS
Build the Windows x64 installer and portable zip (Phase 9, ADR 0012).

  dist\rowplay-qt-<version>-windows-x86_64-setup.exe   per-machine Inno Setup installer
  dist\rowplay-qt-<version>-windows-x86_64.zip         portable tree with an app-local CRT
  (+ a .sha256 beside each)

Needs the Qt 6.11 MSVC install (qmake on PATH or $env:QMAKE), cargo with the
MSVC toolchain, Visual Studio or its Build Tools with the C++ x64 tools
(found with vswhere), Python 3, and Inno Setup 6 (ISCC.exe under Program
Files (x86) or, for winget's per-user install, %LOCALAPPDATA%\Programs; or
$env:ISCC). GitHub's windows-2025 image has all of them. No developer
prompt is needed: the script enters the Visual Studio developer environment
itself (step 3) unless VCINSTALLDIR, VCToolsRedistDir and dumpbin are all
already there.

What "done" means here, in order:
  1. cargo build --release
  2. a staging directory with rowplay-qt.exe, the icon and the licence texts
  3. windeployqt copies the Qt DLLs, plugins, QML modules the shell imports
     (scanned from qml\, the QML being compiled into the binary) and the
     VC++ runtime installer, vc_redist.x64.exe; the script fails if that
     installer is not staged
  4. a portable tree: the staged tree without vc_redist.x64.exe, plus every
     VC++ runtime DLL a binary in it imports (dumpbin /dependents), copied
     from Visual Studio's Microsoft.VC143.CRT folder next to rowplay-qt.exe;
     the script fails if one is missing there
  5. both trees' exe starts from a clean environment, renders 30 frames and
     exits 0 (tools\package\launch-check.py)
  6. ISCC compiles the installer from the staged tree; Compress-Archive packs
     the portable tree into the zip
  7. SHA-256 sidecars
#>
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$root = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
Set-Location $root

$qmake = if ($env:QMAKE) { $env:QMAKE } else { 'qmake' }
$qtBins = (& $qmake -query QT_INSTALL_BINS).Trim()
$windeployqt = Join-Path $qtBins 'windeployqt.exe'
if (-not (Test-Path $windeployqt)) { throw "windeployqt not found at $windeployqt" }
$iscc = if ($env:ISCC) { $env:ISCC } else {
    # The machine-wide install, then winget's default per-user one.
    @((Join-Path ${env:ProgramFiles(x86)} 'Inno Setup 6\ISCC.exe'),
      (Join-Path $env:LOCALAPPDATA 'Programs\Inno Setup 6\ISCC.exe')) |
        Where-Object { Test-Path $_ } | Select-Object -First 1
}
if (-not $iscc -or -not (Test-Path $iscc)) { throw 'ISCC.exe not found; install Inno Setup 6 or set ISCC' }

$metadata = cargo metadata --no-deps --format-version 1 | ConvertFrom-Json
$version = ($metadata.packages | Where-Object name -eq 'rowplay-app').version
$dist = Join-Path $root 'dist'
$stage = Join-Path $dist 'rowplay-qt-windows-x86_64'
$portable = Join-Path $dist 'rowplay-qt-windows-x86_64-portable'
$setup = Join-Path $dist "rowplay-qt-$version-windows-x86_64-setup.exe"
$zip = Join-Path $dist "rowplay-qt-$version-windows-x86_64.zip"

Write-Host "== rowplay-qt $version, Windows x64, Qt $((& $qmake -query QT_VERSION).Trim())"

# 1. release build
cargo build --release -p rowplay-app
if ($LASTEXITCODE -ne 0) { throw 'cargo build failed' }

# 2. staging directory
if (Test-Path $stage) { Remove-Item -Recurse -Force $stage }
New-Item -ItemType Directory -Force -Path (Join-Path $stage 'licenses') | Out-Null
New-Item -ItemType Directory -Force -Path $dist | Out-Null
Copy-Item 'target\release\rowplay-app.exe' (Join-Path $stage 'rowplay-qt.exe')
Copy-Item 'assets\icon\rowplay-qt.ico' $stage
Copy-Item 'LICENSE' $stage
Copy-Item 'LICENSE', 'ASSET_PROVENANCE.md' (Join-Path $stage 'licenses')
Copy-Item 'LICENSES\*.txt' (Join-Path $stage 'licenses')

# 3. deploy Qt next to the exe.
# windeployqt --compiler-runtime finds the VC++ runtime installer only
# through VCINSTALLDIR (<VS>\VC\, whose Redist\MSVC it searches), which only a
# Visual Studio developer environment sets. Without it windeployqt warns
# "VCINSTALLDIR is not set", stages no installer and still exits 0, and the
# installer then shipped without the runtime: that happened locally and on
# CI's windows-2025 runner (#83). So enter the developer environment here.
# It also lets windeployqt find dxcompiler.dll and dxil.dll (Direct3D 12's
# shader compiler, from the Windows SDK), which CI's package lacked as well,
# and gives step 4 dumpbin and VCToolsRedistDir.
if (-not $env:VCINSTALLDIR -or -not $env:VCToolsRedistDir -or
    -not (Get-Command dumpbin.exe -ErrorAction SilentlyContinue)) {
    $vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
    if (-not (Test-Path $vswhere)) {
        throw "VCINSTALLDIR is not set and vswhere is not at $vswhere; install Visual Studio or its Build Tools with the C++ x64 tools"
    }
    $vsPath = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
    if (-not $vsPath) { throw 'vswhere found no Visual Studio installation with the C++ x64 tools' }
    $devShell = Join-Path $vsPath 'Common7\Tools\Launch-VsDevShell.ps1'
    if (-not (Test-Path $devShell)) { throw "Launch-VsDevShell.ps1 not found at $devShell" }
    Write-Host "== Visual Studio developer environment from $vsPath"
    # The developer environment's own batch hooks call vswhere by name.
    $env:PATH = "$(Split-Path $vswhere);$env:PATH"
    & $devShell -VsInstallationPath $vsPath -Arch amd64 -HostArch amd64 -SkipAutomaticLocation | Out-Null
    if (-not $env:VCINSTALLDIR -or -not $env:VCToolsRedistDir) {
        throw "the developer environment from $vsPath did not set VCINSTALLDIR and VCToolsRedistDir"
    }
}
Write-Host "== VCINSTALLDIR $env:VCINSTALLDIR"
& $windeployqt --release --compiler-runtime --qmldir (Join-Path $root 'qml') --verbose 1 (Join-Path $stage 'rowplay-qt.exe')
if ($LASTEXITCODE -ne 0) { throw 'windeployqt failed' }
# The installer runs exactly this file (packaging\windows\rowplay-qt.iss);
# never ship without it.
$redist = @(Get-ChildItem -Path $stage -Filter 'vc_redist*.exe')
if ($redist.Count -ne 1 -or $redist[0].Name -ne 'vc_redist.x64.exe') {
    throw "windeployqt staged $(if ($redist.Count) { $redist.Name -join ', ' } else { 'no VC++ runtime installer' }), expected exactly vc_redist.x64.exe (VCINSTALLDIR=$env:VCINSTALLDIR)"
}
Write-Host "== staged $($redist[0].Name) $($redist[0].VersionInfo.FileVersion)"

# 4. portable tree with an app-local VC++ runtime.
# The installer installs the runtime machine-wide; the zip has no installer
# step, so it carries the runtime DLLs next to rowplay-qt.exe, where the
# loader looks first. Which ones: every name in the VC++ runtime's DLL
# families that any exe or DLL in the tree imports (delay-loaded ones
# included), closed over the runtime DLLs' own imports. The Universal CRT
# (ucrtbase.dll, api-ms-win-crt-*) is part of Windows 10 and 11 and is not
# copied. Windows Update does not service these copies; the README says so.
if (Test-Path $portable) { Remove-Item -Recurse -Force $portable }
Copy-Item -Recurse $stage $portable
Remove-Item (Join-Path $portable 'vc_redist.x64.exe')
$crtDir = @(Get-ChildItem (Join-Path $env:VCToolsRedistDir 'x64') -Directory -Filter 'Microsoft.VC*.CRT')
if ($crtDir.Count -ne 1) { throw "expected one Microsoft.VC*.CRT folder under $env:VCToolsRedistDir\x64, found $($crtDir.Count)" }
$crtDir = $crtDir[0].FullName
$crtPattern = '^(vcruntime|msvcp|concrt|vccorlib)\d+(_\w+)?\.dll$'
$dumpbin = (Get-Command dumpbin.exe).Source
function Get-PeImports([string[]]$paths) {
    foreach ($path in $paths) {
        $out = & $dumpbin /nologo /dependents $path
        if ($LASTEXITCODE -ne 0) { throw "dumpbin /dependents failed on $path" }
        foreach ($line in $out) { if ($line -match '^\s+(\S+\.dll)\s*$') { $Matches[1].ToLowerInvariant() } }
    }
}
$binaries = @(Get-ChildItem $portable -Recurse -File -Include '*.exe', '*.dll')
$crtNeeded = @{}
$queue = @(Get-PeImports $binaries.FullName | Where-Object { $_ -match $crtPattern } | Sort-Object -Unique)
while ($queue.Count) {
    $next = @()
    foreach ($name in $queue) {
        if ($crtNeeded.ContainsKey($name)) { continue }
        $source = Join-Path $crtDir $name
        if (-not (Test-Path $source)) { throw "$name is imported by the package but is not in $crtDir" }
        $crtNeeded[$name] = $source
        $next += @(Get-PeImports $source | Where-Object { $_ -match $crtPattern })
    }
    $queue = @($next | Sort-Object -Unique)
}
if (-not $crtNeeded.Count) { throw 'dumpbin found no VC++ runtime imports; the scan is broken' }
foreach ($name in ($crtNeeded.Keys | Sort-Object)) {
    Copy-Item $crtNeeded[$name] $portable
    $copied = Get-Item (Join-Path $portable $name) -ErrorAction SilentlyContinue
    if (-not $copied) { throw "$name did not reach $portable" }
    Write-Host "== app-local $name $($copied.VersionInfo.FileVersion)"
}

# 5. both trees start on their own (the `windows` platform plugin is the only
# one windeployqt stages; a window flashes up for a couple of seconds)
foreach ($tree in @($stage, $portable)) {
    python (Join-Path $root 'tools\package\launch-check.py') (Join-Path $tree 'rowplay-qt.exe')
    if ($LASTEXITCODE -ne 0) { throw "launch check failed in $tree" }
}

# 6. installer (from the staged tree) and portable zip
foreach ($old in @($setup, $zip)) { if (Test-Path $old) { Remove-Item $old } }
& $iscc "/DAppVersion=$version" "/DStageDir=$stage" "/DOutDir=$dist" (Join-Path $root 'packaging\windows\rowplay-qt.iss')
if ($LASTEXITCODE -ne 0) { throw 'ISCC failed' }
if (-not (Test-Path $setup)) { throw "ISCC produced no $setup" }
Compress-Archive -Path (Join-Path $portable '*') -DestinationPath $zip

# 7. checksums
foreach ($artifact in @($setup, $zip)) {
    $hash = (Get-FileHash -Algorithm SHA256 $artifact).Hash.ToLower()
    $name = Split-Path -Leaf $artifact
    [System.IO.File]::WriteAllText("$artifact.sha256", "$hash  $name`n")
    Write-Host "$hash  $name ($([math]::Round((Get-Item $artifact).Length / 1MB)) MB)"
}
