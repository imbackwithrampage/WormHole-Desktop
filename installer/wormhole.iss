; The single Windows installer: a compressed wrapper around WormHole's own installer.
;
; Inno Setup is used only for its LZMA2 compression and self-extraction. It shows no
; window of its own: it unpacks wormhole.exe to a temporary folder, runs it as the
; installer (src\setup.rs, the macOS style window), waits, and exits.
; /SILENT or /VERYSILENT installs without any window.
;
; Build everything with:  powershell -File installer\build.ps1

#ifndef AppVersion
  #define AppVersion "0.1.0"
#endif
#ifndef BinDir
  #define BinDir "..\target\release"
#endif

[Setup]
AppName=WormHole
AppVersion={#AppVersion}
; Nothing is installed or registered by this wrapper itself.
CreateAppDir=no
Uninstallable=no
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
OutputDir=..\dist
OutputBaseFilename=WormHole-Setup-{#AppVersion}
Compression=lzma2/ultra64
SolidCompression=yes
SetupIconFile=..\assets\icon\icon.ico
VersionInfoVersion={#AppVersion}
VersionInfoDescription=WormHole installer
VersionInfoProductName=WormHole

[Files]
Source: "{#BinDir}\wormhole.exe"; Flags: dontcopy

[Code]
function InitializeSetup(): Boolean;
var
  Params: String;
  Code: Integer;
begin
  ExtractTemporaryFile('wormhole.exe');
  Params := '--setup';
  if WizardSilent() then
    Params := Params + ' --silent';
  if not Exec(ExpandConstant('{tmp}\wormhole.exe'), Params, '', SW_SHOWNORMAL, ewWaitUntilTerminated, Code) then
    MsgBox('WormHole''s installer could not start: ' + SysErrorMessage(Code), mbCriticalError, MB_OK);
  { The work is done; Inno's own wizard never appears. }
  Result := False;
end;
