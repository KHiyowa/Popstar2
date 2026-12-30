; Built with Inno Setup 6 from the same staging directory as the portable ZIP.
[Setup]
; popstar has its own AppId so Kikyo2 installations are never upgraded or removed.
AppId=popstar
AppName=Popstar
AppVersion=0.1.7
AppPublisher=forestail
AppPublisherURL=https://github.com/forestail/Kikyo2
DefaultDirName={localappdata}\Programs\popstar
DefaultGroupName=Popstar
PrivilegesRequired=lowest
UninstallDisplayIcon={app}\popstar.exe
CloseApplications=no
SetupIconFile=..\crates\kikyo\assets\kikyo2.ico
OutputBaseFilename={#SetupName}
OutputDir={#SetupOutput}
Compression=lzma2
SolidCompression=yes

[Files]
Source: "{#Stage}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{autoprograms}\Popstar"; Filename: "{app}\popstar.exe"
Name: "{autoprograms}\Popstar settings"; Filename: "{app}\popstar.exe"; Parameters: "--settings"
