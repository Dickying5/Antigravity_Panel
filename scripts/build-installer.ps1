param(
    [string]$Repository = $env:ANTIGRAVITY_PANEL_REPOSITORY,
    [switch]$ValidateOnly
)
$ErrorActionPreference = 'Stop'
$project = Split-Path -Parent $PSScriptRoot
$config = Get-Content -LiteralPath (Join-Path $project 'src-tauri\tauri.conf.json') -Raw | ConvertFrom-Json
$manifest = Join-Path $project 'src-tauri\Cargo.toml'
$npm = Get-Content -LiteralPath (Join-Path $project 'package.json') -Raw | ConvertFrom-Json
$metadata = cargo metadata --locked --offline --no-deps --format-version 1 --manifest-path $manifest
if ($LASTEXITCODE -ne 0) { throw 'Cargo could not read the application manifest.' }
$cargoPackage = @((($metadata -join "`n") | ConvertFrom-Json).packages |
    Where-Object { [IO.Path]::GetFullPath($_.manifest_path) -eq $manifest })
if ($cargoPackage.Count -ne 1) { throw 'Could not identify the application package in Cargo metadata.' }
$cargoVersion = $cargoPackage[0].version
if (!$config.version -or $config.version -cne $npm.version -or $config.version -cne $cargoVersion) {
    throw "Version mismatch: Tauri=$($config.version), Cargo=$cargoVersion, npm=$($npm.version)."
}
if ($Repository -and $Repository -notmatch '^[A-Za-z0-9][A-Za-z0-9-]*/[A-Za-z0-9_][A-Za-z0-9_.-]*$') {
    throw 'Repository must be in OWNER/REPOSITORY form.'
}
if ($ValidateOnly) {
    Write-Output "Tauri, Cargo, and npm versions match: $cargoVersion"
    return
}
$env:ANTIGRAVITY_PANEL_REPOSITORY = $Repository
Push-Location -LiteralPath $project
try {
    npm run tauri -- build --ci --bundles nsis --target x86_64-pc-windows-msvc
    if ($LASTEXITCODE -ne 0) { throw 'Tauri installer build failed.' }
    $target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $project 'src-tauri\target' }
    $bundle = Join-Path $target 'x86_64-pc-windows-msvc\release\bundle\nsis'
    $source = Join-Path $bundle ("Antigravity_Panel_" + $config.version + "_x64-setup.exe")
    if (!(Test-Path -LiteralPath $source -PathType Leaf)) { throw "Expected NSIS installer not found: $source" }
    $dist = Join-Path $project 'dist'
    [void](New-Item -Path $dist -ItemType Directory -Force)
    $output = Join-Path $dist 'Antigravity_Panel_Setup.exe'
    Copy-Item -LiteralPath $source -Destination $output -Force
    $hash = [Security.Cryptography.SHA256]::Create()
    $file = [IO.File]::OpenRead($output)
    try {
        $sha = [BitConverter]::ToString($hash.ComputeHash($file)).Replace('-', '').ToLowerInvariant()
    } finally {
        $file.Dispose()
        $hash.Dispose()
    }
    Set-Content -LiteralPath (Join-Path $dist 'SHA256SUMS.txt') -Value "$sha  Antigravity_Panel_Setup.exe" -Encoding ASCII
    Write-Output "Installer: $output"
} finally {
    Pop-Location
}
