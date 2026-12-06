; SPDX-License-Identifier: GPL-3.0-or-later
;
; Inno Setup script for the Windows x64 installer (Phase 9, ADR 0012).
; Compiled by tools/package/windows.ps1 with:
;   ISCC.exe /DAppVersion=<cargo version> /DStageDir=<staged tree> /DOutDir=<dist>
;            /DCrtDlls=<app-local VC++ runtime DLLs, ;-separated> rowplay-qt.iss
; The staging tree holds rowplay-qt.exe plus everything windeployqt put next
; to it (Qt DLLs, plugins, QML modules, dxcompiler.dll and dxil.dll) and the
; app-local VC++ runtime DLLs windows.ps1 copied there. The portable zip is
; packed from the same tree, so both packages hold the same files.
;
; A per-user install: %LOCALAPPDATA%\Programs\rowplay-qt, the uninstall entry
; under HKCU, a Start-menu shortcut, and never an elevation prompt. The VC++
; runtime is app-local, so nothing machine-wide is installed; it is refreshed
; with each release, not by Windows Update (ADR 0012).

#ifndef AppVersion
  #error Pass /DAppVersion=x.y.z /DStageDir=<dir> /DOutDir=<dir> (tools/package/windows.ps1 does)
#endif
; The Rust and Qt binaries link the VC++ runtime dynamically, and nothing here
; installs it machine-wide, so an installer without the app-local copy would
; install an app that does not start on a machine without the runtime.
; windows.ps1 refuses to package then, and passes the DLLs it staged (the ones
; dumpbin found imported) as /DCrtDlls=a.dll;b.dll;... Every one of them must
; be in StageDir; a hand-run ISCC has to pass the same list.
#ifndef CrtDlls
  #error Pass /DCrtDlls=<the app-local VC++ runtime DLLs, ;-separated> (tools/package/windows.ps1 does)
#endif
#if Pos("vcruntime140.dll", LowerCase(CrtDlls)) == 0
  #error CrtDlls does not name vcruntime140.dll, which every binary of the app imports
#endif
#define CrtRest ""
#define CrtDll ""
#sub CheckCrtDll
  #expr CrtDll = Trim(Copy(CrtRest, 1, Pos(";", CrtRest) - 1))
  #if CrtDll != "" && !FileExists(StageDir + "\" + CrtDll)
    #pragma message "StageDir lacks the app-local " + CrtDll
    #error StageDir lacks an app-local runtime DLL that CrtDlls names; build the staging tree with tools/package/windows.ps1
  #endif
#endsub
#for {CrtRest = CrtDlls + ";"; CrtRest != ""; CrtRest = Copy(CrtRest, Pos(";", CrtRest) + 1)} CheckCrtDll
#ifexist StageDir + "\vc_redist.x64.exe"
  #error StageDir holds vc_redist.x64.exe; the runtime is app-local and the installer never runs the redistributable
#endif

[Setup]
; Fixed per application, never per version: it is how Windows tells an
; upgrade from a second program. Generated once with uuidgen.
AppId={{EAABF5B7-1D6F-40A2-A67F-B66FCFB1F775}
AppName=rowplay
AppVersion={#AppVersion}
AppVerName=rowplay {#AppVersion}
AppPublisher=shenghaoc
AppPublisherURL=https://github.com/shenghaoc/rowplay-qt
AppSupportURL=https://github.com/shenghaoc/rowplay-qt/issues
AppUpdatesURL=https://github.com/shenghaoc/rowplay-qt/releases
AppCopyright=GPL-3.0-or-later. Not affiliated with Concept2.
DefaultDirName={localappdata}\Programs\rowplay-qt
DefaultGroupName=rowplay
DisableProgramGroupPage=yes
UninstallDisplayIcon={app}\rowplay-qt.exe
UninstallDisplayName=rowplay
LicenseFile={#StageDir}\LICENSE
OutputDir={#OutDir}
OutputBaseFilename=rowplay-qt-{#AppVersion}-windows-x86_64-setup
SetupIconFile={#SourcePath}\..\..\assets\icon\rowplay-qt.ico
Compression=lzma2
SolidCompression=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
; Per-user only: no elevation, and no dialog offering it.
PrivilegesRequired=lowest
WizardStyle=modern

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[InstallDelete]
; A 0.1.0 installer built in a Visual Studio developer prompt (#83's local
; one) copied the redistributable into {app}; an upgrade drops it.
Type: files; Name: "{app}\vc_redist.x64.exe"

[Files]
Source: "{#StageDir}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{group}\rowplay"; Filename: "{app}\rowplay-qt.exe"; IconFilename: "{app}\rowplay-qt.ico"
Name: "{autodesktop}\rowplay"; Filename: "{app}\rowplay-qt.exe"; IconFilename: "{app}\rowplay-qt.ico"; Tasks: desktopicon

[Run]
Filename: "{app}\rowplay-qt.exe"; Description: "{cm:LaunchProgram,rowplay}"; Flags: nowait postinstall skipifsilent
