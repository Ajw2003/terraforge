; Inno Setup script for the TerraForge Windows installer.
;
; The release workflow (.github/workflows/windows-release.yml) builds
; target\release\terraforge.exe and then runs:
;
;   iscc /DAppVersion=0.1.0 packaging\windows\terraforge.iss
;
; The installer lands in target\installer\TerraForge-<version>-windows-x64-setup.exe.
;
; Choices:
; - Installs for the current user only (no admin prompt), into
;   %LOCALAPPDATA%\Programs\TerraForge.
; - TerraForge keeps its work (materials, textures, models, exports,
;   autosave) in the folder it starts in, so the shortcuts start it in
;   Documents\TerraForge, which the installer creates and the uninstaller
;   leaves alone.

#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif

#define AppName "TerraForge"
#define AppExe "terraforge.exe"
#define RepoRoot "..\.."

[Setup]
; Keep this id the same forever: Windows uses it to upgrade in place.
AppId={{6F3B2D1E-8A4C-4F5B-9E27-0C1D3A7B5E92}
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppName} {#AppVersion}
AppPublisher=TerraForge
AppPublisherURL=https://github.com/Ajw2003/terraforge
AppSupportURL=https://github.com/Ajw2003/terraforge/issues
AppUpdatesURL=https://github.com/Ajw2003/terraforge/releases
DefaultDirName={autopf}\{#AppName}
DefaultGroupName={#AppName}
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
OutputDir={#RepoRoot}\target\installer
OutputBaseFilename={#AppName}-{#AppVersion}-windows-x64-setup
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
UninstallDisplayIcon={app}\{#AppExe}
UninstallDisplayName={#AppName}
CloseApplications=yes

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Dirs]
Name: "{userdocs}\{#AppName}"; Flags: uninsneveruninstall

[Files]
Source: "{#RepoRoot}\target\release\{#AppExe}"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#RepoRoot}\README.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#AppName}"; Filename: "{app}\{#AppExe}"; WorkingDir: "{userdocs}\{#AppName}"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#AppExe}"; WorkingDir: "{userdocs}\{#AppName}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#AppExe}"; WorkingDir: "{userdocs}\{#AppName}"; Description: "{cm:LaunchProgram,{#AppName}}"; Flags: nowait postinstall skipifsilent
; The in-app updater runs the installer with /SILENT /RELAUNCH; open the
; new version when it is done.
Filename: "{app}\{#AppExe}"; WorkingDir: "{userdocs}\{#AppName}"; Flags: nowait; Check: ShouldRelaunch

[Code]
function ShouldRelaunch: Boolean;
begin
  Result := WizardSilent and (Pos('/RELAUNCH', UpperCase(GetCmdTail)) > 0);
end;
