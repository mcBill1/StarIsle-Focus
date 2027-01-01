[Setup]
AppId={{B64E1EC1-0CC2-4493-8A81-CC965BD60B4A}
AppName=星屿 StarIsle
AppVersion=0.2.0
VersionInfoVersion=0.2.0.0
AppPublisher=StarIsle
AppPublisherURL=https://github.com/mcBill1/StarIsle-Focus
DefaultDirName={localappdata}\Programs\StarIsle
DefaultGroupName=StarIsle
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.17763
WizardStyle=modern
DisableProgramGroupPage=yes
UninstallDisplayIcon={app}\starisle.exe
OutputDir=dist
OutputBaseFilename=StarIsle-0.2.0-Setup-x64
Compression=lzma2/max
SolidCompression=yes
CloseApplications=no
[Languages]
Name: "chinesesimplified"; MessagesFile: "compiler:Languages\ChineseSimplified.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"
[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked
[Files]
Source: "{#Program}"; DestDir: "{app}"; Flags: ignoreversion
Source: "LICENSE"; DestDir: "{app}"
[Icons]
Name: "{userprograms}\星屿 StarIsle"; Filename: "{app}\starisle.exe"
Name: "{userdesktop}\星屿 StarIsle"; Filename: "{app}\starisle.exe"; Tasks: desktopicon
[Run]
Filename: "{app}\starisle.exe"; Description: "{cm:LaunchProgram,星屿 StarIsle}"; Flags: postinstall nowait skipifsilent
[Code]
function InitializeSetup(): Boolean;
begin
  Result := FindWindowByClassName('StarIsle.Focus.App') = 0;
  if not Result then
  begin
    MsgBox('请先从托盘退出星屿。 Please exit StarIsle from the system tray.', mbInformation, MB_OK);
    Exit;
  end;
  if FileExists(ExpandConstant('{localappdata}\StarIsle\starisle.exe')) then
  begin
    Result := False;
    MsgBox('检测到旧版星屿，请先在 Windows 设置中卸载 StarIsle Focus 0.1，再运行安装程序。使用记录会保留。' + #13#10 +
      'Please uninstall StarIsle Focus 0.1 in Windows Settings first. Your data will be kept.', mbInformation, MB_OK);
  end;
end;

function InitializeUninstall(): Boolean;
begin
  Result := FindWindowByClassName('StarIsle.Focus.App') = 0;
  if not Result then
    MsgBox('请先从托盘退出星屿。 Please exit StarIsle from the system tray.', mbInformation, MB_OK);
end;
