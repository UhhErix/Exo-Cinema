[CmdletBinding()]
param(
    [string]$TestRoot,
    [switch]$Join,
    [string]$Engine,
    [long]$AppBytes,
    [string]$Out
)
$ErrorActionPreference = 'Stop'
$here = $PSScriptRoot
$repo = Split-Path -Parent $here
$outDir = Join-Path $here 'out'
$shell = Join-Path $outDir 'ExoSetup.exe'
New-Item -ItemType Directory -Force -Path $outDir | Out-Null

if ($Join) {
    if (-not $Engine -or -not $Out) { throw '-Join needs -Engine and -Out.' }
    if (-not (Test-Path $shell)) { throw "Build the window first ($shell is missing)." }
    $target = [IO.File]::Open($Out, [IO.FileMode]::Create)
    try {
        foreach ($part in $shell, $Engine) { $source = [IO.File]::OpenRead($part); try { $source.CopyTo($target) } finally { $source.Dispose() } }
        $tail = [IO.BinaryWriter]::new($target)
        $tail.Write([uint64](Get-Item $Engine).Length)
        $tail.Write([uint64]$AppBytes)
        $tail.Write([Text.Encoding]::ASCII.GetBytes('EXOSETUP'))
        $tail.Flush()
    } finally { $target.Dispose() }
    Write-Output "Exo Cinema Setup: $Out"
    return
}

$version = (Get-Content (Join-Path $repo 'VERSION') -Raw).Trim()
if ($version -notmatch '^\d+\.\d+\.\d+$') { throw "VERSION should be X.Y.Z, not '$version'." }

$nativeUi = Join-Path $repo 'native-ui'
$env:EXO_CINEMA_SETUP_TEST_ROOT = if ($TestRoot) { [IO.Path]::GetFullPath($TestRoot).TrimEnd('\') } else { $null }
Push-Location $nativeUi
try {
    $cargoArgs = @('build', '--release', '--bin', 'exo-cinema-setup')
    if (Test-Path -LiteralPath (Join-Path $nativeUi 'Cargo.lock')) { $cargoArgs += '--locked' }
    & cargo @cargoArgs
    if ($LASTEXITCODE) { throw "cargo build --release --bin exo-cinema-setup failed ($LASTEXITCODE)." }
} finally {
    Pop-Location
}
$cargoTargetDir = if (-not [string]::IsNullOrWhiteSpace($env:CARGO_TARGET_DIR)) { $env:CARGO_TARGET_DIR } else { Join-Path $nativeUi 'target' }
$built = Join-Path $cargoTargetDir 'release\exo-cinema-setup.exe'
if (-not (Test-Path -LiteralPath $built)) { throw "Built Setup window not found at $built." }
Copy-Item -LiteralPath $built -Destination $shell -Force
Write-Output "Exo Cinema Setup window: $shell"
