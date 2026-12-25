; Instalador de AniSub (Inno Setup 6.7 o posterior). Se crea con crear.ps1.
; Guardar siempre en UTF-8 con BOM: si no, los acentos salen rotos.

#define Version GetEnv("ANISUB_VERSION")
#if Version == ""
  #define Version "0.1.0"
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
AppCopyright=© 2026 MrIndi. Licencia Apache 2.0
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
OutputBaseFilename=AniSub-Instalador-{#Version}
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
Name: "es"; MessagesFile: "compiler:Languages\Spanish.isl"

[Messages]
ClickNext=Pulsa Siguiente para continuar o Cancelar para salir.
WizardSelectDir=Dónde instalarlo
SelectDirDesc=La carpeta que viene puesta sirve casi siempre.
SelectDirLabel3=AniSub se instalará en esta carpeta.
SelectDirBrowseLabel=Pulsa Siguiente para seguir. Para elegir otra carpeta, pulsa Examinar.
DiskSpaceMBLabel=El programa ocupa [mb] MB. Lo que se descarga después se elige en la página siguiente.
DirExists=La carpeta:%n%n%1%n%nya existe. ¿Instalar AniSub ahí?
WizardSelectTasks=Los últimos detalles
SelectTasksDesc=Se pueden cambiar cuando quieras.
SelectTasksLabel2=Marca lo que quieras y pulsa Siguiente.
WizardReady=Todo listo
ReadyLabel1=Esto es lo que se va a hacer.
ReadyLabel2a=Pulsa Instalar para empezar, o Atrás para cambiar algo.
ReadyLabel2b=Pulsa Instalar para empezar.
InstallingLabel=Copiando AniSub…
ExitSetupMessage=AniSub todavía no está instalado.%n%n¿Salir de todos modos?
UninstallStatusLabel=Espera un momento mientras se quita AniSub.
WelcomeLabel1=Vamos a instalar AniSub
WelcomeLabel2=AniSub traduce los subtítulos de tus animes en tu propio PC, sin subir nada a internet.%n%nEl instalador también descarga lo que necesita para funcionar: tú eliges qué. Lo que ya tengas no se vuelve a bajar.%n%nNo hace falta ser administrador.
FinishedHeadingLabel=AniSub ya está listo
FinishedLabel=Suelta la carpeta de un anime en la ventana y pulsa Traducir.
FinishedLabelNoIcons=Suelta la carpeta de un anime en la ventana y pulsa Traducir.
ClickFinish=Pulsa Finalizar para cerrar.
SetupAppRunningError=AniSub está abierto.%n%nCiérralo y pulsa Aceptar para seguir, o Cancelar para salir.
UninstallAppRunningError=AniSub está abierto.%n%nCiérralo y pulsa Aceptar para seguir, o Cancelar para salir.
ConfirmUninstall=¿Desinstalar AniSub ahora?
UninstalledAll=AniSub se ha desinstalado.
UninstalledMost=AniSub se ha desinstalado, pero algo no se pudo borrar. Puedes quitarlo a mano.

[Tasks]
Name: "escritorio"; Description: "Poner un acceso directo en el escritorio"
Name: "plantillas"; Description: "Abrir las plantillas .anisub con doble clic"

[Files]
Source: "{#Origen}\AniSub.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Origen}\data\*"; DestDir: "{app}\data"; Flags: ignoreversion recursesubdirs
Source: "{#Origen}\runtime\*.dll"; DestDir: "{app}\runtime"; Flags: ignoreversion
Source: "..\README.md"; DestDir: "{app}"; DestName: "Guía.md"; Flags: ignoreversion
Source: "..\GLOSARIOS.md"; DestDir: "{app}"; DestName: "Glosarios.md"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}\licencias"; DestName: "LICENSE.txt"; Flags: ignoreversion
Source: "..\NOTICE"; DestDir: "{app}\licencias"; DestName: "NOTICE.txt"; Flags: ignoreversion
Source: "..\LICENCIAS_DE_TERCEROS.txt"; DestDir: "{app}\licencias"; Flags: ignoreversion

[Icons]
Name: "{userprograms}\AniSub"; Filename: "{app}\AniSub.exe"; AppUserModelID: "AniSub"
Name: "{userdesktop}\AniSub"; Filename: "{app}\AniSub.exe"; AppUserModelID: "AniSub"; Tasks: escritorio

[Registry]
Root: HKCU; Subkey: "Software\Classes\.anisub"; ValueType: string; ValueData: "AniSub.Plantilla"; Flags: uninsdeletevalue uninsdeletekeyifempty; Tasks: plantillas
Root: HKCU; Subkey: "Software\Classes\AniSub.Plantilla"; ValueType: string; ValueData: "Plantilla de AniSub"; Flags: uninsdeletekey; Tasks: plantillas
Root: HKCU; Subkey: "Software\Classes\AniSub.Plantilla\DefaultIcon"; ValueType: string; ValueData: "{app}\AniSub.exe,0"; Tasks: plantillas
Root: HKCU; Subkey: "Software\Classes\AniSub.Plantilla\shell\open\command"; ValueType: string; ValueData: """{app}\AniSub.exe"" ""%1"""; Tasks: plantillas

[Run]
Filename: "{app}\AniSub.exe"; Description: "Abrir AniSub"; Flags: postinstall nowait skipifsilent

[Code]
#include "piezas.iss"
#include "desinstalar.iss"
