; Instalador de RH Salud (Inno Setup).
; La versión la pasa el workflow de release: ISCC /DMyAppVersion=0.1.0
#ifndef MyAppVersion
  #define MyAppVersion "0.1.0"
#endif

#define MyAppName "RH Salud"
#define MyAppExeName "rh-salud.exe"
#define MyAppPublisher "William Jiménez Puentes"

[Setup]
AppId={{7B4E2C91-5A3D-4E8F-9C1B-2D6A8F0E4B57}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppPublisher={#MyAppPublisher}
DefaultDirName={autopf}\{#MyAppName}
DefaultGroupName={#MyAppName}
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
OutputDir=..\dist-installer
OutputBaseFilename=RH-Salud-v{#MyAppVersion}-instalador
SetupIconFile=..\assets\rh-salud.ico
UninstallDisplayIcon={app}\{#MyAppExeName}
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
ArchitecturesInstallIn64BitMode=x64compatible
UninstallDisplayName={#MyAppName}

[Languages]
Name: "spanish"; MessagesFile: "compiler:Languages\Spanish.isl"

[Tasks]
Name: "desktopicon"; Description: "Crear acceso directo en el Escritorio"; GroupDescription: "Accesos directos:"; Flags: unchecked

[Files]
Source: "..\target\release\{#MyAppExeName}"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\CHANGELOG.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\{#MyAppExeName}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\{#MyAppExeName}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "Abrir {#MyAppName} ahora"; Flags: nowait postinstall skipifsilent

; Los datos del usuario (base SQLite, copias y configuración) viven fuera de
; la carpeta de instalación, en AppData, y no se borran al desinstalar ni al
; actualizar: son la plantilla real del usuario.
