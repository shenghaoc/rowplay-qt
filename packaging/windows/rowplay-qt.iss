; SPDX-License-Identifier: GPL-3.0-or-later
;
; Inno Setup script for the Windows x64 installer (Phase 9, ADR 0012).
; Compiled by tools/package/windows.ps1 with:
;   ISCC.exe /DAppVersion=<cargo version> /DStageDir=<windeployqt output> /DOutDir=<dist> rowplay-qt.iss
; The staging directory holds rowplay-qt.exe plus everything windeployqt put
; next to it (Qt DLLs, plugins, QML modules, the VC++ runtime installer).

#ifndef AppVersion
  #error Pass /DAppVersion=x.y.z /DStageDir=<dir> /DOutDir=<dir> (tools/package/windows.ps1 does)
#endif
; The Rust and Qt binaries link the VC++ runtime dynamically, so an installer
; without its redistributable would install an app that does not start on a
; machine without the runtime. windows.ps1 already fails when windeployqt
; stages none; this guards a hand-run ISCC too.
#ifnexist StageDir + "\vc_redist.x64.exe"
  #error StageDir has no vc_redist.x64.exe; windeployqt --compiler-runtime stages it only with VCINSTALLDIR set (windows.ps1 sees to that)
#endif
#define VCRedistVersion GetVersionNumbersString(StageDir + "\vc_redist.x64.exe")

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
DefaultDirName={autopf}\rowplay-qt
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
; Per-user by default (no elevation prompt); the dialog lets an admin pick
; an all-users install.
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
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
; The Microsoft VC++ runtime installer windeployqt --compiler-runtime staged.
; Skipped when the same or a newer runtime is already installed. The runtime
; is machine-wide, so on a per-user install (no elevation) the redistributable
; asks for elevation itself (UAC); Inno Setup does not check its exit code.
Filename: "{app}\vc_redist.x64.exe"; Parameters: "/install /quiet /norestart"; StatusMsg: "Installing the Microsoft Visual C++ runtime..."; Flags: waituntilterminated; Check: VCRuntimeNeeded('{#VCRedistVersion}')
Filename: "{app}\rowplay-qt.exe"; Description: "{cm:LaunchProgram,rowplay}"; Flags: nowait postinstall skipifsilent

[Code]
// The VC++ 2015-2022 x64 runtime records its version under this key, which
// the redistributable writes to both registry views on 64-bit Windows.
const
  VCRuntimeKey = 'SOFTWARE\Microsoft\VisualStudio\14.0\VC\Runtimes\x64';

function InstalledVCRuntime(RootKey: Integer; var Version: String): Boolean;
var
  Installed, Major, Minor, Bld, Rbld: Cardinal;
begin
  Result := RegQueryDWordValue(RootKey, VCRuntimeKey, 'Installed', Installed) and (Installed = 1)
    and RegQueryDWordValue(RootKey, VCRuntimeKey, 'Major', Major)
    and RegQueryDWordValue(RootKey, VCRuntimeKey, 'Minor', Minor)
    and RegQueryDWordValue(RootKey, VCRuntimeKey, 'Bld', Bld)
    and RegQueryDWordValue(RootKey, VCRuntimeKey, 'Rbld', Rbld);
  if Result then
    Version := Format('%d.%d.%d.%d', [Major, Minor, Bld, Rbld]);
end;

function VCRuntimeNeeded(Staged: String): Boolean;
var
  Installed: String;
  InstalledPacked, StagedPacked: Int64;
begin
  Result := True;
  if not (InstalledVCRuntime(HKLM64, Installed) or InstalledVCRuntime(HKLM32, Installed)) then
    Log('VC++ runtime: none installed; running vc_redist.x64.exe ' + Staged)
  else if not (StrToVersion(Installed, InstalledPacked) and StrToVersion(Staged, StagedPacked)) then
    Log('VC++ runtime: cannot compare installed ' + Installed + ' with ' + Staged + '; running the redistributable')
  else begin
    Result := ComparePackedVersion(InstalledPacked, StagedPacked) < 0;
    if Result then
      Log('VC++ runtime: installed ' + Installed + ' is older than ' + Staged + '; running vc_redist.x64.exe')
    else
      Log('VC++ runtime: installed ' + Installed + ' is at least ' + Staged + '; skipping vc_redist.x64.exe');
  end;
end;
