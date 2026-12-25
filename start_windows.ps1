$ErrorActionPreference = "Stop"

$ScriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
Set-Location $ScriptDir

Write-Host "==========================================" -ForegroundColor Cyan
Write-Host "  Android Debloat Studio - Launcher" -ForegroundColor Cyan
Write-Host "==========================================" -ForegroundColor Cyan

function Find-Adb {
    if (Get-Command adb.exe -ErrorAction SilentlyContinue) {
        return $true
    }
    $candidates = @(
        (Join-Path $ScriptDir "platform-tools\adb.exe"),
        (Join-Path $env:LOCALAPPDATA "Android\Sdk\platform-tools\adb.exe")
    )
    foreach ($c in $candidates) {
        if (Test-Path $c) {
            $dir = Split-Path -Parent $c
            $env:PATH = "$dir;$env:PATH"
            return $true
        }
    }
    return $false
}

if (-not (Find-Adb)) {
    Write-Host "[!] ADB (platform-tools) не найден. Скачиваю с официального сайта Google..." -ForegroundColor Yellow
    $zipPath = Join-Path $env:TEMP "platform-tools-latest-windows.zip"
    Invoke-WebRequest -Uri "https://dl.google.com/android/repository/platform-tools-latest-windows.zip" -OutFile $zipPath
    Expand-Archive -Path $zipPath -DestinationPath $ScriptDir -Force
    Remove-Item $zipPath -Force -ErrorAction SilentlyContinue
    if (Find-Adb) {
        Write-Host "[OK] ADB распакован в $ScriptDir\platform-tools\adb.exe" -ForegroundColor Green
    }
}

$cargoBinDir = Join-Path $env:USERPROFILE ".cargo\bin"
if ((Test-Path (Join-Path $cargoBinDir "cargo.exe")) -and -not (Get-Command cargo.exe -ErrorAction SilentlyContinue)) {
    $env:PATH = "$cargoBinDir;$env:PATH"
}

if (-not (Get-Command cargo.exe -ErrorAction SilentlyContinue)) {
    Write-Host ""
    Write-Host "[!] Rust (cargo) не установлен." -ForegroundColor Yellow
    Write-Host "    Для запуска из исходного кода на Windows нужен Rust (https://rustup.rs)"
    Write-Host "    и C++ Build Tools (Visual Studio Build Tools)."
    $answer = Read-Host "Скачать и запустить установщик rustup-init.exe сейчас? [y/N]"
    if ($answer -match "^[yYдД]") {
        $rustupExe = Join-Path $env:TEMP "rustup-init.exe"
        Invoke-WebRequest -Uri "https://win.rustup.rs/x86_64" -OutFile $rustupExe
        & $rustupExe -y
        Remove-Item $rustupExe -Force -ErrorAction SilentlyContinue
        $env:PATH = "$cargoBinDir;$env:PATH"
    } else {
        Write-Host "Установите Rust с https://rustup.rs или скачайте готовый .exe из GitHub Releases."
        exit 1
    }
}

Write-Host "[*] Сборка и запуск Android Debloat Studio..." -ForegroundColor Cyan
cargo run --release --locked -p uad-gui
