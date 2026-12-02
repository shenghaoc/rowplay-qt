; SPDX-License-Identifier: GPL-3.0-or-later
;
; Inno Setup script for the Windows x64 installer (Phase 9, ADR 0012).
; Compiled by tools/package/windows.ps1 with:
;   ISCC.exe /DAppVersion=<cargo version> /DStageDir=<windeployqt output> /DOutDir=<dist> rowplay-qt.iss
; The staging directory holds rowplay-qt.exe plus everything windeployqt put
; next to it (Qt DLLs, plugins, QML modules, the VC++ runtime installer).
;
; A per-machine install (Program Files, uninstall entry under HKLM). Before
; any file is copied it installs the Microsoft VC++ runtime when the machine
; lacks it (a failure stops setup) and removes an earlier per-user install of
; the same AppId, so one machine never holds two.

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
; The version setup compares with the installed runtime. Passing
; /DVCRedistVersion=99.0.0.0 forces the redistributable to run on a machine
; that already has the runtime, which is how its exit-code handling is tested.
#ifndef VCRedistVersion
  #define VCRedistVersion GetVersionNumbersString(StageDir + "\vc_redist.x64.exe")
#endif
; Fixed per application, never per version: it is how Windows tells an
; upgrade from a second program. Generated once with uuidgen.
#define AppGuid "EAABF5B7-1D6F-40A2-A67F-B66FCFB1F775"

[Setup]
AppId={{{#AppGuid}}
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
; Per-machine: the VC++ runtime it installs is machine-wide anyway, and an
; elevated setup can run the redistributable and act on its exit code.
PrivilegesRequired=admin
WizardStyle=modern

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
; The redistributable is extracted to {tmp} and run by PrepareToInstall
; below; the installed tree does not keep it.
Source: "{#StageDir}\*"; Excludes: "\vc_redist.x64.exe"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs
Source: "{#StageDir}\vc_redist.x64.exe"; Flags: dontcopy

[Icons]
Name: "{group}\rowplay"; Filename: "{app}\rowplay-qt.exe"; IconFilename: "{app}\rowplay-qt.ico"
Name: "{autodesktop}\rowplay"; Filename: "{app}\rowplay-qt.exe"; IconFilename: "{app}\rowplay-qt.ico"; Tasks: desktopicon

[Run]
Filename: "{app}\rowplay-qt.exe"; Description: "{cm:LaunchProgram,rowplay}"; Flags: nowait postinstall skipifsilent

[Code]
// The VC++ 2015-2022 x64 runtime records its version under this key, which
// the redistributable writes to both registry views on 64-bit Windows.
const
  VCRuntimeKey = 'SOFTWARE\Microsoft\VisualStudio\14.0\VC\Runtimes\x64';
  // Where a per-user install of this AppId (PrivilegesRequired=lowest, the
  // installer's mode before 2026-12) registered its uninstaller.
  PerUserUninstallKey = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{{#AppGuid}}_is1';
  RedistUrl = 'https://aka.ms/vs/17/release/vc_redist.x64.exe';

var
  RedistNeedsRestart: Boolean;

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

// Runs the redistributable when the runtime is missing or older. Returns ''
// on success, else the message setup stops with. 0 is success, 1638 a newer
// runtime already installed, 3010 success that needs a restart.
function InstallVCRuntime: String;
var
  ResultCode: Integer;
begin
  Result := '';
  if not VCRuntimeNeeded('{#VCRedistVersion}') then
    exit;
  ExtractTemporaryFile('vc_redist.x64.exe');
  if not Exec(ExpandConstant('{tmp}\vc_redist.x64.exe'), '/install /quiet /norestart', '',
              SW_HIDE, ewWaitUntilTerminated, ResultCode) then begin
    Result := 'Setup could not start the Microsoft Visual C++ runtime installer: '
      + SysErrorMessage(ResultCode) + '. rowplay needs that runtime to start; install it from '
      + RedistUrl + ' and run this setup again.';
    exit;
  end;
  Log(Format('VC++ runtime: vc_redist.x64.exe exited with %d', [ResultCode]));
  if ResultCode = 3010 then
    RedistNeedsRestart := True
  else if (ResultCode <> 0) and (ResultCode <> 1638) then
    Result := Format('The Microsoft Visual C++ runtime failed to install (vc_redist.x64.exe exit code %d). '
      + 'rowplay needs it to start, so nothing was installed. Install the runtime from %s, '
      + 'then run this setup again.', [ResultCode, RedistUrl]);
end;

// Removes a per-user install of this AppId with its own uninstaller. Returns
// '' when there was none or it is gone, else the message setup stops with.
// HKCU is the hive of the account setup runs as, so a per-user install made
// by another account (an over-the-shoulder admin elevation) is not seen.
function RemovePerUserInstall: String;
var
  Uninstaller: String;
  ResultCode, Waited: Integer;
begin
  Result := '';
  if not RegQueryStringValue(HKCU, PerUserUninstallKey, 'UninstallString', Uninstaller) then
    exit;
  Uninstaller := RemoveQuotes(Uninstaller);
  Log('Per-user install found; uninstalling it with ' + Uninstaller);
  if Exec(Uninstaller, '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART', '', SW_HIDE,
          ewWaitUntilTerminated, ResultCode) then begin
    // The uninstaller hands over to a copy of itself in %TEMP%; its key goes
    // when that copy finishes.
    Waited := 0;
    while RegKeyExists(HKCU, PerUserUninstallKey) and (Waited < 120000) do begin
      Sleep(250);
      Waited := Waited + 250;
    end;
  end;
  if RegKeyExists(HKCU, PerUserUninstallKey) then
    Result := 'An earlier per-user installation of rowplay could not be removed. '
      + 'Uninstall it in Settings > Apps > Installed apps, then run this setup again.'
  else
    Log('Per-user install removed');
end;

// Runs after the Ready page and before any file is copied, so a failure here
// leaves the machine as it was (apart from a runtime that did install).
function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  Result := InstallVCRuntime;
  if Result = '' then
    Result := RemovePerUserInstall;
  if Result <> '' then
    Log('Setup stopped: ' + Result);
end;

function NeedRestart: Boolean;
begin
  Result := RedistNeedsRestart;
end;
