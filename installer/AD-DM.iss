#ifndef AppRelease
  #define AppRelease "4.0.0"
#endif

#ifndef StageDir
  #define StageDir "..\release_stage"
#endif

[Setup]
AppId={{8D6B4F7A-9C3E-4E6D-B1A8-ADDM30000001}
AppName=AD-DM
AppVersion={#AppRelease}
AppVerName=AD-DM {#AppRelease}
AppPublisher=DR.AD (AD Studio) - AboElsid
AppPublisherURL=https://github.com/AboElsid/AD-DM
AppSupportURL=https://discord.gg/QJC8KWZ6F6
AppUpdatesURL=https://github.com/AboElsid/AD-DM/releases
AppContact=https://discord.gg/QJC8KWZ6F6
AppCopyright=Copyright (C) 2026 DR.AD (AD Studio) - AboElsid
VersionInfoVersion={#AppRelease}.0
VersionInfoProductName=AD-DM
VersionInfoProductVersion={#AppRelease}.0
VersionInfoCompany=DR.AD (AD Studio) - AboElsid
VersionInfoDescription=AD-DM Setup
VersionInfoCopyright=Copyright (C) 2026 DR.AD (AD Studio) - AboElsid | discord.gg/QJC8KWZ6F6
DefaultDirName={autopf}\AD-DM
DefaultGroupName=AD-DM
AllowNoIcons=yes
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
OutputDir=..
OutputBaseFilename=AD-DM-Setup-v{#AppRelease}
SetupIconFile=..\fastdm-rs\assets\app.ico
UninstallDisplayIcon={app}\AD-DM.exe
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
CloseApplications=yes
RestartApplications=no

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "arabic"; MessagesFile: "compiler:Languages\Arabic.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"

[Files]
Source: "..\fastdm-rs\target\release\ad-dm.exe"; DestDir: "{app}"; DestName: "AD-DM.exe"; Flags: ignoreversion
Source: "..\extension\*"; DestDir: "{app}\extension"; Flags: ignoreversion recursesubdirs createallsubdirs
Source: "{#StageDir}\yt-dlp.exe"; DestDir: "{app}\runtime"; Flags: ignoreversion
Source: "{#StageDir}\ffmpeg.exe"; DestDir: "{app}\runtime"; Flags: ignoreversion

[Icons]
Name: "{group}\AD-DM"; Filename: "{app}\AD-DM.exe"
Name: "{group}\{cm:UninstallProgram,AD-DM}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\AD-DM"; Filename: "{app}\AD-DM.exe"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\Classes\addm"; ValueType: string; ValueName: ""; ValueData: "URL:AD-DM Download Protocol"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\addm"; ValueType: string; ValueName: "URL Protocol"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\addm\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: """{app}\AD-DM.exe"",0"
Root: HKCU; Subkey: "Software\Classes\addm\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\AD-DM.exe"" ""%1"""

[Run]
Filename: "{app}\AD-DM.exe"; Description: "{cm:LaunchProgram,AD-DM}"; Flags: nowait postinstall skipifsilent
