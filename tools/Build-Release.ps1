[CmdletBinding()]
param(
    [string]$PayloadDir,
    [string]$TestRoot,
    [string]$MakeNsis = 'C:\Program Files (x86)\NSIS\makensis.exe'
)
$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent $PSScriptRoot
$clock = [Diagnostics.Stopwatch]::StartNew()
$steps = [Collections.Generic.List[string]]::new()
function Add-StepTime([string]$Name) { $script:steps.Add(('{0} {1:n0}s' -f $Name, $script:clock.Elapsed.TotalSeconds)); $script:clock.Restart() }
$version = (Get-Content (Join-Path $repo 'VERSION') -Raw).Trim()
if ($version -notmatch '^\d+\.\d+\.\d+$') { throw "VERSION should be X.Y.Z, not '$version'." }

$whatsNewCandidates = @(
    (Join-Path $repo 'contracts\whats-new.json'),
    (Join-Path $repo 'native-ui\crates\exo-cinema-ui\assets\whats-new.json'),
    (Join-Path $repo 'native-ui\whats-new.json')
)
$whatsNewFile = $whatsNewCandidates | Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
if (-not $whatsNewFile) { throw "whats-new.json not found in any expected location ($($whatsNewCandidates -join ', '))." }
$whatsNew = @([IO.File]::ReadAllText($whatsNewFile) | ConvertFrom-Json) | Where-Object version -EQ $version | Select-Object -First 1
if (-not $whatsNew) { throw "$whatsNewFile has no entry for $version." }
if (-not (Test-Path $MakeNsis)) { throw "NSIS not found at $MakeNsis." }

$release = Join-Path $repo 'out\release'
$payload = Join-Path $release 'payload'
if (Test-Path $release) { Remove-Item -Recurse -Force $release }
New-Item -ItemType Directory -Force -Path $payload | Out-Null

if ($PayloadDir) {
    $source = (Resolve-Path -LiteralPath $PayloadDir).Path
    Write-Output "Packaging $source"
    robocopy $source $payload /MIR /XF Uninstall.exe ExoSetup.exe payload-manifest.json /XJ /NFL /NDL /NJH /NJS /NP | Out-Null
    if ($LASTEXITCODE -ge 8) { throw "Copying the payload failed ($LASTEXITCODE)." }
    $global:LASTEXITCODE = 0
} else {
    if (-not (Test-Path (Join-Path $repo 'lib\mpv\libmpv-2.dll'))) { throw 'lib\mpv\libmpv-2.dll is missing (lib\mpv\SOURCE.txt says which build to fetch).' }
    $project = Join-Path $repo 'src\ExoCinema\ExoCinema.csproj'
    $nativeUiDir = Join-Path $repo 'native-ui'
    if (-not (Test-Path (Join-Path $nativeUiDir 'Cargo.toml'))) { throw "Native Rune UI workspace not found at $nativeUiDir\Cargo.toml." }
    $publish = Join-Path $repo 'out\publish'
    if (Test-Path $publish) { Remove-Item -Recurse -Force $publish }
    dotnet clean $project -c Release -r win-x64 -p:Platform=x64 --nologo -v q
    if ($LASTEXITCODE) { throw "dotnet clean failed ($LASTEXITCODE)." }
    dotnet publish $project -c Release -r win-x64 -p:Platform=x64 --self-contained true -o $publish --nologo
    if ($LASTEXITCODE) { throw "dotnet publish failed ($LASTEXITCODE)." }
    Push-Location $nativeUiDir
    try {
        $cargoArgs = @('build', '--release', '--bin', 'exo-cinema-ui')
        if (Test-Path -LiteralPath (Join-Path $nativeUiDir 'Cargo.lock')) { $cargoArgs += '--locked' }
        & cargo @cargoArgs
        if ($LASTEXITCODE) { throw "cargo build --release --bin exo-cinema-ui failed ($LASTEXITCODE)." }
    } finally {
        Pop-Location
    }
    $cargoTargetDir = if (-not [string]::IsNullOrWhiteSpace($env:CARGO_TARGET_DIR)) { $env:CARGO_TARGET_DIR } else { Join-Path $nativeUiDir 'target' }
    $uiExe = Join-Path $cargoTargetDir 'release\exo-cinema-ui.exe'
    if (-not (Test-Path -LiteralPath $uiExe)) { throw "Built Rune UI executable not found at $uiExe." }
    Copy-Item -LiteralPath $uiExe -Destination (Join-Path $publish 'exo-cinema-ui.exe') -Force
    robocopy $publish $payload /MIR /XJ /NFL /NDL /NJH /NJS /NP | Out-Null
    if ($LASTEXITCODE -ge 8) { throw "Copying the payload failed ($LASTEXITCODE)." }
    $global:LASTEXITCODE = 0
}
. (Join-Path $PSScriptRoot 'installer\Verify-Payload.ps1') -DefinitionsOnly
Add-StepTime 'publish'
Test-ExoRequired $payload
if (Test-Path -LiteralPath (Join-Path $payload 'Shaders\exo-glass.glsl')) { throw 'Obsolete glass shader in release payload.' }
$legacyLeaks = @(Get-ChildItem -Recurse -File -Path $payload | Where-Object {
    $_.Name -like 'Microsoft.Web.WebView2*' -or $_.Name -like 'Microsoft.UI.Xaml*' -or $_.Name -like 'Microsoft.WinUI*' -or $_.Name -ieq 'WebView2Loader.dll'
})
if ($legacyLeaks.Count -gt 0) { throw "Legacy WinUI/WebView2 binaries found in release payload: $(($legacyLeaks | ForEach-Object Name) -join ', ')" }
if (Test-Path -LiteralPath (Join-Path $payload 'wwwroot')) { throw 'Legacy wwwroot directory found in release payload.' }
$global:LASTEXITCODE = 0
& (Join-Path $PSScriptRoot 'Test-ExeMetadata.ps1') -Root $payload -ExpectedVersion $version -RequireFiles @('ExoCinema.exe', 'exo-cinema-ui.exe') | Out-Null
if ($LASTEXITCODE) { throw "Test-ExeMetadata.ps1 failed ($LASTEXITCODE)." }
$null = @(Get-ExoPayloadFiles $payload)
$appBytes = (Get-ChildItem -Recurse -File $payload | Measure-Object Length -Sum).Sum
Write-Output "Payload: $([math]::Round($appBytes / 1MB, 1)) MB"

$artifacts = Join-Path $repo 'artifacts'
New-Item -ItemType Directory -Force -Path $artifacts | Out-Null
$name = if ($TestRoot) { 'ExoCinema-Setup-test.exe' } else { 'ExoCinema-Setup.exe' }
$setup = Join-Path $artifacts $name

$windowArgs = @('-NoProfile', '-File', (Join-Path $repo 'setup\build.ps1'))
if ($TestRoot) { $windowArgs += @('-TestRoot', $TestRoot) }
pwsh @windowArgs
if ($LASTEXITCODE) { throw "Setup window build failed ($LASTEXITCODE)." }
$shell = Join-Path $repo 'setup\out\ExoSetup.exe'
Add-StepTime 'window'

$engine = Join-Path $release 'ExoCinema-Engine.exe'
$defines = @("/DPAYLOAD_DIR=$payload", "/DOUTFILE=$engine", "/DPRODUCT_VERSION=$version", "/DSETUP_SHELL=$shell")
if ($TestRoot) { $defines += "/DEXO_TEST_ROOT=$([IO.Path]::GetFullPath($TestRoot).TrimEnd('\'))" }
& $MakeNsis /V2 @defines (Join-Path $PSScriptRoot 'ExoCinema.nsi')
if ($LASTEXITCODE) { throw "makensis failed ($LASTEXITCODE)." }
Add-StepTime 'engine'
$listName = if ($TestRoot) { 'payload-manifest-test.json' } else { 'payload-manifest.json' }
Copy-Item -LiteralPath (Join-Path $payload 'payload-manifest.json') -Destination (Join-Path $artifacts $listName) -Force

$appBytes = (Get-ChildItem -Recurse -File $payload | Measure-Object Length -Sum).Sum
pwsh -NoProfile -File (Join-Path $repo 'setup\build.ps1') -Join -Engine $engine -AppBytes $appBytes -Out $setup
if ($LASTEXITCODE) { throw "Joining Setup failed ($LASTEXITCODE)." }
Remove-Item $engine -Force

$hash = (Get-FileHash $setup -Algorithm SHA256).Hash.ToLowerInvariant()
[IO.File]::WriteAllText("$setup.sha256", "$hash  $name", [Text.Encoding]::ASCII)
[IO.File]::WriteAllText((Join-Path $artifacts 'whats-new.json'), ($whatsNew | ConvertTo-Json -Depth 6), [Text.UTF8Encoding]::new($false))
if (-not $TestRoot) {
    & (Join-Path $PSScriptRoot 'Update-Releases.ps1') -ReleasesPath (Join-Path $repo 'RELEASES.md') -Version $version -AssetName $name -Bytes (Get-Item -LiteralPath $setup).Length -Sha256 $hash
}
Write-Output "Exo Cinema ${version}: $setup ($([math]::Round((Get-Item $setup).Length / 1MB, 1)) MB), SHA-256 $hash"
Add-StepTime 'join'
Write-Output "Steps: $($steps -join ', ')"
