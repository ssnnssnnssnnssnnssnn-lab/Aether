; Inno Setup script for Aether (Windows x64 installer).
;
; Build with:   powershell -ExecutionPolicy Bypass -File scripts\build-installer.ps1
; Or directly:  iscc /DAppVersion=0.1.0 installer\aether.iss
;
; Output:       dist\Aether-Setup-<version>.exe

#ifndef AppVersion
  #define AppVersion "0.1.0"
#endif

#define AppName "Aether"
#define AppExeName "aether.exe"
#define AppPublisher "Aether"
#define AppURL "https://github.com/ssnnssnnssnnssnnssnn-lab/Aether"

[Setup]
; Stable AppId keeps upgrades/uninstall entries consistent between releases.
AppId={{7E6B2F0A-3B3B-4E4A-9C0E-6A4F5D8B2C11}
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppName} {#AppVersion}
AppPublisher={#AppPublisher}
AppPublisherURL={#AppURL}
AppSupportURL={#AppURL}/issues
AppUpdatesURL={#AppURL}/releases
VersionInfoDescription={#AppName} Setup
VersionInfoProductName={#AppName}
VersionInfoProductVersion={#AppVersion}

; Per-user install by default (no UAC needed); users may choose "all users"
; from the install-mode dialog when they have administrator rights.
DefaultDirName={autopf}\Aether
DefaultGroupName={#AppName}
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
UsePreviousAppDir=yes
AllowNoIcons=yes

OutputDir=..\dist
OutputBaseFilename=Aether-Setup-{#AppVersion}
SetupIconFile=..\assets\aether.ico
UninstallDisplayIcon={app}\aether.ico
UninstallDisplayName={#AppName}

Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
ShowLanguageDialog=no

; Windows 10 1809 (17763) or newer, 64-bit only.
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.17763

CloseApplications=yes
RestartApplications=no

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "..\target\release\aether.exe"; DestDir: "{app}"; Flags: ignoreversion
; wry imports WebView2Loader.dll statically for the embedded browser sign-in.
Source: "..\vendor\WebView2Loader.dll"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\assets\aether.ico"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\README.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\{#AppName}"; Filename: "{app}\{#AppExeName}"; IconFilename: "{app}\aether.ico"; WorkingDir: "{app}"
Name: "{group}\Uninstall {#AppName}"; Filename: "{uninstallexe}"; IconFilename: "{app}\aether.ico"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#AppExeName}"; IconFilename: "{app}\aether.ico"; WorkingDir: "{app}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#AppExeName}"; Description: "{cm:LaunchProgram,{#AppName}}"; Flags: nowait postinstall skipifsilent
