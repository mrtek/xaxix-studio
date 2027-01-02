# ==============================================================================
# XAXiX Studio — Release Packaging Script
# Builds NSIS installer and publishes it to releases/XAXiX_Studio_v<version>.exe
# ==============================================================================

$ErrorActionPreference = "Stop"
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8

$rootDir = Split-Path -Parent $PSScriptRoot
Set-Location $rootDir

Write-Host "==========================================================" -ForegroundColor DarkYellow
Write-Host " [XAXiX Studio] Запуск сборки релиза NSIS" -ForegroundColor Yellow
Write-Host "==========================================================" -ForegroundColor DarkYellow

# 1. Чтение версии из tauri.conf.json
$tauriConfigPath = Join-Path $rootDir "src-tauri\tauri.conf.json"
if (-not (Test-Path $tauriConfigPath)) {
    Write-Error "Файл конфигурации не найден: $tauriConfigPath"
}

$tauriConfig = Get-Content $tauriConfigPath -Raw -Encoding UTF8 | ConvertFrom-Json
$semver = $tauriConfig.version
if (-not $semver) {
    Write-Error "Не удалось прочитать поле 'version' из $tauriConfigPath"
}

# Преобразование SemVer в формат имени файла:
# - Для beta-сборок (например 0.0.96-beta, 0.1.0-beta, 0.1.1-beta) PATCH форматируется двумя цифрами (00..99):
#   0.0.96-beta -> 0.0.96_beta, 0.1.0-beta -> 0.1.00_beta, 0.1.1-beta -> 0.1.01_beta
# - Для остальных стадий дефис '-' просто заменяется на подчёркивание '_'
if ($semver -match '^(\d+)\.(\d+)\.(\d+)-beta$') {
    $major = $Matches[1]
    $minor = $Matches[2]
    $patchPadded = ([int]$Matches[3]).ToString("D2")
    $releaseTag = "$major.$minor.${patchPadded}_beta"
} else {
    $releaseTag = $semver.Replace("-", "_")
}
$targetFileName = "XAXiX_Studio_v$releaseTag.exe"
$releasesDir = Join-Path $rootDir "releases"

if (-not (Test-Path $releasesDir)) {
    New-Item -ItemType Directory -Path $releasesDir -Force | Out-Null
}

$destinationPath = Join-Path $releasesDir $targetFileName

if (Test-Path $destinationPath) {
    Write-Host "[ВНИМАНИЕ] Файл $targetFileName уже существует в releases/!" -ForegroundColor Yellow
    Write-Host "            Согласно правилу 04-release-versioning.md при каждой новой компиляции версия должна быть повышена (например, PATCH +1)." -ForegroundColor DarkYellow
}

Write-Host "Текущая SemVer версия: " -NoNewline
Write-Host $semver -ForegroundColor Cyan
Write-Host "Целевой инсталлятор:   " -NoNewline
Write-Host $targetFileName -ForegroundColor Green
Write-Host "Папка назначения:      " -NoNewline
Write-Host $releasesDir -ForegroundColor DarkGray
Write-Host "----------------------------------------------------------"

# 2. Запуск сборки через tauri build (строго без dev/qa-api features!)
Write-Host "Запуск: npx tauri build --bundles nsis -- --no-default-features ..." -ForegroundColor Yellow
& npx tauri build --bundles nsis -- --no-default-features

if ($LASTEXITCODE -ne 0) {
    Write-Error "Ошибка сборки Tauri (код возврата: $LASTEXITCODE)"
}

# 3. Поиск собранного NSIS инсталлятора
$nsisDir = Join-Path $rootDir "src-tauri\target\release\bundle\nsis"
if (-not (Test-Path $nsisDir)) {
    Write-Error "Каталог с готовым бандлом не найден: $nsisDir"
}

$installerCandidates = Get-ChildItem -Path $nsisDir -Filter "*.exe" | Where-Object { $_.Name -like "*setup*.exe" -or $_.Name -like "*.exe" } | Sort-Object LastWriteTime -Descending

if (-not $installerCandidates -or $installerCandidates.Count -eq 0) {
    Write-Error "Не найден собранный .exe инсталлятор в $nsisDir"
}

$sourceInstaller = $installerCandidates[0]
Write-Host "Найден собранный установщик: $($sourceInstaller.FullName)" -ForegroundColor DarkGray

# 4. Копирование и переименование в releases/
Copy-Item -Path $sourceInstaller.FullName -Destination $destinationPath -Force

if (-not (Test-Path $destinationPath)) {
    Write-Error "Не удалось скопировать готовый инсталлятор в $destinationPath"
}

$finalFile = Get-Item $destinationPath
$sizeMb = [math]::Round($finalFile.Length / 1MB, 2)

Write-Host "==========================================================" -ForegroundColor Green
Write-Host " [УСПЕХ] Релизный инсталлятор успешно собран!" -ForegroundColor Green
Write-Host " Путь к файлу: $destinationPath" -ForegroundColor White
Write-Host " Размер файла: $sizeMb MB ($($finalFile.Length) байт)" -ForegroundColor Cyan
Write-Host " Версия:       $semver ($targetFileName)" -ForegroundColor Yellow
Write-Host "==========================================================" -ForegroundColor Green
