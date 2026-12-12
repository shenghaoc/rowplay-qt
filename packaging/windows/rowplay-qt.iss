; SPDX-License-Identifier: GPL-3.0-or-later
;
; Inno Setup script for the Windows x64 installer (ADR 0012).
; tools/package/windows.ps1 compiles it with:
;   ISCC.exe /DAppVersion=<cargo version> /DStageDir=<staged tree> /DOutDir=<dist>
;            /DCrtDlls=<app-local VC++ runtime DLLs, ;-separated> rowplay-qt.iss
; The staged tree contains rowplay-qt.exe, the files from windeployqt (Qt
; DLLs, plugins, QML modules, dxcompiler.dll and dxil.dll) and the app-local
; VC++ runtime DLLs. The portable zip contains the same tree.
;
; The install is for one user: %LOCALAPPDATA%\Programs\rowplay-qt, the
; uninstall entry in HKCU and a Start-menu shortcut. It does not ask for
; elevation. The VC++ runtime is app-local, thus each release updates it and
; Windows Update does not (ADR 0012).

#ifndef AppVersion
  #error Pass /DAppVersion=x.y.z /DStageDir=<dir> /DOutDir=<dir> (tools/package/windows.ps1 does)
#endif
; The Rust and Qt binaries link the VC++ runtime dynamically. Without the
; app-local copy the app does not start on a machine without the runtime.
; windows.ps1 passes the DLLs that dumpbin found as /DCrtDlls=a.dll;b.dll;...
; Each DLL must be in StageDir. If you run ISCC by hand, pass the same list.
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
; One value for the application, the same for all versions. Windows uses it
; to identify the program. uuidgen made it.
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
; For one user only: no elevation, and no dialog that offers it.
PrivilegesRequired=lowest
WizardStyle=modern

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#StageDir}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{group}\rowplay"; Filename: "{app}\rowplay-qt.exe"; IconFilename: "{app}\rowplay-qt.ico"
Name: "{autodesktop}\rowplay"; Filename: "{app}\rowplay-qt.exe"; IconFilename: "{app}\rowplay-qt.ico"; Tasks: desktopicon

[Run]
Filename: "{app}\rowplay-qt.exe"; Description: "{cm:LaunchProgram,rowplay}"; Flags: nowait postinstall skipifsilent
