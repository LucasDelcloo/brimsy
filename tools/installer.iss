; El instalador de Brimling (Inno Setup 6.3 o más nuevo), por usuario y sin
; permisos de administrador. Lo lanza tools\package_installer.ps1.
;
; No pone nada a arrancar con Windows: eso lo pregunta Brimling en el notch.
; En silencio (winget): /VERYSILENT /SUPPRESSMSGBOXES /NORESTART

#ifndef AppVersion
  #error Falta /DAppVersion=X.Y.Z (lance tools\package_installer.ps1)
#endif
#ifndef Arch
  #error Falta /DArch=x64 o /DArch=arm64
#endif
#ifndef StageDir
  #error Falta /DStageDir=<carpeta con brimling.exe y las licencias>
#endif
#ifndef OutputDir
  #define OutputDir "..\dist"
#endif

#define Url "https://github.com/LucasDelcloo/brimling"
; El mutex de la instancia única (app/src/main.rs).
#define Mutex "Local\Brimling.Island"

[Setup]
; No cambiar nunca: es como Windows reconoce una versión ya instalada.
AppId={{6B1F0C52-9C1E-4F0B-A7F4-2D8E5B7C1A93}
AppName=Brimling
AppVersion={#AppVersion}
AppVerName=Brimling {#AppVersion}
AppPublisher=LucasDelcloo
AppPublisherURL={#Url}
AppSupportURL={#Url}/issues
AppUpdatesURL={#Url}/releases
VersionInfoVersion={#AppVersion}
DefaultDirName={localappdata}\Programs\Brimling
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
OutputDir={#OutputDir}
OutputBaseFilename=brimling-{#AppVersion}-{#Arch}-setup
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
LicenseFile={#StageDir}\LICENSE.txt
SetupIconFile=..\app\res\brimling.ico
UninstallDisplayIcon={app}\brimling.exe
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

[CustomMessages]
en.StillRunning=Brimling is still running. Close it from its tray icon and try again.
es.StillRunning=Brimling sigue en marcha. Ciérrelo desde su icono de la bandeja y vuelva a intentarlo.
nl.StillRunning=Brimling is nog actief. Sluit het via het pictogram in het systeemvak en probeer het opnieuw.
de.StillRunning=Brimling läuft noch. Beenden Sie es über das Symbol im Infobereich und versuchen Sie es erneut.
fr.StillRunning=Brimling est encore en cours d’exécution. Fermez-le depuis son icône de la zone de notification et réessayez.

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#StageDir}\brimling.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#StageDir}\LICENSE.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#StageDir}\THIRD-PARTY-LICENSES.txt"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Brimling"; Filename: "{app}\brimling.exe"
Name: "{autodesktop}\Brimling"; Filename: "{app}\brimling.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\brimling.exe"; Description: "{cm:LaunchProgram,Brimling}"; Flags: nowait postinstall skipifsilent

[Code]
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
  if not CheckForMutexes('{#Mutex}') then
    Exit;
  { Con el exe nuevo: vale también si la que corre está en otra carpeta. }
  ExtractTemporaryFile('brimling.exe');
  Exec(ExpandConstant('{tmp}\brimling.exe'), '--quit', '', SW_HIDE, ewWaitUntilTerminated, Code);
  if not Gone() then
    Result := CustomMessage('StillRunning');
end;

{ Antes de borrar nada: Brimling quita su arranque con Windows y sus hooks, y
  se cierra. Los ajustes de %APPDATA%\Brimling se quedan. }
procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  Code: Integer;
begin
  if CurUninstallStep <> usUninstall then
    Exit;
  Exec(ExpandConstant('{app}\brimling.exe'), '--uninstall', '', SW_HIDE, ewWaitUntilTerminated, Code);
  Gone();
end;
