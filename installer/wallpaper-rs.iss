; Per-user installer. Build it with installer\build.ps1.
#ifndef AppVersion
  #error Run installer\build.ps1, which passes the version from Cargo.toml
#endif

[Setup]
AppId={{7C1E2B54-3A0D-4F6B-9E57-51C8D2A6F0B3}
AppName=Wallpaper RS
AppVersion={#AppVersion}
AppVerName=Wallpaper RS {#AppVersion}
VersionInfoVersion={#AppVersion}
DefaultDirName={localappdata}\Programs\Wallpaper RS
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
; The desktop layers the player relies on exist since Windows 11 24H2.
MinVersion=10.0.26100
DisableWelcomePage=yes
DisableDirPage=auto
DisableProgramGroupPage=yes
DisableReadyPage=yes
CloseApplications=no
SetupIconFile={#IconFile}
UninstallDisplayIcon={app}\wallpaper-rs.exe
OutputDir=..\dist
OutputBaseFilename=WallpaperRS-Setup-{#AppVersion}
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern

; English comes with Inno Setup; the other texts are below.
[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "vi"; MessagesFile: "compiler:Default.isl"
Name: "zh"; MessagesFile: "compiler:Default.isl"

[LangOptions]
vi.LanguageName=Tiếng Việt
vi.LanguageID=$042A
zh.LanguageName=简体中文
zh.LanguageID=$0804

[Messages]
vi.SetupAppTitle=Cài đặt
vi.SetupWindowTitle=Cài đặt - %1
vi.UninstallAppTitle=Gỡ cài đặt
vi.UninstallAppFullTitle=Gỡ cài đặt %1
vi.ExitSetupTitle=Thoát cài đặt
vi.ExitSetupMessage=Chưa cài xong. Nếu thoát bây giờ, chương trình sẽ không được cài.%n%nBạn có muốn thoát không?
vi.ButtonBack=&Quay lại
vi.ButtonNext=&Tiếp tục
vi.ButtonInstall=&Cài đặt
vi.ButtonOK=OK
vi.ButtonCancel=Hủy
vi.ButtonYes=&Có
vi.ButtonNo=&Không
vi.ButtonFinish=&Hoàn tất
vi.ButtonBrowse=&Chọn...
vi.ButtonWizardBrowse=C&họn...
vi.WizardSelectDir=Chọn thư mục cài đặt
vi.SelectDirDesc=Cài [name] vào đâu?
vi.SelectDirLabel3=[name] sẽ được cài vào thư mục dưới đây.
vi.SelectDirBrowseLabel=Bấm Tiếp tục để cài vào đây, hoặc bấm Chọn để đổi thư mục.
vi.DiskSpaceMBLabel=Cần ít nhất [mb] MB dung lượng trống.
vi.DirExistsTitle=Thư mục đã tồn tại
vi.DirExists=Thư mục:%n%n%1%n%nđã tồn tại. Bạn vẫn muốn cài vào đó?
vi.WizardSelectTasks=Tùy chọn
vi.SelectTasksDesc=Bạn muốn thêm những gì?
vi.SelectTasksLabel2=Chọn các mục muốn thêm khi cài [name], rồi bấm Tiếp tục.
vi.WizardPreparing=Chuẩn bị cài đặt
vi.PreparingDesc=Đang chuẩn bị cài [name] vào máy.
vi.WizardInstalling=Đang cài đặt
vi.InstallingLabel=Vui lòng chờ trong khi [name] được cài vào máy.
vi.FinishedHeadingLabel=Đã cài xong [name]
vi.FinishedLabel=Bạn có thể mở app bằng các lối tắt vừa tạo.
vi.FinishedLabelNoIcons=Đã cài xong [name].
vi.ClickFinish=Bấm Hoàn tất để đóng cửa sổ này.
vi.StatusExtractFiles=Đang chép file...
vi.StatusCreateIcons=Đang tạo lối tắt...
vi.StatusCreateRegistryEntries=Đang lưu thiết lập...
vi.StatusSavingUninstall=Đang lưu thông tin gỡ cài đặt...
vi.StatusRunProgram=Đang hoàn tất...
vi.StatusRollback=Đang hoàn tác...
vi.WinVersionTooLowError=%1 cần Windows 11 phiên bản 24H2 trở lên.
vi.ConfirmUninstall=Bạn có chắc muốn gỡ %1 khỏi máy không?
vi.UninstallStatusLabel=Vui lòng chờ trong khi %1 được gỡ khỏi máy.
vi.UninstalledAll=Đã gỡ %1 khỏi máy.
vi.UninstalledMost=Đã gỡ %1, nhưng còn vài file không xóa được. Bạn có thể tự xóa chúng.
vi.WizardUninstalling=Đang gỡ cài đặt
vi.StatusUninstalling=Đang gỡ %1...
vi.SelectLanguageTitle=Chọn ngôn ngữ
vi.SelectLanguageLabel=Chọn ngôn ngữ dùng khi cài đặt.

zh.SetupAppTitle=安装
zh.SetupWindowTitle=安装 - %1
zh.UninstallAppTitle=卸载
zh.UninstallAppFullTitle=卸载 %1
zh.ExitSetupTitle=退出安装
zh.ExitSetupMessage=安装尚未完成。如果现在退出，程序将不会被安装。%n%n确定要退出吗？
zh.ButtonBack=上一步(&B)
zh.ButtonNext=下一步(&N)
zh.ButtonInstall=安装(&I)
zh.ButtonOK=确定
zh.ButtonCancel=取消
zh.ButtonYes=是(&Y)
zh.ButtonNo=否(&N)
zh.ButtonFinish=完成(&F)
zh.ButtonBrowse=浏览(&B)...
zh.ButtonWizardBrowse=浏览(&R)...
zh.WizardSelectDir=选择安装位置
zh.SelectDirDesc=要将 [name] 安装到哪里？
zh.SelectDirLabel3=[name] 将安装到以下文件夹。
zh.SelectDirBrowseLabel=点击“下一步”继续，或点击“浏览”选择其他文件夹。
zh.DiskSpaceMBLabel=至少需要 [mb] MB 可用空间。
zh.DirExistsTitle=文件夹已存在
zh.DirExists=文件夹：%n%n%1%n%n已存在。仍要安装到该文件夹吗？
zh.WizardSelectTasks=选项
zh.SelectTasksDesc=要添加哪些内容？
zh.SelectTasksLabel2=选择安装 [name] 时要添加的项目，然后点击“下一步”。
zh.WizardPreparing=正在准备安装
zh.PreparingDesc=正在准备将 [name] 安装到您的电脑。
zh.WizardInstalling=正在安装
zh.InstallingLabel=正在将 [name] 安装到您的电脑，请稍候。
zh.FinishedHeadingLabel=[name] 安装完成
zh.FinishedLabel=您可以通过刚创建的快捷方式打开应用。
zh.FinishedLabelNoIcons=[name] 安装完成。
zh.ClickFinish=点击“完成”关闭此窗口。
zh.StatusExtractFiles=正在复制文件...
zh.StatusCreateIcons=正在创建快捷方式...
zh.StatusCreateRegistryEntries=正在保存设置...
zh.StatusSavingUninstall=正在保存卸载信息...
zh.StatusRunProgram=正在完成安装...
zh.StatusRollback=正在撤消更改...
zh.WinVersionTooLowError=%1 需要 Windows 11 24H2 或更高版本。
zh.ConfirmUninstall=确定要从电脑中卸载 %1 吗？
zh.UninstallStatusLabel=正在从电脑中卸载 %1，请稍候。
zh.UninstalledAll=已从电脑中卸载 %1。
zh.UninstalledMost=%1 已卸载，但有些文件无法删除。您可以手动删除它们。
zh.WizardUninstalling=正在卸载
zh.StatusUninstalling=正在卸载 %1...
zh.SelectLanguageTitle=选择语言
zh.SelectLanguageLabel=选择安装时使用的语言。

[CustomMessages]
en.TaskDesktop=Create a desktop shortcut
vi.TaskDesktop=Tạo lối tắt ngoài desktop
zh.TaskDesktop=创建桌面快捷方式
en.TaskAutostart=Start with Windows
vi.TaskAutostart=Khởi động cùng Windows
zh.TaskAutostart=开机自动启动
en.OpenApp=Open Wallpaper RS
vi.OpenApp=Mở Wallpaper RS
zh.OpenApp=打开 Wallpaper RS
en.DeleteData=Also delete your settings, library list and optimized video copies?%n%nYour original pictures and videos are not deleted.
vi.DeleteData=Xóa luôn cài đặt, danh sách thư viện và các bản video đã tối ưu?%n%nẢnh và video gốc của bạn không bị xóa.
zh.DeleteData=是否同时删除设置、壁纸库列表和已优化的视频副本？%n%n您的原始图片和视频不会被删除。

[Tasks]
Name: "desktop"; Description: "{cm:TaskDesktop}"
Name: "autostart"; Description: "{cm:TaskAutostart}"; Flags: unchecked

[Files]
Source: "..\target\release\wallpaper-rs.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\release\wallpaper-ui.exe"; DestDir: "{app}"; Flags: ignoreversion

; Same names as the shortcuts the app's own settings page manages.
[Icons]
Name: "{userprograms}\Wallpaper RS"; Filename: "{app}\wallpaper-rs.exe"
Name: "{userdesktop}\Wallpaper RS"; Filename: "{app}\wallpaper-rs.exe"; Tasks: desktop

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "WallpaperRS"; ValueData: """{app}\wallpaper-rs.exe"" --tray"; Check: WantsAutostart

[Run]
Filename: "{app}\wallpaper-rs.exe"; Description: "{cm:OpenApp}"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
Type: files; Name: "{userprograms}\Wallpaper RS.lnk"
Type: files; Name: "{userdesktop}\Wallpaper RS.lnk"

[Code]
const
  WM_CLOSE = $0010;
  RunKey = 'Software\Microsoft\Windows\CurrentVersion\Run';

// Also when the app itself turned it on before, so an old path is corrected.
function WantsAutostart: Boolean;
begin
  Result := WizardIsTaskSelected('autostart') or RegValueExists(HKCU, RunKey, 'WallpaperRS');
end;

procedure CloseApp;
var
  I: Integer;
  Tray, Window: HWND;
begin
  for I := 1 to 50 do
  begin
    Tray := FindWindowByClassName('WallpaperRsTray');
    Window := FindWindowByWindowName('Wallpaper RS - Live Wallpaper');
    if (Tray = 0) and (Window = 0) then
      Break;
    if Window <> 0 then
      PostMessage(Window, WM_CLOSE, 0, 0);
    if Tray <> 0 then
      PostMessage(Tray, WM_CLOSE, 0, 0);
    Sleep(200);
  end;
  // The windows disappear shortly before the programs end.
  if I > 1 then
    Sleep(1500);
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  CloseApp;
  Result := '';
end;

// A first installation starts the app in the language chosen here.
procedure CurStepChanged(Step: TSetupStep);
var
  Data: String;
begin
  Data := ExpandConstant('{localappdata}\wallpaper-rs');
  if (Step = ssPostInstall) and not FileExists(Data + '\settings.txt') then
  begin
    ForceDirectories(Data);
    SaveStringToFile(Data + '\settings.txt', 'language=' + ActiveLanguage + #10, False);
  end;
end;

procedure CurUninstallStepChanged(Step: TUninstallStep);
var
  Data: String;
begin
  if Step = usUninstall then
  begin
    CloseApp;
    RegDeleteValue(HKCU, RunKey, 'WallpaperRS');
  end;
  if Step = usPostUninstall then
  begin
    Data := ExpandConstant('{localappdata}\wallpaper-rs');
    // Kept in a silent uninstall.
    if DirExists(Data) and not UninstallSilent and (SuppressibleMsgBox(
      CustomMessage('DeleteData'),
      mbConfirmation, MB_YESNO or MB_DEFBUTTON2, IDNO) = IDYES) then
      DelTree(Data, True, True, True);
  end;
end;
