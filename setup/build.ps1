[CmdletBinding()]
param(
    [string]$TestRoot,
    [switch]$PageOnly,
    [switch]$Join,
    [string]$Engine,
    [long]$AppBytes,
    [string]$Out
)
$ErrorActionPreference = 'Stop'
$here = $PSScriptRoot
$repo = Split-Path -Parent $here
$build = Join-Path $here 'build'
$outDir = Join-Path $here 'out'
$shell = Join-Path $outDir 'ExoSetup.exe'
New-Item -ItemType Directory -Force -Path $build, $outDir | Out-Null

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

$ui = Join-Path $build 'ui'
if (Test-Path $ui) { Remove-Item -Recurse -Force $ui }
New-Item -ItemType Directory -Force -Path $ui | Out-Null
Copy-Item (Join-Path $here 'page\*') $ui -Recurse -Force
if ($PageOnly) { Write-Output "Exo Cinema Setup page: $(Join-Path $ui 'index.html')"; return }

$files = @(Get-ChildItem -Recurse -File $ui | Sort-Object FullName)
$pack = [IO.MemoryStream]::new()
$writer = [IO.BinaryWriter]::new($pack)
$writer.Write([uint32]$files.Count)
foreach ($file in $files) {
    $name = [Text.Encoding]::UTF8.GetBytes($file.FullName.Substring($ui.Length + 1).Replace('\', '/'))
    $bytes = [IO.File]::ReadAllBytes($file.FullName)
    $writer.Write([uint16]$name.Length); $writer.Write($name)
    $writer.Write([uint32]$bytes.Length); $writer.Write($bytes)
}
$writer.Flush()
[IO.File]::WriteAllBytes((Join-Path $build 'ui.pack'), $pack.ToArray())

$config = @(
    '#pragma once',
    "#define VERSION_COMMA $($version -replace '\.', ','),0",
    "#define VERSION_TEXT `"$version`"",
    "#define PRODUCT_VERSION L`"$version`""
)
if ($TestRoot) {
    $full = [IO.Path]::GetFullPath($TestRoot).TrimEnd('\')
    $config += "#define TEST_ROOT L`"$($full.Replace('\', '\\').Replace('"', ''))`""
}
[IO.File]::WriteAllLines((Join-Path $build 'setup-config.h'), [string[]]$config, [Text.UTF8Encoding]::new($false))

function Resolve-WebView2NativeSdk {
    param([string]$SetupRoot)
    $candidates = [System.Collections.Generic.List[string]]::new()
    if (-not [string]::IsNullOrWhiteSpace($env:EXO_WEBVIEW2_SDK)) {
        $candidates.Add($env:EXO_WEBVIEW2_SDK)
    }
    $candidates.Add((Join-Path $SetupRoot 'third_party\wv2\build\native'))
    $nugetRoot = Join-Path $env:USERPROFILE '.nuget\packages\microsoft.web.webview2'
    if (Test-Path -LiteralPath $nugetRoot) {
        $pkgDirs = @(Get-ChildItem -LiteralPath $nugetRoot -Directory | Sort-Object {
            $parsed = $null
            if ([version]::TryParse($_.Name, [ref]$parsed)) { $parsed } else { [version]'0.0.0.0' }
        } -Descending)
        foreach ($d in $pkgDirs) {
            $candidates.Add((Join-Path $d.FullName 'build\native'))
        }
    }
    foreach ($dir in $candidates) {
        if ([IO.File]::Exists((Join-Path $dir 'x64\WebView2LoaderStatic.lib')) -and [IO.File]::Exists((Join-Path $dir 'include\WebView2.h'))) {
            return $dir
        }
    }
    throw 'WebView2 native SDK (x64\WebView2LoaderStatic.lib) not found for ExoSetup UI. Install Microsoft.Web.WebView2 in the NuGet cache or set EXO_WEBVIEW2_SDK.'
}

$vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
$vs = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
if (-not $vs) { throw 'Visual Studio C++ tools (x64) are not installed.' }
$vcvars = Join-Path $vs 'VC\Auxiliary\Build\vcvars64.bat'
$wv2 = Resolve-WebView2NativeSdk -SetupRoot $here
$obj = Join-Path $build 'obj'
New-Item -ItemType Directory -Force $obj | Out-Null
$commands = @(
    "`"$vcvars`" >nul 2>&1",
    "cd /d `"$here\src`"",
    "rc /nologo /I `"$build`" /fo `"$obj\setup.res`" setup.rc",
    ("cl /nologo /std:c++20 /EHsc /O2 /MT /W3 /utf-8 /permissive- /DUNICODE /D_UNICODE /DNOMINMAX /DWIN32_LEAN_AND_MEAN /D_WIN32_WINNT=0x0A00 " +
     "/I`"$build`" /I`"$wv2\include`" main.cpp `"$obj\setup.res`" /Fo`"$obj\\`" /Fe`"$shell`" " +
     "/link /SUBSYSTEM:WINDOWS /MANIFEST:NO `"$wv2\x64\WebView2LoaderStatic.lib`" ole32.lib oleaut32.lib shell32.lib shlwapi.lib user32.lib gdi32.lib dwmapi.lib version.lib advapi32.lib")
) -join ' && '
cmd /c $commands
if ($LASTEXITCODE) { throw "Exo Cinema Setup build failed ($LASTEXITCODE)." }
Write-Output "Exo Cinema Setup window: $shell"
