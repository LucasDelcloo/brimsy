; El instalador de Brimsy (Inno Setup 6.3 o más nuevo), por usuario y sin
; permisos de administrador. Lo lanza tools\package_installer.ps1.
;
; No pone nada a arrancar con Windows: eso lo pregunta Brimsy en el notch.
; En silencio (winget): /VERYSILENT /SUPPRESSMSGBOXES /NORESTART
; El botón de actualizar (app/src/services/updater.rs) añade /RELAUNCH=1, que
; vuelve a abrir Brimsy al acabar, y con una copia suelta /PORTABLE=1, que solo
; cambia los archivos: sin desinstalador ni menú Inicio.

#ifndef AppVersion
  #error Falta /DAppVersion=X.Y.Z (lance tools\package_installer.ps1)
#endif
#ifndef Arch
  #error Falta /DArch=x64 o /DArch=arm64
#endif
#ifndef StageDir
  #error Falta /DStageDir=<carpeta con brimsy.exe y las licencias>
#endif
#ifndef OutputDir
  #define OutputDir "..\dist"
#endif

#define Url "https://github.com/LucasDelcloo/brimsy"
; El mutex de la instancia única (app/src/main.rs).
#define Mutex "Local\Brimsy.Island"

[Setup]
; No cambiar nunca: es como Windows reconoce una versión ya instalada.
AppId={{6B1F0C52-9C1E-4F0B-A7F4-2D8E5B7C1A93}
AppName=Brimsy
AppVersion={#AppVersion}
AppVerName=Brimsy {#AppVersion}
AppPublisher=LucasDelcloo
AppPublisherURL={#Url}
AppSupportURL={#Url}/issues
AppUpdatesURL={#Url}/releases
VersionInfoVersion={#AppVersion}
DefaultDirName={localappdata}\Programs\Brimsy
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
#if Arch == "arm64"
ArchitecturesAllowed=arm64
ArchitecturesInstallIn64BitMode=arm64
#else
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
#endif
MinVersion=10.0
Uninstallable=not Portable
OutputDir={#OutputDir}
OutputBaseFilename=brimsy-{#AppVersion}-{#Arch}-setup
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
LicenseFile={#StageDir}\LICENSE.txt
SetupIconFile=..\app\res\brimsy.ico
UninstallDisplayIcon={app}\brimsy.exe
; La copia en marcha se cierra con --quit (abajo), que guarda al salir: nada
; de que el instalador la mate.
CloseApplications=no
RestartApplications=no

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "es"; MessagesFile: "compiler:Languages\Spanish.isl"
Name: "nl"; MessagesFile: "compiler:Languages\Dutch.isl"
Name: "de"; MessagesFile: "compiler:Languages\German.isl"
Name: "fr"; MessagesFile: "compiler:Languages\French.isl"
Name: "ko"; MessagesFile: "compiler:Languages\Korean.isl"

[CustomMessages]
en.StillRunning=Brimsy is still running. Close it from its tray icon and try again.
es.StillRunning=Brimsy sigue en marcha. Ciérrelo desde su icono de la bandeja y vuelva a intentarlo.
nl.StillRunning=Brimsy is nog actief. Sluit het via het pictogram in het systeemvak en probeer het opnieuw.
de.StillRunning=Brimsy läuft noch. Beenden Sie es über das Symbol im Infobereich und versuchen Sie es erneut.
fr.StillRunning=Brimsy est encore en cours d’exécution. Fermez-le depuis son icône de la zone de notification et réessayez.
ko.StillRunning=Brimsy가 아직 실행 중입니다. 트레이 아이콘에서 종료한 뒤 다시 시도하세요.

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#StageDir}\brimsy.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#StageDir}\LICENSE.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#StageDir}\THIRD-PARTY-LICENSES.txt"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Brimsy"; Filename: "{app}\brimsy.exe"; Check: not Portable
Name: "{autodesktop}\Brimsy"; Filename: "{app}\brimsy.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\brimsy.exe"; Description: "{cm:LaunchProgram,Brimsy}"; Flags: nowait postinstall skipifsilent

[Code]
var
  { Dónde está Brimsy, para volver a abrirlo; vacío si no llegó a instalarse. }
  Home: String;

function Portable(): Boolean;
begin
  Result := ExpandConstant('{param:PORTABLE|0}') = '1';
end;

{ Espera como mucho 5 s a que no quede ninguna instancia. }
function Gone(): Boolean;
var
  I: Integer;
begin
  for I := 1 to 50 do
  begin
    if not CheckForMutexes('{#Mutex}') then
      Break;
    Sleep(100);
  end;
  Result := not CheckForMutexes('{#Mutex}');
  { El exe se suelta un instante después que el mutex. }
  if Result then
    Sleep(300);
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Code: Integer;
begin
  Result := '';
  Home := ExpandConstant('{app}');
  if not CheckForMutexes('{#Mutex}') then
    Exit;
  { Con el exe nuevo: vale también si la que corre está en otra carpeta. }
  ExtractTemporaryFile('brimsy.exe');
  Exec(ExpandConstant('{tmp}\brimsy.exe'), '--quit', '', SW_HIDE, ewWaitUntilTerminated, Code);
  if not Gone() then
    Result := CustomMessage('StillRunning');
end;

{ También si algo falló a medias: quien pulsó actualizar no se queda sin él. }
procedure DeinitializeSetup();
var
  Code: Integer;
begin
  if (Home = '') or (ExpandConstant('{param:RELAUNCH|0}') <> '1') then
    Exit;
  if not CheckForMutexes('{#Mutex}') then
    Exec(Home + '\brimsy.exe', '', Home, SW_SHOWNORMAL, ewNoWait, Code);
end;

{ Antes de borrar nada: Brimsy quita su arranque con Windows y sus hooks, y
  se cierra. Los ajustes de %APPDATA%\Brimsy se quedan. }
procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  Code: Integer;
begin
  if CurUninstallStep <> usUninstall then
    Exit;
  Exec(ExpandConstant('{app}\brimsy.exe'), '--uninstall', '', SW_HIDE, ewWaitUntilTerminated, Code);
  Gone();
end;
