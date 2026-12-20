$ErrorActionPreference = 'Stop'

$repoRoot = Split-Path -Parent $PSScriptRoot
Set-Location $repoRoot

$cargoToml = Get-Content (Join-Path $repoRoot 'Cargo.toml') -Raw
if ($cargoToml -match '(?m)^version\s*=\s*"([^"]+)"') {
    $appVersion = $Matches[1]
} else {
    throw 'No se pudo leer la versión desde Cargo.toml.'
}

Write-Host "[1/2] Compilando Agent Hub v$appVersion en modo release..." -ForegroundColor Cyan
cargo build --release

$isccCandidates = @(
    (Get-Command iscc.exe -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Source -ErrorAction SilentlyContinue),
    (Join-Path $env:LOCALAPPDATA 'Programs\Inno Setup 6\ISCC.exe'),
    'C:\Program Files (x86)\Inno Setup 6\ISCC.exe',
    'C:\Program Files\Inno Setup 6\ISCC.exe'
) | Where-Object { $_ -and (Test-Path $_) }

$iscc = $isccCandidates | Select-Object -First 1
if (-not $iscc) {
    throw 'No se encontró Inno Setup 6 (ISCC.exe). Instálalo con: winget install JRSoftware.InnoSetup'
}

Write-Host "[2/2] Generando instalador v$appVersion con $iscc..." -ForegroundColor Cyan
& $iscc "/DMyAppVersion=$appVersion" (Join-Path $PSScriptRoot 'agent-hub.iss')

$output = Join-Path $repoRoot "dist\AgentHub-Setup-$appVersion.exe"
if (Test-Path $output) {
    $sizeMb = [Math]::Round((Get-Item $output).Length / 1MB, 2)
    Write-Host "Instalador generado: $output ($sizeMb MB)" -ForegroundColor Green
}
