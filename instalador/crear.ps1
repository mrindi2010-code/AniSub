# Compila AniSub y crea su instalador en dist\instalador.
# Hace falta Rust, las herramientas de C++ de Visual Studio e Inno Setup 6.7 o posterior.
param([switch]$SinCompilar)
$ErrorActionPreference = 'Stop'
$raiz = Split-Path $PSScriptRoot
Set-Location $raiz

$iscc = @("$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe", "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe") | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $iscc) { throw 'Falta Inno Setup 6: winget install JRSoftware.InnoSetup' }

if (Get-Process AniSub -ErrorAction SilentlyContinue | Where-Object Path -eq (Join-Path $raiz 'dist\AniSub.exe')) { throw 'Cierra AniSub primero: su .exe está en uso' }

if (-not $SinCompilar) {
    # Sin esto el .exe lleva dentro las carpetas de quien lo compila, con su nombre de usuario.
    # La primera opción repite .cargo\config.toml, que deja de leerse al usar esta variable.
    $casa = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { "$env:USERPROFILE\.cargo" }
    $opciones = @('-Ctarget-feature=+crt-static', '-Clink-arg=/PDBALTPATH:%_PDB%', "--remap-path-prefix=$casa=cargo", "--remap-path-prefix=$raiz=anisub")
    if ($env:CARGO_TARGET_DIR) { $opciones += "--remap-path-prefix=$env:CARGO_TARGET_DIR=target" }
    $env:CARGO_ENCODED_RUSTFLAGS = $opciones -join [char]0x1f
    cargo build --release -p anisub-app
    if ($LASTEXITCODE) { throw 'La app no compila' }
    $target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { 'target' }
    New-Item -ItemType Directory -Force dist\data | Out-Null
    Copy-Item "$target\release\anisub-app.exe" dist\AniSub.exe -Force
    Copy-Item data\* dist\data -Recurse -Force

    $exe = [Text.Encoding]::GetEncoding(28591).GetString([IO.File]::ReadAllBytes("$raiz\dist\AniSub.exe"))
    if ($exe -match [regex]::Escape($env:USERPROFILE) -or $exe -match [regex]::Escape($env:USERPROFILE.Replace('\', '/'))) { throw 'El .exe lleva dentro tu carpeta de usuario' }
}

# Las librerías de Visual C++ que pide el reconocedor de voz. Microsoft permite repartirlas así.
if (-not (Test-Path dist\runtime\vcomp140.dll)) {
    New-Item -ItemType Directory -Force dist\runtime | Out-Null
    foreach ($dll in 'msvcp140.dll', 'vcruntime140.dll', 'vcruntime140_1.dll', 'vcomp140.dll') {
        $de = Get-ChildItem "$env:ProgramFiles\Microsoft Visual Studio\*\*\VC\Redist\MSVC\*\x64\*\$dll", "${env:ProgramFiles(x86)}\Microsoft Visual Studio\*\*\VC\Redist\MSVC\*\x64\*\$dll" -ErrorAction SilentlyContinue | Select-Object -Last 1
        if (-not $de) { throw "No encuentro ${dll}: instala las herramientas de C++ de Visual Studio" }
        Copy-Item $de.FullName dist\runtime
    }
}

$env:ANISUB_VERSION = ((Select-String -Path Cargo.toml -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value)
& $iscc /Q instalador\AniSub.iss
if ($LASTEXITCODE) { throw 'Inno Setup no pudo crear el instalador' }
Get-ChildItem dist\instalador\*.exe | ForEach-Object { '{0}  {1:N1} MB' -f $_.FullName, ($_.Length / 1MB) }
