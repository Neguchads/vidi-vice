# worldsmith by worldsmithh and the worldsmith contributors (GPL-3.0-or-later); see NOTICE.md.
[CmdletBinding()]
param(
    [Parameter(Position = 0)]
    [string] $LauncherPath,
    [switch] $WhatIf
)

$ErrorActionPreference = 'Stop'

function Add-LauncherCandidate {
    param([string] $Path, [string] $Label)
    if (-not $Path -or -not (Test-Path -LiteralPath $Path -PathType Container)) { return }
    $resolved = (Resolve-Path -LiteralPath $Path).Path.TrimEnd('\')
    if (-not ($script:candidates | Where-Object { $_.Path -ieq $resolved })) {
        $script:candidates += [pscustomobject]@{ Path = $resolved; Label = $Label }
    }
}

function Get-ArtifactHash {
    param([string] $Path)
    (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()
}

$repoRoot = $PSScriptRoot
if ((Split-Path -Leaf $PSScriptRoot) -ieq 'tools') {
    $repoRoot = Split-Path -Parent $PSScriptRoot
}

# Prefer a DLL packaged beside this installer; otherwise use the repository's release build.
$sourceDll = Join-Path $PSScriptRoot 'worldsmith.dll'
$bundledRelease = Test-Path -LiteralPath $sourceDll -PathType Leaf
if (-not $bundledRelease) {
    $sourceDll = Join-Path $repoRoot 'target\release\worldsmith.dll'
}
if (-not (Test-Path -LiteralPath $sourceDll -PathType Leaf)) {
    throw "worldsmith.dll não encontrado. Extraia o pacote de release ou rode cargo build --release --locked."
}

$sourceCore = $null
if ($bundledRelease) {
    foreach ($candidate in @(
        (Join-Path $PSScriptRoot 'worldsmith\worldsmith_core.dll'),
        (Join-Path $PSScriptRoot 'worldsmith_core.dll')
    )) {
        if (Test-Path -LiteralPath $candidate -PathType Leaf) { $sourceCore = $candidate; break }
    }
} else {
    $candidate = Join-Path $repoRoot 'target\release\worldsmith_core.dll'
    if (Test-Path -LiteralPath $candidate -PathType Leaf) { $sourceCore = $candidate }
}
if (-not $bundledRelease -and -not $sourceCore) {
    throw 'Build-fonte incompleto: worldsmith_core.dll não encontrado em target\release.'
}

if ((Get-Item -LiteralPath $sourceDll).Length -eq 0) { throw 'worldsmith.dll está vazio.' }
if ($sourceCore -and (Get-Item -LiteralPath $sourceCore).Length -eq 0) { throw 'worldsmith_core.dll está vazio.' }
$sourceDllHash = Get-ArtifactHash $sourceDll
$sourceCoreHash = if ($sourceCore) { Get-ArtifactHash $sourceCore } else { $null }

if (-not $LauncherPath) {
    $script:candidates = @()
    if ($env:DARNER_HOME) { Add-LauncherCandidate $env:DARNER_HOME 'Darner (DARNER_HOME)' }
    if ($env:LOCALAPPDATA) {
        Add-LauncherCandidate (Join-Path $env:LOCALAPPDATA 'darner') 'Darner'
        Add-LauncherCandidate (Join-Path $env:LOCALAPPDATA 'larp') 'Larp'
        if (Test-Path -LiteralPath $env:LOCALAPPDATA -PathType Container) {
            Get-ChildItem -LiteralPath $env:LOCALAPPDATA -Directory -ErrorAction SilentlyContinue |
                Where-Object { $_.Name -like '*victory' } |
                ForEach-Object { Add-LauncherCandidate $_.FullName $_.Name }
            $side = Join-Path $env:LOCALAPPDATA 'victory-side'
            if (Test-Path -LiteralPath $side -PathType Container) {
                Get-ChildItem -LiteralPath $side -Directory -ErrorAction SilentlyContinue |
                    ForEach-Object { Add-LauncherCandidate (Join-Path $_.FullName 'victory') "VIctory fork $($_.Name)" }
            }
        }
    }
    if ($env:USERPROFILE) {
        Add-LauncherCandidate (Join-Path $env:USERPROFILE 'AppData\LocalLow\darner') 'Darner (LocalLow)'
    }

    if ($script:candidates.Count -gt 0) {
        Write-Host 'Launchers detectados:'
        for ($i = 0; $i -lt $script:candidates.Count; $i++) {
            Write-Host "  [$($i + 1)] $($script:candidates[$i].Label) — $($script:candidates[$i].Path)"
        }
        $answer = Read-Host 'Digite o número do launcher; ou cole a pasta do Vodka/outro launcher'
        if ($answer -match '^\d+$' -and [int]$answer -ge 1 -and [int]$answer -le $script:candidates.Count) {
            $LauncherPath = $script:candidates[[int]$answer - 1].Path
        } else {
            $LauncherPath = $answer.Trim().Trim([char]34)
        }
    } else {
        $LauncherPath = (Read-Host 'Cole a pasta principal do Vodka ou de outro launcher').Trim().Trim([char]34)
    }
}

if (-not $LauncherPath -or -not (Test-Path -LiteralPath $LauncherPath -PathType Container)) {
    throw "Pasta do launcher não encontrada: $LauncherPath"
}
$launcherRoot = (Resolve-Path -LiteralPath $LauncherPath).Path.TrimEnd('\')
if ((Split-Path -Leaf $launcherRoot) -ieq 'mods') {
    throw 'Informe a pasta principal do launcher; o instalador acrescenta a pasta mods.'
}

# Refuse updates while the selected launcher is running. Match by executable path, not just process name.
$knownLaunchers = @('vodka', 'vodka-launcher', 'darner', 'larp', 'victory', 'game_scarlett_master')
$running = Get-Process -Name $knownLaunchers -ErrorAction SilentlyContinue | Where-Object {
    try {
        $_.Path -and $_.Path.StartsWith($launcherRoot + '\', [System.StringComparison]::OrdinalIgnoreCase)
    } catch { $false }
}
if ($running) {
    $names = ($running | Select-Object -ExpandProperty ProcessName -Unique) -join ', '
    throw "Feche o jogo e a launcher ($names) antes de instalar."
}

$modsDir = Join-Path $launcherRoot 'mods'
$loaderDest = Join-Path $modsDir 'worldsmith.dll'
$coreDir = Join-Path $modsDir 'worldsmith'
$coreDest = Join-Path $coreDir 'worldsmith_core.dll'
$timestamp = Get-Date -Format 'yyyyMMdd-HHmmssfff'
$backupDir = Join-Path $modsDir "_backup-vidi-vice-$timestamp"
$hadLoader = Test-Path -LiteralPath $loaderDest -PathType Leaf
$hadCore = Test-Path -LiteralPath $coreDest -PathType Leaf
$hasPrevious = $hadLoader -or $hadCore

if ($WhatIf) {
    Write-Host "Plano: instalar em $modsDir; backup prévio: $(if ($hasPrevious) { $backupDir } else { '(não necessário)' }); verificar SHA-256."
    return
}

New-Item -ItemType Directory -Path $modsDir -Force | Out-Null
if ($hasPrevious) {
    New-Item -ItemType Directory -Path $backupDir -Force | Out-Null
    if ($hadLoader) { Copy-Item -LiteralPath $loaderDest -Destination (Join-Path $backupDir 'worldsmith.dll') }
    if ($hadCore) {
        $backupCoreDir = Join-Path $backupDir 'worldsmith'
        New-Item -ItemType Directory -Path $backupCoreDir -Force | Out-Null
        Copy-Item -LiteralPath $coreDest -Destination (Join-Path $backupCoreDir 'worldsmith_core.dll')
    }
    @(
        "Backup anterior ao Vidi Vice — $timestamp",
        "loader SHA-256: $(if ($hadLoader) { Get-ArtifactHash $loaderDest } else { '(ausente)' })",
        "core SHA-256: $(if ($hadCore) { Get-ArtifactHash $coreDest } else { '(ausente)' })",
        "novo loader SHA-256: $sourceDllHash",
        "novo core SHA-256: $(if ($sourceCoreHash) { $sourceCoreHash } else { '(embutido no loader)' })"
    ) | Set-Content -LiteralPath (Join-Path $backupDir 'manifest.txt') -Encoding UTF8
}

$loaderStage = "$loaderDest.new"
$coreStage = "$coreDest.new"
try {
    Copy-Item -LiteralPath $sourceDll -Destination $loaderStage -Force
    if ((Get-ArtifactHash $loaderStage) -ne $sourceDllHash) { throw 'Hash do loader copiado não confere.' }
    if ($sourceCore) {
        New-Item -ItemType Directory -Path $coreDir -Force | Out-Null
        Copy-Item -LiteralPath $sourceCore -Destination $coreStage -Force
        if ((Get-ArtifactHash $coreStage) -ne $sourceCoreHash) { throw 'Hash do core copiado não confere.' }
    }
    Move-Item -LiteralPath $loaderStage -Destination $loaderDest -Force
    if ($sourceCore) {
        Move-Item -LiteralPath $coreStage -Destination $coreDest -Force
    } elseif (Test-Path -LiteralPath $coreDest -PathType Leaf) {
        # A packaged release embeds the core; preserve the old external core in the backup first.
        Remove-Item -LiteralPath $coreDest -Force
    }
    if ((Get-ArtifactHash $loaderDest) -ne $sourceDllHash) { throw 'Hash do loader instalado não confere.' }
    if ($sourceCore -and (Get-ArtifactHash $coreDest) -ne $sourceCoreHash) { throw 'Hash do core instalado não confere.' }
} catch {
    $installError = $_
    $rollbackErrors = @()
    Remove-Item -LiteralPath $loaderStage, $coreStage -Force -ErrorAction SilentlyContinue
    if ($hadLoader -and (Test-Path -LiteralPath (Join-Path $backupDir 'worldsmith.dll'))) {
        try { Copy-Item -LiteralPath (Join-Path $backupDir 'worldsmith.dll') -Destination $loaderDest -Force }
        catch { $rollbackErrors += "loader restore: $($_.Exception.Message)" }
    } elseif (-not $hadLoader) {
        Remove-Item -LiteralPath $loaderDest -Force -ErrorAction SilentlyContinue
    }
    if ($hadCore -and (Test-Path -LiteralPath (Join-Path $backupDir 'worldsmith\worldsmith_core.dll'))) {
        try {
            New-Item -ItemType Directory -Path $coreDir -Force | Out-Null
            Copy-Item -LiteralPath (Join-Path $backupDir 'worldsmith\worldsmith_core.dll') -Destination $coreDest -Force
        }
        catch { $rollbackErrors += "core restore: $($_.Exception.Message)" }
    } elseif (-not $hadCore) {
        Remove-Item -LiteralPath $coreDest -Force -ErrorAction SilentlyContinue
    }
    if ($rollbackErrors.Count -gt 0) {
        throw "A instalação falhou ($($installError.Exception.Message)) e a restauração automática encontrou erros: $($rollbackErrors -join '; '). O backup permanece em $backupDir."
    }
    throw
}

Write-Host "Instalação verificada: $loaderDest"
Write-Host "loader SHA-256: $sourceDllHash"
if ($sourceCore) { Write-Host "core SHA-256: $sourceCoreHash" }
else { Write-Host 'Core embutido no loader de release.' }
if ($hasPrevious) { Write-Host "Backup preservado: $backupDir" }
Write-Host 'Inicie o jogo e pressione F8 (ou RB + D-pad esquerda no controle).'
