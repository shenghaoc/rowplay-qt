# SPDX-License-Identifier: GPL-3.0-or-later
<#
.SYNOPSIS
Build the Windows x64 installer and portable zip (Phase 9, ADR 0012).

  dist\rowplay-qt-<version>-windows-x86_64-setup.exe   per-user Inno Setup installer
  dist\rowplay-qt-<version>-windows-x86_64.zip         portable tree
  (+ a .sha256 beside each)

Both are made from one staging tree, so they hold the same files, the
app-local VC++ runtime DLLs among them.

Needs the Qt 6.12 MSVC install (qmake on PATH or $env:QMAKE), cargo with the
MSVC toolchain, Visual Studio or its Build Tools with the C++ x64 tools
(found with vswhere), and Inno Setup 6 (ISCC.exe under Program
Files (x86) or, for winget's per-user install, %LOCALAPPDATA%\Programs; or
$env:ISCC). GitHub's windows-2025 image has all of them. No developer
prompt is needed: the script enters the Visual Studio developer environment
itself (step 3) unless VCToolsRedistDir, WindowsSdkDir and dumpbin are all
already there.

What "done" means here, in order:
  1. cargo build --release
  2. a staging directory with rowplay-qt.exe, the icon and the licence texts
  3. windeployqt copies the Qt DLLs, plugins, QML modules the shell imports
     (scanned from qml\, the QML being compiled into the binary) and
     Direct3D 12's dxcompiler.dll and dxil.dll; the script fails if either is
     missing
  4. every VC++ runtime DLL a binary in the tree imports (dumpbin
     /dependents), copied from Visual Studio's Microsoft.VC*.CRT redist
     folder (never from System32) next to rowplay-qt.exe; the script fails
     if one is missing there
  5. the staged exe starts from a clean environment, renders 30 frames and
     exits 0 (cargo xtask launch-check)
  6. ISCC compiles the installer (given the list of step 4's DLLs, which it
     checks against the tree) and Compress-Archive packs the zip, both from
     the staged tree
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
# The Visual Studio developer environment gives windeployqt the Windows SDK,
# where it finds dxcompiler.dll and dxil.dll (Direct3D 12's shader
# compiler), and step 4 dumpbin and VCToolsRedistDir. Outside it windeployqt
# warns and leaves the two DLLs out, yet exits 0: CI's packages lacked them
# until #175. So enter the environment here, and check the result below.
if (-not $env:VCToolsRedistDir -or -not $env:WindowsSdkDir -or
    -not (Get-Command dumpbin.exe -ErrorAction SilentlyContinue)) {
    $vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
    if (-not (Test-Path $vswhere)) {
        throw "no Visual Studio developer environment and no vswhere at $vswhere; install Visual Studio or its Build Tools with the C++ x64 tools"
    }
    $vsPath = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
    if (-not $vsPath) { throw 'vswhere found no Visual Studio installation with the C++ x64 tools' }
    $devShell = Join-Path $vsPath 'Common7\Tools\Launch-VsDevShell.ps1'
    if (-not (Test-Path $devShell)) { throw "Launch-VsDevShell.ps1 not found at $devShell" }
    Write-Host "== Visual Studio developer environment from $vsPath"
    # The developer environment's own batch hooks call vswhere by name.
    $env:PATH = "$(Split-Path $vswhere);$env:PATH"
    & $devShell -VsInstallationPath $vsPath -Arch amd64 -HostArch amd64 -SkipAutomaticLocation | Out-Null
    if (-not $env:VCToolsRedistDir -or -not $env:WindowsSdkDir) {
        throw "the developer environment from $vsPath did not set VCToolsRedistDir and WindowsSdkDir"
    }
}
Write-Host "== VCToolsRedistDir $env:VCToolsRedistDir"
# --no-compiler-runtime: the runtime is app-local (step 4), so the
# redistributable installer windeployqt would add has no use.
& $windeployqt --release --no-compiler-runtime --qmldir (Join-Path $root 'qml') --verbose 1 (Join-Path $stage 'rowplay-qt.exe')
if ($LASTEXITCODE -ne 0) { throw 'windeployqt failed' }
foreach ($dll in 'dxcompiler.dll', 'dxil.dll') {
    $staged = Get-Item (Join-Path $stage $dll) -ErrorAction SilentlyContinue
    if (-not $staged) { throw "windeployqt staged no $dll (WindowsSdkDir=$env:WindowsSdkDir)" }
    Write-Host "== staged $dll $($staged.VersionInfo.FileVersion)"
}
if (Get-ChildItem $stage -Filter 'vc_redist*.exe') { throw 'the staging tree holds a VC++ redistributable installer; nothing runs it' }
# The replay's wake and spray are Qt Quick 3D Particles (Blender Phase 7):
# the module's QML plugin and its library must both be in the package.
foreach ($needed in 'qml\QtQuick3D\Particles3D\qtquick3dparticles3dplugin.dll', 'Qt6Quick3DParticles.dll') {
    if (-not (Test-Path (Join-Path $stage $needed))) { throw "windeployqt staged no $needed" }
}

# 4. app-local VC++ runtime.
# Neither package installs the runtime machine-wide, so both carry its DLLs
# next to rowplay-qt.exe, where the loader looks first. Which ones: every
# name in the runtime's DLL families that any exe or DLL in the tree imports
# (delay-loaded ones included), closed over the runtime DLLs' own imports.
# They come from Visual Studio's redist folder, the copies Microsoft licenses
# for redistribution, never from System32. The Universal CRT (ucrtbase.dll,
# api-ms-win-crt-*) is part of Windows 10 and 11 and is not copied. Windows
# Update does not service these copies; each release refreshes them.
$crtDir = @(Get-ChildItem (Join-Path $env:VCToolsRedistDir 'x64') -Directory -Filter 'Microsoft.VC*.CRT')
if ($crtDir.Count -ne 1) { throw "expected one Microsoft.VC*.CRT folder under $env:VCToolsRedistDir\x64, found $($crtDir.Count)" }
$crtDir = $crtDir[0].FullName
if ($crtDir.StartsWith($env:SystemRoot, [StringComparison]::OrdinalIgnoreCase)) { throw "the CRT folder $crtDir is under $env:SystemRoot" }
Write-Host "== CRT from $crtDir"
$crtPattern = '^(vcruntime|msvcp|concrt|vccorlib)\d+(_\w+)?\.dll$'
$dumpbin = (Get-Command dumpbin.exe).Source
function Get-PeImports([string[]]$paths) {
    foreach ($path in $paths) {
        $out = & $dumpbin /nologo /dependents $path
        if ($LASTEXITCODE -ne 0) { throw "dumpbin /dependents failed on $path" }
        foreach ($line in $out) { if ($line -match '^\s+(\S+\.dll)\s*$') { $Matches[1].ToLowerInvariant() } }
    }
}
$binaries = @(Get-ChildItem $stage -Recurse -File -Include '*.exe', '*.dll')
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
    Copy-Item $crtNeeded[$name] $stage
    $copied = Get-Item (Join-Path $stage $name) -ErrorAction SilentlyContinue
    if (-not $copied) { throw "$name did not reach $stage" }
    Write-Host "== app-local $name $($copied.VersionInfo.FileVersion)"
}

# 5. it starts on its own (the `windows` platform plugin is the only one
# windeployqt stages; a window flashes up for a couple of seconds)
cargo xtask launch-check (Join-Path $stage 'rowplay-qt.exe')
if ($LASTEXITCODE -ne 0) { throw 'launch check failed' }

# 6. installer and portable zip, both from the staged tree
foreach ($old in @($setup, $zip)) { if (Test-Path $old) { Remove-Item $old } }
# /DCrtDlls: the installer script checks that every DLL step 4 copied is in
# the tree it packs.
$crtList = ($crtNeeded.Keys | Sort-Object) -join ';'
& $iscc "/DAppVersion=$version" "/DStageDir=$stage" "/DOutDir=$dist" "/DCrtDlls=$crtList" (Join-Path $root 'packaging\windows\rowplay-qt.iss')
if ($LASTEXITCODE -ne 0) { throw 'ISCC failed' }
if (-not (Test-Path $setup)) { throw "ISCC produced no $setup" }
Compress-Archive -Path (Join-Path $stage '*') -DestinationPath $zip

# 7. checksums
foreach ($artifact in @($setup, $zip)) {
    $hash = (Get-FileHash -Algorithm SHA256 $artifact).Hash.ToLower()
    $name = Split-Path -Leaf $artifact
    [System.IO.File]::WriteAllText("$artifact.sha256", "$hash  $name`n")
    Write-Host "$hash  $name ($([math]::Round((Get-Item $artifact).Length / 1MB)) MB)"
}
