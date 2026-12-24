[Setup]
AppId=NZN-TRIM
AppName=NZN-TRIM
AppVerName=NZN-TRIM
AppVersion=1.2.0
VersionInfoVersion=1.2.0.0
AppPublisher=NZN
DefaultDirName={localappdata}\Programs\NZN-TRIM
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
DisableProgramGroupPage=yes
WizardStyle=modern
SetupIconFile=..\assets\nzn-trim.ico
UninstallDisplayIcon={app}\NZN-TRIM.exe
OutputDir=..\dist
OutputBaseFilename=NZN-TRIM-Setup
Compression=lzma2/fast
SolidCompression=yes

[Files]
Source: "..\dist\portable\NZN-TRIM.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\bin\ffmpeg.exe"; DestDir: "{app}\bin"; Flags: ignoreversion
Source: "..\bin\ffprobe.exe"; DestDir: "{app}\bin"; Flags: ignoreversion
Source: "..\bin\*.txt"; DestDir: "{app}\bin"; Flags: ignoreversion
Source: "..\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\THIRD-PARTY-NOTICES.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\docs\*"; DestDir: "{app}\docs"; Flags: ignoreversion recursesubdirs

[Icons]
Name: "{autoprograms}\NZN-TRIM"; Filename: "{app}\NZN-TRIM.exe"; WorkingDir: "{app}"

[Run]
Filename: "{app}\NZN-TRIM.exe"; Description: "{cm:LaunchProgram,NZN-TRIM}"; Flags: nowait postinstall skipifsilent
