#ifndef MyAppVersion
  #define MyAppVersion "1.1.0"
#endif

[Setup]
AppId={{9B7E3C4F-5A12-4E8D-B2C1-4F90E1A8D321}
AppName=HZFlow
AppVersion={#MyAppVersion}
AppPublisher=HZFlow
AppPublisherURL=https://github.com/HORAZ1945/HZflow
DefaultDirName={autopf}\HZFlow
DefaultGroupName=HZFlow
DisableProgramGroupPage=yes
OutputDir=..\dist
OutputBaseFilename=HZFlow-Setup
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
Uninstallable=yes
UninstallDisplayName=HZFlow
UninstallDisplayIcon={app}\HZFlow.exe
#if FileExists("..\assets\hzflow.ico")
SetupIconFile=..\assets\hzflow.ico
#endif

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"
Name: "startup"; Description: "Run HZFlow automatically when Windows starts"; GroupDescription: "Startup:"

[Files]
Source: "..\dist\HZFlow-Portable\HZFlow.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\dist\HZFlow-Portable\tinyasr.dll"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\dist\HZFlow-Portable\models\*"; DestDir: "{app}\models"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{group}\HZFlow"; Filename: "{app}\HZFlow.exe"
Name: "{group}\Uninstall HZFlow"; Filename: "{uninstallexe}"
Name: "{autodesktop}\HZFlow"; Filename: "{app}\HZFlow.exe"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "HZFlow"; ValueData: """{app}\HZFlow.exe"""; Flags: uninsdeletevalue; Tasks: startup

[Run]
Filename: "{app}\HZFlow.exe"; Description: "{cm:LaunchProgram,HZFlow}"; Flags: nowait postinstall skipifsilent
