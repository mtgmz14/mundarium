; Installer of Mundarium for Inno Setup 6.7.
;   iscc /DVersion=1.0.0 /DSource=dist\win packaging\windows\mundarium.iss
; Source is a folder with mundarium.exe and the texts; the finished installer goes to dist\.

#ifndef Version
  #define Version "0.0.0"
#endif
#ifndef Source
  #define Source "..\..\dist\win"
#endif

[Setup]
AppId={{6E2B1D0C-3B0E-4C55-9E53-0F6C2A7D4B18}
AppName=Mundarium
AppVersion={#Version}
AppVerName=Mundarium {#Version}
AppPublisher=mtgmz14
AppPublisherURL=https://github.com/mtgmz14/mundarium
AppSupportURL=https://github.com/mtgmz14/mundarium/issues
VersionInfoVersion={#GetVersionNumbersString(Source + "\mundarium.exe")}
; Installs for the person who runs it, without administrator rights. Those who want it for everybody can choose so.
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog commandline
DefaultDirName={autopf}\Mundarium
DefaultGroupName=Mundarium
DisableProgramGroupPage=yes
UninstallDisplayIcon={app}\mundarium.exe
UninstallDisplayName=Mundarium
LicenseFile={#Source}\LICENSE.txt
OutputDir=..\..\dist
OutputBaseFilename=mundarium-{#Version}-windows-x64-setup
SetupIconFile=..\..\assets\icon\mundarium.ico
WizardStyle=modern dynamic
WizardSmallImageFile=..\..\assets\icon\mundarium-256.png
WizardImageFile=side.png
Compression=lzma2/max
SolidCompression=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.17763
CloseApplications=yes
ShowLanguageDialog=auto

[Languages]
Name: "pl"; MessagesFile: "compiler:Languages\Polish.isl"
Name: "en"; MessagesFile: "compiler:Default.isl"

[CustomMessages]
pl.KeepWorlds=Czy usunąć także zapisane światy i ustawienia?
en.KeepWorlds=Remove your saved worlds and settings as well?

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"

[Files]
Source: "{#Source}\mundarium.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Source}\*.txt"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\Mundarium"; Filename: "{app}\mundarium.exe"
Name: "{autodesktop}\Mundarium"; Filename: "{app}\mundarium.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\mundarium.exe"; Description: "{cm:LaunchProgram,Mundarium}"; Flags: nowait postinstall skipifsilent

[Code]
{ Worlds are years of somebody's evenings: they stay unless the person says otherwise. A silent removal never asks and never deletes them. }
procedure CurUninstallStepChanged(Step: TUninstallStep);
var
  Worlds: String;
begin
  Worlds := ExpandConstant('{userappdata}\Mundarium');
  if (Step = usPostUninstall) and DirExists(Worlds) and not UninstallSilent() then
    if MsgBox(ExpandConstant('{cm:KeepWorlds}'), mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES then
      DelTree(Worlds, True, True, True);
end;
