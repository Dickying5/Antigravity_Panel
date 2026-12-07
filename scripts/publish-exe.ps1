param([switch]$UseInstallerBuild)
$ErrorActionPreference = 'Stop'
$project = Split-Path -Parent $PSScriptRoot
$target = Join-Path $project 'src-tauri\target'
$launcher = Join-Path $project 'Antigravity_Panel.exe'
$legacy = Join-Path $project 'AntigravityPanel.exe'

if (Get-Process -Name Antigravity_Panel,AntigravityPanel -ErrorAction SilentlyContinue |
    Where-Object { $_.Path -in @($launcher,$legacy) }) {
    throw 'Quit Antigravity_Panel from the tray before replacing the local executable.'
}

$built = if ($UseInstallerBuild) {
    Join-Path $target 'x86_64-pc-windows-msvc\release\Antigravity_Panel.exe'
} else {
    cargo build --release --locked --manifest-path (Join-Path $project 'src-tauri\Cargo.toml') --target-dir $target | Out-Host
    if ($LASTEXITCODE -ne 0) { throw "Cargo build failed with exit code $LASTEXITCODE." }
    Join-Path $target 'release\antigravity-panel.exe'
}
if (!(Test-Path -LiteralPath $built -PathType Leaf)) { throw "Application executable not found: $built" }

# Stage on the same volume so a failed update leaves the existing launcher in place.
$staged = Join-Path $project ('.publish-' + [Guid]::NewGuid().ToString('N') + '.tmp')
try {
    Copy-Item -LiteralPath $built -Destination $staged
    if ([IO.File]::Exists($launcher)) {
        [IO.File]::Replace($staged, $launcher, [NullString]::Value)
    } else {
        [IO.File]::Move($staged, $launcher)
    }
} finally {
    if (Test-Path -LiteralPath $staged) {
        Remove-Item -LiteralPath $staged
    }
}

Write-Output "Published $launcher"
