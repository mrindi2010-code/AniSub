; Instalador de AniSub (Inno Setup 6.7 o posterior). Se crea con crear.ps1.
; Guardar siempre en UTF-8 con BOM: si no, los acentos salen rotos.

#define Version GetEnv("ANISUB_VERSION")
#if Version == ""
  #define Version "0.3.0"
#endif
#ifndef Origen
  #define Origen "..\dist"
#endif

[Setup]
AppId={{6F0B7C52-3C0E-4E0B-9B5E-7A2D4C1F8E31}
AppName=AniSub
AppVersion={#Version}
AppVerName=AniSub {#Version}
AppPublisher=MrIndi
AppCopyright=© 2026 MrIndi. Apache License 2.0
VersionInfoVersion={#Version}
; Para este usuario y sin pedir permisos de administrador, como Ollama.
PrivilegesRequired=lowest
DefaultDirName={localappdata}\Programs\AniSub
DisableProgramGroupPage=yes
DisableWelcomePage=no
DisableDirPage=no
UsePreviousAppDir=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.17763
OutputDir=..\dist\instalador
OutputBaseFilename=AniSub-Setup-{#Version}
SetupIconFile=..\ui\arte\anisub.ico
UninstallDisplayIcon={app}\AniSub.exe
UninstallDisplayName=AniSub
Compression=lzma2/max
SolidCompression=yes
ChangesAssociations=yes
AppMutex=AniSub
WizardStyle=modern dark hidebevels
WizardSizePercent=120,120
WizardBackColor=#141113
WizardImageFile=arte\lateral.png
WizardSmallImageFile=arte\icono.png

[Languages]
; El primero es el que sale si Windows está en un idioma que no hay.
Name: "en"; MessagesFile: "compiler:Default.isl,idiomas\en.isl"
Name: "es"; MessagesFile: "compiler:Languages\Spanish.isl,idiomas\es.isl"
Name: "pt"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl,idiomas\pt.isl"
Name: "fr"; MessagesFile: "compiler:Languages\French.isl,idiomas\fr.isl"
Name: "de"; MessagesFile: "compiler:Languages\German.isl,idiomas\de.isl"
Name: "it"; MessagesFile: "compiler:Languages\Italian.isl,idiomas\it.isl"
Name: "ar"; MessagesFile: "compiler:Languages\Arabic.isl,idiomas\ar.isl"

[Tasks]
Name: "escritorio"; Description: "{cm:TareaEscritorio}"
Name: "plantillas"; Description: "{cm:TareaPlantillas}"

[Files]
Source: "{#Origen}\AniSub.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Origen}\data\*"; DestDir: "{app}\data"; Flags: ignoreversion recursesubdirs
Source: "{#Origen}\runtime\*.dll"; DestDir: "{app}\runtime"; Flags: ignoreversion
Source: "..\README.md"; DestDir: "{app}"; DestName: "Guide.md"; Flags: ignoreversion
Source: "..\GLOSSARIES.md"; DestDir: "{app}"; DestName: "Glossaries.md"; Flags: ignoreversion
Source: "..\README.es.md"; DestDir: "{app}"; DestName: "Guía.md"; Flags: ignoreversion
Source: "..\GLOSARIOS.md"; DestDir: "{app}"; DestName: "Glosarios.md"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}\licencias"; DestName: "LICENSE.txt"; Flags: ignoreversion
Source: "..\NOTICE"; DestDir: "{app}\licencias"; DestName: "NOTICE.txt"; Flags: ignoreversion
Source: "..\LICENCIAS_DE_TERCEROS.txt"; DestDir: "{app}\licencias"; Flags: ignoreversion

[Icons]
Name: "{userprograms}\AniSub"; Filename: "{app}\AniSub.exe"; AppUserModelID: "AniSub"
Name: "{userdesktop}\AniSub"; Filename: "{app}\AniSub.exe"; AppUserModelID: "AniSub"; Tasks: escritorio

[Registry]
Root: HKCU; Subkey: "Software\Classes\.anisub"; ValueType: string; ValueData: "AniSub.Plantilla"; Flags: uninsdeletevalue uninsdeletekeyifempty; Tasks: plantillas
Root: HKCU; Subkey: "Software\Classes\AniSub.Plantilla"; ValueType: string; ValueData: "{cm:TipoPlantilla}"; Flags: uninsdeletekey; Tasks: plantillas
Root: HKCU; Subkey: "Software\Classes\AniSub.Plantilla\DefaultIcon"; ValueType: string; ValueData: "{app}\AniSub.exe,0"; Tasks: plantillas
Root: HKCU; Subkey: "Software\Classes\AniSub.Plantilla\shell\open\command"; ValueType: string; ValueData: """{app}\AniSub.exe"" ""%1"""; Tasks: plantillas

[Run]
; La primera vez la app se abre en el idioma del instalador; si ya tiene uno elegido, lo respeta.
Filename: "{app}\AniSub.exe"; Parameters: "--idioma {language}"; Flags: runhidden
Filename: "{app}\AniSub.exe"; Description: "{cm:AbrirApp}"; Flags: postinstall nowait skipifsilent

[Code]
#include "piezas.iss"
#include "desinstalar.iss"
