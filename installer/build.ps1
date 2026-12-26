# Builds the app and packs it into dist\WallpaperRS-Setup-<version>.exe
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"
$version = [regex]::Match((Get-Content "$root\Cargo.toml" -Raw), '(?m)^version = "([^"]+)"').Groups[1].Value
$iscc = "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe", "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe" |
    Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $iscc) { throw 'Inno Setup 6 is missing: winget install JRSoftware.InnoSetup' }

Push-Location $root
try {
    # Keeps the builder's folder names out of the published programs.
    $flags = "$env:USERPROFILE=~", "$root=wallpaper-rs" | ForEach-Object { "'--remap-path-prefix=$_'" }
    cargo build --release --quiet --config "target.x86_64-pc-windows-msvc.rustflags=[$($flags -join ',')]"
    if ($LASTEXITCODE) { throw 'cargo build failed (is the app still running from target\release?)' }
    # The build script makes the icon; take the newest one.
    $icon = Get-ChildItem target\release\build -Recurse -Filter app.ico | Sort-Object LastWriteTime | Select-Object -Last 1
    & $iscc /Qp "/DAppVersion=$version" "/DIconFile=$($icon.FullName)" installer\wallpaper-rs.iss
    if ($LASTEXITCODE) { throw 'ISCC failed' }
    Get-Item "dist\WallpaperRS-Setup-$version.exe" | Select-Object FullName, Length
} finally { Pop-Location }
