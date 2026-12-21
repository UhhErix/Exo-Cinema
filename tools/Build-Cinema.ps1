#Requires -Version 7.0
[CmdletBinding()]
param(
    [ValidateSet('dev', 'ci', 'release')]
    [string]$Mode = 'dev',
    [switch]$NoR2R,
    [switch]$Verify,
    [switch]$Smoke,
    [switch]$NoCache,
    [string]$CacheDir,
    [switch]$DryRun,
    [string]$JsonReport
)

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$pipelineWatch = [System.Diagnostics.Stopwatch]::StartNew()

$repo = Split-Path -Parent $PSScriptRoot
$version = (Get-Content -LiteralPath (Join-Path $repo 'VERSION') -Raw).Trim()
$tfm = 'net11.0-windows10.0.26100.0'
$project = Join-Path $repo 'src\ExoCinema\ExoCinema.csproj'
$nativeUiDir = Join-Path $repo 'native-ui'
$publishDir = Join-Path $repo "src\ExoCinema\bin\x64\Release\$tfm\win-x64\publish"
$hostStampPath = Join-Path $repo 'src\ExoCinema\obj\.exo-host-publish.sha256'

if ($Mode -eq 'release') {
    if ($NoR2R) { throw '-NoR2R cannot be used with -Mode release.' }
    $Verify = $true
    $Smoke = $true
} elseif ($Mode -eq 'ci') {
    $Verify = $true
    $Smoke = $true
}

if ([string]::IsNullOrWhiteSpace($CacheDir)) {
    if (-not [string]::IsNullOrWhiteSpace($env:EXO_CINEMA_BUILD_CACHE)) {
        $CacheDir = $env:EXO_CINEMA_BUILD_CACHE
    } elseif (-not [string]::IsNullOrWhiteSpace($env:LOCALAPPDATA)) {
        $CacheDir = Join-Path $env:LOCALAPPDATA 'ExoCinema\build-cache'
    } else {
        $CacheDir = Join-Path $repo '.exo-build-cache'
    }
}
$layersCacheRoot = Join-Path $CacheDir 'layers'
$cargoTargetDir = if (-not [string]::IsNullOrWhiteSpace($env:EXO_CINEMA_CARGO_TARGET_DIR)) {
    $env:EXO_CINEMA_CARGO_TARGET_DIR
} elseif (-not [string]::IsNullOrWhiteSpace($env:CARGO_TARGET_DIR)) {
    $env:CARGO_TARGET_DIR
} else {
    Join-Path $nativeUiDir 'target'
}
$uiStampPath = Join-Path $cargoTargetDir '.exo-cinema-ui-release.sha256'
$uiBinaryPath = Join-Path $cargoTargetDir 'release\exo-cinema-ui.exe'
$publishedUiPath = Join-Path $publishDir 'exo-cinema-ui.exe'
$publishedUiStampPath = Join-Path $repo 'src\ExoCinema\obj\.exo-ui-staged.sha256'

function Get-FilesRecursive {
    param(
        [string]$BaseDir,
        [string[]]$ExcludeDirNames = @()
    )
    if (-not (Test-Path -LiteralPath $BaseDir)) { return @() }
    $excludeSet = [System.Collections.Generic.HashSet[string]]::new([StringComparer]::OrdinalIgnoreCase)
    foreach ($ex in $ExcludeDirNames) { [void]$excludeSet.Add($ex) }
    $results = [System.Collections.Generic.List[string]]::new()
    $stack = [System.Collections.Generic.Stack[string]]::new()
    $stack.Push([IO.Path]::GetFullPath($BaseDir))
    while ($stack.Count -gt 0) {
        $dir = $stack.Pop()
        foreach ($sub in [IO.Directory]::GetDirectories($dir)) {
            $leaf = [IO.Path]::GetFileName($sub)
            if ($excludeSet.Contains($leaf)) { continue }
            $stack.Push($sub)
        }
        foreach ($f in [IO.Directory]::GetFiles($dir)) {
            $results.Add($f)
        }
    }
    return $results
}

function Get-ContentFingerprint {
    param(
        [string]$BaseRoot,
        [string[]]$FilePaths,
        [string[]]$ExtraTokens = @()
    )
    $sha = [System.Security.Cryptography.IncrementalHash]::CreateHash([System.Security.Cryptography.HashAlgorithmName]::SHA256)
    try {
        $utf8 = [System.Text.Encoding]::UTF8
        $nul = [byte[]]@(0)
        $baseFull = [IO.Path]::GetFullPath($BaseRoot).TrimEnd('\') + '\'
        foreach ($tok in ($ExtraTokens | Sort-Object)) {
            $b = $utf8.GetBytes("T:$tok")
            $sha.AppendData($b)
            $sha.AppendData($nul)
        }
        $unique = [System.Collections.Generic.List[object]]::new()
        $seen = [System.Collections.Generic.HashSet[string]]::new([StringComparer]::OrdinalIgnoreCase)
        foreach ($p in $FilePaths) {
            if ([string]::IsNullOrWhiteSpace($p)) { continue }
            if (-not [IO.File]::Exists($p)) { continue }
            $full = [IO.Path]::GetFullPath($p)
            if (-not $seen.Add($full)) { continue }
            $rel = if ($full.StartsWith($baseFull, [StringComparison]::OrdinalIgnoreCase)) {
                $full.Substring($baseFull.Length).Replace('\', '/').ToLowerInvariant()
            } else {
                $full.Replace('\', '/').ToLowerInvariant()
            }
            $unique.Add([pscustomobject]@{ Rel = $rel; Full = $full })
        }
        $ordered = $unique | Sort-Object -Property Rel
        $buf = New-Object byte[] 65536
        foreach ($item in $ordered) {
            $sha.AppendData($utf8.GetBytes("F:$($item.Rel)"))
            $sha.AppendData($nul)
            $fs = [IO.File]::OpenRead($item.Full)
            try {
                while (($read = $fs.Read($buf, 0, $buf.Length)) -gt 0) {
                    $sha.AppendData($buf, 0, $read)
                }
            } finally {
                $fs.Dispose()
            }
            $sha.AppendData($nul)
        }
        return ([Convert]::ToHexString($sha.GetHashAndReset())).ToLowerInvariant().Substring(0, 24)
    } finally {
        $sha.Dispose()
    }
}

function Get-DotnetVersionToken {
    $v = (& dotnet --version 2>$null | Out-String).Trim()
    if ([string]::IsNullOrWhiteSpace($v)) { return 'dotnet:unknown' }
    return "dotnet:$v"
}

function Get-RustVersionToken {
    $v = (& rustc -V 2>$null | Out-String).Trim()
    if ([string]::IsNullOrWhiteSpace($v)) { return 'rustc:unknown' }
    return "rustc:$v"
}

function Get-HostLayerHash {
    param(
        [string]$RootDir,
        [bool]$SkipR2R,
        [string]$DotnetTok
    )
    $files = [System.Collections.Generic.List[string]]::new()
    foreach ($rel in @('VERSION', 'global.json', 'Directory.Build.props', 'Directory.Build.targets', 'BannedSymbols.txt', '.editorconfig', 'LICENSE', 'THIRD_PARTY_NOTICES.md', 'lib\mpv\libmpv-2.dll')) {
        $p = Join-Path $RootDir $rel
        if ([IO.File]::Exists($p)) { $files.Add($p) }
    }
    foreach ($sub in @('src\ExoCinema')) {
        foreach ($f in (Get-FilesRecursive -BaseDir (Join-Path $RootDir $sub) -ExcludeDirNames @('bin', 'obj'))) {
            $files.Add($f)
        }
    }
    return Get-ContentFingerprint -BaseRoot $RootDir -FilePaths $files.ToArray() -ExtraTokens @(
        'layer:cinema-host:v2',
        $DotnetTok,
        "r2r:$(-not $SkipR2R)"
    )
}

function Get-RuneUiLayerHash {
    param(
        [string]$RootDir,
        [string]$RustTok
    )
    $files = [System.Collections.Generic.List[string]]::new()
    foreach ($rel in @('VERSION', 'native-ui\Cargo.toml', 'native-ui\Cargo.lock', 'native-ui\.cargo\config.toml', 'native-ui\build_res.rs', 'src\ExoCinema\Assets\ExoCinema.ico')) {
        $p = Join-Path $RootDir $rel
        if ([IO.File]::Exists($p)) { $files.Add($p) }
    }
    foreach ($sub in @('native-ui\crates', 'native-ui\rune', 'contracts')) {
        foreach ($f in (Get-FilesRecursive -BaseDir (Join-Path $RootDir $sub) -ExcludeDirNames @('target'))) {
            $files.Add($f)
        }
    }
    return Get-ContentFingerprint -BaseRoot $RootDir -FilePaths $files.ToArray() -ExtraTokens @(
        'layer:cinema-rune-ui:v1',
        $RustTok
    )
}

function Test-LayerCacheHit {
    param([string]$Layer, [string]$Hash, [string[]]$RequiredRelPaths)
    if ($NoCache) { return $false }
    $dir = Join-Path $layersCacheRoot "$Layer\$Hash"
    if (-not [IO.File]::Exists((Join-Path $dir '.complete'))) { return $false }
    foreach ($rel in $RequiredRelPaths) {
        if (-not [IO.File]::Exists((Join-Path $dir $rel))) { return $false }
    }
    return $true
}

function Save-LayerCache {
    param([string]$Layer, [string]$Hash, [string]$SourceDir)
    if ($NoCache) { return }
    $layerRoot = Join-Path $layersCacheRoot $Layer
    New-Item -ItemType Directory -Force -Path $layerRoot | Out-Null
    $finalDir = Join-Path $layerRoot $Hash
    if ([IO.File]::Exists((Join-Path $finalDir '.complete'))) { return }
    $tmpDir = Join-Path $layerRoot ("$Hash.tmp-" + [guid]::NewGuid().ToString('N').Substring(0, 8))
    New-Item -ItemType Directory -Force -Path (Join-Path $tmpDir 'payload') | Out-Null
    try {
        & robocopy $SourceDir (Join-Path $tmpDir 'payload') /MIR /XF exo-cinema-ui.exe /MT:16 /NFL /NDL /NJH /NJS /NP | Out-Null
        if ($LASTEXITCODE -ge 8) { throw "robocopy cache save failed ($LASTEXITCODE)." }
        $global:LASTEXITCODE = 0
        Set-Content -LiteralPath (Join-Path $tmpDir '.complete') -Value $Hash -NoNewline -Encoding ascii
        if (-not (Test-Path -LiteralPath $finalDir)) {
            Move-Item -LiteralPath $tmpDir -Destination $finalDir
        } else {
            Remove-Item -LiteralPath $tmpDir -Recurse -Force -ErrorAction SilentlyContinue
        }
    } catch {
        Remove-Item -LiteralPath $tmpDir -Recurse -Force -ErrorAction SilentlyContinue
        throw
    }
}

function Save-FileLayerCache {
    param([string]$Layer, [string]$Hash, [string]$SourceFile, [string]$FileName)
    if ($NoCache) { return }
    $layerRoot = Join-Path $layersCacheRoot $Layer
    New-Item -ItemType Directory -Force -Path $layerRoot | Out-Null
    $finalDir = Join-Path $layerRoot $Hash
    if ([IO.File]::Exists((Join-Path $finalDir '.complete'))) { return }
    $tmpDir = Join-Path $layerRoot ("$Hash.tmp-" + [guid]::NewGuid().ToString('N').Substring(0, 8))
    New-Item -ItemType Directory -Force -Path $tmpDir | Out-Null
    try {
        Copy-Item -LiteralPath $SourceFile -Destination (Join-Path $tmpDir $FileName) -Force
        Set-Content -LiteralPath (Join-Path $tmpDir '.complete') -Value $Hash -NoNewline -Encoding ascii
        if (-not (Test-Path -LiteralPath $finalDir)) {
            Move-Item -LiteralPath $tmpDir -Destination $finalDir
        } else {
            Remove-Item -LiteralPath $tmpDir -Recurse -Force -ErrorAction SilentlyContinue
        }
    } catch {
        Remove-Item -LiteralPath $tmpDir -Recurse -Force -ErrorAction SilentlyContinue
        throw
    }
}

function Restore-DirMirrored {
    param([string]$SourceDir, [string]$DestDir)
    New-Item -ItemType Directory -Force -Path $DestDir | Out-Null
    & robocopy $SourceDir $DestDir /MIR /MT:16 /NFL /NDL /NJH /NJS /NP | Out-Null
    if ($LASTEXITCODE -ge 8) { throw "robocopy restore $SourceDir -> $DestDir failed ($LASTEXITCODE)." }
    $global:LASTEXITCODE = 0
}

function Test-AssembliesPrecompiled {
    param([string]$Dir)
    $names = @('ExoCinema.dll')
    $plain = [System.Collections.Generic.List[string]]::new()
    foreach ($name in $names) {
        $full = Join-Path $Dir $name
        if (-not [IO.File]::Exists($full)) {
            $plain.Add("$name (missing)")
            continue
        }
        $stream = [IO.File]::OpenRead($full)
        try {
            $reader = [System.Reflection.PortableExecutable.PEReader]::new($stream)
            try {
                if ($null -eq $reader.PEHeaders.CorHeader -or $reader.PEHeaders.CorHeader.ManagedNativeHeaderDirectory.Size -eq 0) {
                    $plain.Add($name)
                }
            } finally {
                $reader.Dispose()
            }
        } finally {
            $stream.Dispose()
        }
    }
    return $plain.ToArray()
}

function Test-CinemaPublishPayload {
    param([string]$Dir, [bool]$RequireMpv)
    $requiredParts = @(
        'ExoCinema.exe',
        'ExoCinema.dll',
        'ExoCinema.deps.json',
        'ExoCinema.runtimeconfig.json',
        'exo-cinema-ui.exe',
        'LICENSE.txt',
        'licenses\THIRD_PARTY_NOTICES.md'
    )
    if ($RequireMpv) { $requiredParts += 'libmpv-2.dll' }
    $missingParts = @($requiredParts | Where-Object { -not (Test-Path -LiteralPath (Join-Path $Dir $_)) })
    if ($missingParts.Count -gt 0) {
        throw "Publish folder lacks required parts: $($missingParts -join ', ')"
    }
    $forbiddenFiles = @(Get-ChildItem -Recurse -File -Path $Dir | Where-Object {
        $_.Name -like 'Microsoft.Web.WebView2*' -or
        $_.Name -like 'Microsoft.UI.Xaml*' -or
        $_.Name -like 'Microsoft.WinUI*' -or
        $_.Name -ieq 'WebView2Loader.dll'
    })
    if ($forbiddenFiles.Count -gt 0) {
        throw "Legacy WinUI/WebView2 binaries leaked into publish: $(($forbiddenFiles | ForEach-Object Name) -join ', ')"
    }
    if (Test-Path -LiteralPath (Join-Path $Dir 'Shaders\exo-glass.glsl')) {
        throw 'Obsolete glass shader in the publish folder. Rebuild the host without its cache.'
    }
    $wwwrootDir = Join-Path $Dir 'wwwroot'
    if (Test-Path -LiteralPath $wwwrootDir) {
        throw "Legacy wwwroot directory leaked into publish: $wwwrootDir"
    }
    $leakedPdbs = @(Get-ChildItem -Recurse -File -Filter '*.pdb' -Path $Dir)
    if ($leakedPdbs.Count -gt 0) {
        throw "Debug symbols leaked into publish: $(($leakedPdbs | ForEach-Object Name) -join ', ')"
    }
    return $requiredParts.Count
}

function Invoke-HeadlessHostPipeSmoke {
    param([string]$PublishRoot)
    $exePath = Join-Path $PublishRoot 'ExoCinema.exe'
    $runId = [guid]::NewGuid().ToString('N').Substring(0, 10)
    $pipeName = "exo-cinema-smoke-$runId"
    $smokeDataDir = Join-Path ([IO.Path]::GetTempPath()) "exo-cinema-smoke-$runId"
    New-Item -ItemType Directory -Force -Path $smokeDataDir | Out-Null
    $proc = $null
    $client = $null
    try {
        $psi = [System.Diagnostics.ProcessStartInfo]::new()
        $psi.FileName = $exePath
        $psi.Arguments = "--host-pipe $pipeName"
        $psi.WorkingDirectory = $PublishRoot
        $psi.UseShellExecute = $false
        $psi.CreateNoWindow = $true
        $psi.RedirectStandardError = $true
        $psi.Environment['EXO_CINEMA_DATA'] = $smokeDataDir
        $proc = [System.Diagnostics.Process]::new()
        $proc.StartInfo = $psi
        [void]$proc.Start()
        $errTask = $proc.StandardError.ReadToEndAsync()

        $client = [System.IO.Pipes.NamedPipeClientStream]::new('.', $pipeName, [System.IO.Pipes.PipeDirection]::InOut, [System.IO.Pipes.PipeOptions]::Asynchronous)
        $deadline = [DateTime]::UtcNow.AddSeconds(12)
        $connected = $false
        while ([DateTime]::UtcNow -lt $deadline) {
            if ($proc.HasExited) {
                $stderr = $errTask.GetAwaiter().GetResult()
                throw "ExoCinema.exe --host-pipe exited prematurely (exit $($proc.ExitCode)): $stderr"
            }
            try {
                $client.Connect(250)
                $connected = $true
                break
            } catch [TimeoutException] {
            }
        }
        if (-not $connected) {
            throw "Timed out waiting for headless host pipe '\\.\pipe\$pipeName'."
        }
        $client.Dispose()
        $client = $null
        [void]$proc.WaitForExit(3000)
        return $true
    } finally {
        if ($null -ne $client) {
            try { $client.Dispose() } catch {}
        }
        if ($null -ne $proc) {
            try {
                if (-not $proc.HasExited) {
                    $proc.Kill($true)
                    [void]$proc.WaitForExit(3000)
                }
            } catch {}
            $proc.Dispose()
        }
        Remove-Item -LiteralPath $smokeDataDir -Recurse -Force -ErrorAction SilentlyContinue
    }
}

function Invoke-ParallelTasks {
    param([object[]]$Tasks)
    if ($Tasks.Count -eq 0) { return @() }
    $running = [System.Collections.Generic.List[object]]::new()
    foreach ($task in $Tasks) {
        $psi = [System.Diagnostics.ProcessStartInfo]::new()
        $psi.FileName = $task.FileName
        $psi.Arguments = $task.Arguments
        $psi.WorkingDirectory = $task.WorkingDirectory
        $psi.UseShellExecute = $false
        $psi.RedirectStandardOutput = $true
        $psi.RedirectStandardError = $true
        $psi.CreateNoWindow = $true
        if ($task.Env) {
            foreach ($kv in $task.Env.GetEnumerator()) {
                if ($null -eq $kv.Value) {
                    [void]$psi.Environment.Remove($kv.Key)
                } else {
                    $psi.Environment[$kv.Key] = [string]$kv.Value
                }
            }
        }
        $proc = [System.Diagnostics.Process]::new()
        $proc.StartInfo = $psi
        $sw = [System.Diagnostics.Stopwatch]::StartNew()
        [void]$proc.Start()
        $running.Add([pscustomobject]@{
            Name    = $task.Name
            Process = $proc
            OutTask = $proc.StandardOutput.ReadToEndAsync()
            ErrTask = $proc.StandardError.ReadToEndAsync()
            Watch   = $sw
        })
    }
    $results = [System.Collections.Generic.List[object]]::new()
    foreach ($r in $running) {
        $r.Process.WaitForExit()
        $r.Watch.Stop()
        $stdout = $r.OutTask.GetAwaiter().GetResult()
        $stderr = $r.ErrTask.GetAwaiter().GetResult()
        $exitCode = $r.Process.ExitCode
        $r.Process.Dispose()
        $combined = ($stdout + "`n" + $stderr).Trim()
        $results.Add([pscustomobject]@{
            Name     = $r.Name
            Ok       = ($exitCode -eq 0)
            ExitCode = $exitCode
            Ms       = [int]$r.Watch.ElapsedMilliseconds
            Output   = $combined
        })
    }
    return $results.ToArray()
}

$dotnetTok = Get-DotnetVersionToken
$rustTok = Get-RustVersionToken
$hostHash = Get-HostLayerHash -RootDir $repo -SkipR2R ([bool]$NoR2R) -DotnetTok $dotnetTok
$uiHash = Get-RuneUiLayerHash -RootDir $repo -RustTok $rustTok
$hasLocalMpv = [IO.File]::Exists((Join-Path $repo 'lib\mpv\libmpv-2.dll'))
$hasCargoLock = [IO.File]::Exists((Join-Path $nativeUiDir 'Cargo.lock'))

if ($Mode -eq 'release' -and -not $hasLocalMpv) {
    throw 'lib\mpv\libmpv-2.dll is required for -Mode release (see lib\mpv\SOURCE.txt).'
}

$localHostReady = (-not $NoCache) -and [IO.File]::Exists($hostStampPath) -and ((Get-Content -LiteralPath $hostStampPath -Raw).Trim() -eq $hostHash) -and [IO.File]::Exists((Join-Path $publishDir 'ExoCinema.exe')) -and ($NoR2R -or (Test-AssembliesPrecompiled -Dir $publishDir).Count -eq 0)
$hostStatus = if ($localHostReady) {
    'local-hit'
} elseif (Test-LayerCacheHit -Layer 'host' -Hash $hostHash -RequiredRelPaths @('payload\ExoCinema.exe', 'payload\ExoCinema.dll')) {
    'cache-hit'
} else {
    'miss'
}

$localUiReady = (-not $NoCache) -and [IO.File]::Exists($uiStampPath) -and ((Get-Content -LiteralPath $uiStampPath -Raw).Trim() -eq $uiHash) -and [IO.File]::Exists($uiBinaryPath)
$uiStatus = if ($localUiReady) {
    'local-hit'
} elseif (Test-LayerCacheHit -Layer 'rune-ui' -Hash $uiHash -RequiredRelPaths @('exo-cinema-ui.exe')) {
    'cache-hit'
} else {
    'miss'
}

$report = [ordered]@{
    version    = $version
    mode       = $Mode
    hostHash   = $hostHash
    hostStatus = $hostStatus
    uiHash     = $uiHash
    uiStatus   = $uiStatus
    publishDir = $publishDir
    gates      = @()
    smoke      = $null
    totalMs    = 0
}

Write-Host ("Exo Cinema build plan (mode={0}, version={1}, host={2}:{3}, rune-ui={4}:{5})" -f $Mode, $version, $hostStatus, $hostHash, $uiStatus, $uiHash) -ForegroundColor Cyan

if ($DryRun) {
    if (-not [string]::IsNullOrWhiteSpace($JsonReport)) {
        New-Item -ItemType Directory -Force -Path (Split-Path -Parent ([IO.Path]::GetFullPath($JsonReport))) | Out-Null
        Set-Content -LiteralPath $JsonReport -Value ($report | ConvertTo-Json -Depth 6) -Encoding utf8NoBOM
    }
    return
}

if (-not (Test-Path -LiteralPath (Join-Path $nativeUiDir 'Cargo.toml'))) {
    throw "Native Rune UI workspace not found at $nativeUiDir\Cargo.toml."
}

$cargoLockedArg = if ($hasCargoLock) { ' --locked' } else { '' }
$cargoEnv = @{ CARGO_TARGET_DIR = $cargoTargetDir }

$buildTasks = [System.Collections.Generic.List[object]]::new()
if ($hostStatus -eq 'miss') {
    $r2rDir = Join-Path $repo "src\ExoCinema\obj\x64\Release\$tfm\win-x64\R2R"
    foreach ($cleanPath in @($publishDir, $r2rDir)) {
        if (Test-Path -LiteralPath $cleanPath) { Remove-Item -LiteralPath $cleanPath -Recurse -Force }
    }
    $r2rFlag = if ($NoR2R) { ' -p:PublishReadyToRun=false' } else { '' }
    $buildTasks.Add(@{
        Name             = 'host-publish'
        FileName         = 'dotnet'
        Arguments        = "publish `"$project`" -c Release -r win-x64 -p:Platform=x64 --self-contained true --nologo$r2rFlag"
        WorkingDirectory = $repo
    })
}
if ($uiStatus -eq 'miss') {
    $buildTasks.Add(@{
        Name             = 'rune-ui-build'
        FileName         = 'cargo'
        Arguments        = "build --release --bin exo-cinema-ui$cargoLockedArg"
        WorkingDirectory = $nativeUiDir
        Env              = $cargoEnv
    })
}

if ($buildTasks.Count -gt 0) {
    $buildResults = Invoke-ParallelTasks -Tasks $buildTasks.ToArray()
    foreach ($br in $buildResults) {
        if (-not $br.Ok) {
            Write-Host ("  {0,-18} FAIL (exit {1})" -f $br.Name, $br.ExitCode) -ForegroundColor Red
            Write-Host $br.Output
            throw "$($br.Name) failed ($($br.ExitCode))."
        }
        Write-Host ("  {0,-18} BUILT ({1:N1} s)" -f $br.Name, ($br.Ms / 1000.0)) -ForegroundColor Green
    }
}

$swHost = [System.Diagnostics.Stopwatch]::StartNew()
if ($hostStatus -eq 'local-hit') {
    Write-Host "  host publish       HIT (local)" -ForegroundColor Green
} elseif ($hostStatus -eq 'cache-hit') {
    Restore-DirMirrored -SourceDir (Join-Path $layersCacheRoot "host\$hostHash\payload") -DestDir $publishDir
    New-Item -ItemType Directory -Force -Path (Split-Path -Parent $hostStampPath) | Out-Null
    Set-Content -LiteralPath $hostStampPath -Value $hostHash -NoNewline -Encoding ascii
    Write-Host ("  host publish       HIT (cache, {0} ms)" -f $swHost.ElapsedMilliseconds) -ForegroundColor Green
} else {
    New-Item -ItemType Directory -Force -Path (Split-Path -Parent $hostStampPath) | Out-Null
    Set-Content -LiteralPath $hostStampPath -Value $hostHash -NoNewline -Encoding ascii
    Save-LayerCache -Layer 'host' -Hash $hostHash -SourceDir $publishDir
}
$swHost.Stop()

$swUi = [System.Diagnostics.Stopwatch]::StartNew()
if ($uiStatus -eq 'local-hit') {
    Write-Host "  rune-ui build      HIT (local)" -ForegroundColor Green
} elseif ($uiStatus -eq 'cache-hit') {
    New-Item -ItemType Directory -Force -Path (Split-Path -Parent $uiBinaryPath) | Out-Null
    Copy-Item -LiteralPath (Join-Path $layersCacheRoot "rune-ui\$uiHash\exo-cinema-ui.exe") -Destination $uiBinaryPath -Force
    New-Item -ItemType Directory -Force -Path (Split-Path -Parent $uiStampPath) | Out-Null
    Set-Content -LiteralPath $uiStampPath -Value $uiHash -NoNewline -Encoding ascii
    Write-Host ("  rune-ui build      HIT (cache, {0} ms)" -f $swUi.ElapsedMilliseconds) -ForegroundColor Green
} else {
    if (-not [IO.File]::Exists($uiBinaryPath)) {
        throw "Expected Rune UI binary not found after cargo build: $uiBinaryPath"
    }
    New-Item -ItemType Directory -Force -Path (Split-Path -Parent $uiStampPath) | Out-Null
    Set-Content -LiteralPath $uiStampPath -Value $uiHash -NoNewline -Encoding ascii
    Save-FileLayerCache -Layer 'rune-ui' -Hash $uiHash -SourceFile $uiBinaryPath -FileName 'exo-cinema-ui.exe'
}
$swUi.Stop()

$uiStagedCurrent = [IO.File]::Exists($publishedUiPath) -and [IO.File]::Exists($publishedUiStampPath) -and ((Get-Content -LiteralPath $publishedUiStampPath -Raw).Trim() -eq $uiHash) -and ($hostStatus -eq 'local-hit')
if (-not $uiStagedCurrent) {
    Copy-Item -LiteralPath $uiBinaryPath -Destination $publishedUiPath -Force
    New-Item -ItemType Directory -Force -Path (Split-Path -Parent $publishedUiStampPath) | Out-Null
    Set-Content -LiteralPath $publishedUiStampPath -Value $uiHash -NoNewline -Encoding ascii
}

if ($Verify) {
    $checkedCount = Test-CinemaPublishPayload -Dir $publishDir -RequireMpv ($hasLocalMpv -or ($Mode -eq 'release'))
    Write-Host ("  payload verify     PASS ({0} required parts, 0 legacy WinUI/WebView2/wwwroot)" -f $checkedCount) -ForegroundColor Green

    $gateTasks = @(
        @{
            Name             = 'dotnet-test'
            FileName         = 'dotnet'
            Arguments        = 'test --project tests/ExoCinema.Tests/ExoCinema.Tests.csproj -c Release -p:Platform=x64 --nologo'
            WorkingDirectory = $repo
        },
        @{
            Name             = 'cargo-test'
            FileName         = 'cargo'
            Arguments        = "test --workspace$cargoLockedArg"
            WorkingDirectory = $nativeUiDir
            Env              = @{
                CARGO_TARGET_DIR            = $cargoTargetDir
                EXO_CINEMA_HOST_EXE         = (Join-Path $publishDir 'ExoCinema.exe')
                EXO_CINEMA_REQUIRE_HOST_E2E = '1'
            }
        },
        @{
            Name             = 'cargo-clippy'
            FileName         = 'cargo'
            Arguments        = "clippy --workspace --all-targets$cargoLockedArg -- -D warnings"
            WorkingDirectory = $nativeUiDir
            Env              = $cargoEnv
        },
        @{
            Name             = 'comment-ratchet'
            FileName         = 'node'
            Arguments        = 'tools/check-comments.mjs'
            WorkingDirectory = $repo
        }
    )
    $gateResults = Invoke-ParallelTasks -Tasks $gateTasks
    $failedGates = @()
    foreach ($g in $gateResults) {
        $report.gates += [ordered]@{ name = $g.Name; ok = $g.Ok; ms = $g.Ms; exitCode = $g.ExitCode }
        if ($g.Ok) {
            Write-Host ("  gate {0,-16} PASS ({1} ms)" -f $g.Name, $g.Ms) -ForegroundColor Green
        } else {
            Write-Host ("  gate {0,-16} FAIL (exit {1})" -f $g.Name, $g.ExitCode) -ForegroundColor Red
            Write-Host $g.Output
            $failedGates += $g.Name
        }
    }
    if ($failedGates.Count -gt 0) {
        throw "Verification gates failed: $($failedGates -join ', ')"
    }
}

if ($Smoke) {
    $swSmoke = [System.Diagnostics.Stopwatch]::StartNew()
    $checkedCount = Test-CinemaPublishPayload -Dir $publishDir -RequireMpv ($hasLocalMpv -or ($Mode -eq 'release'))
    $mpvLoaded = $false
    if ($hasLocalMpv) {
        $handle = [IntPtr]::Zero
        if (-not [System.Runtime.InteropServices.NativeLibrary]::TryLoad((Join-Path $publishDir 'libmpv-2.dll'), [ref]$handle)) {
            throw 'Published libmpv-2.dll failed to load.'
        }
        [System.Runtime.InteropServices.NativeLibrary]::Free($handle)
        $mpvLoaded = $true
    }
    if (-not $NoR2R) {
        $plainAssemblies = Test-AssembliesPrecompiled -Dir $publishDir
        if ($plainAssemblies.Count -gt 0) {
            throw "ReadyToRun verification failed; plain IL found in: $($plainAssemblies -join ', ')"
        }
    }
    $global:LASTEXITCODE = 0
    & (Join-Path $repo 'tools\Test-ExeMetadata.ps1') -Root $publishDir -ExpectedVersion $version -RequireFiles @('ExoCinema.exe', 'exo-cinema-ui.exe') | Out-Null
    if ($LASTEXITCODE) { throw "Test-ExeMetadata.ps1 failed ($LASTEXITCODE)." }
    $pipeOk = Invoke-HeadlessHostPipeSmoke -PublishRoot $publishDir
    $swSmoke.Stop()
    $report.smoke = [ordered]@{
        ok           = $true
        ms           = [int]$swSmoke.ElapsedMilliseconds
        checkedParts = $checkedCount
        mpvLoaded    = $mpvLoaded
        r2rVerified  = (-not $NoR2R)
        hostPipeOk   = $pipeOk
    }
    Write-Host ("  smoke headless     PASS ({0} ms; {1} parts, mpv={2}, R2R={3}, pipe={4})" -f $report.smoke.ms, $checkedCount, $mpvLoaded, (-not $NoR2R), $pipeOk) -ForegroundColor Green
}

if ($Mode -eq 'release') {
    & pwsh -NoProfile -File (Join-Path $repo 'tools\Build-Release.ps1') -PayloadDir $publishDir
    if ($LASTEXITCODE) { throw "Build-Release.ps1 packaging failed ($LASTEXITCODE)." }
}

$pipelineWatch.Stop()
$report.totalMs = [int]$pipelineWatch.ElapsedMilliseconds
if (-not [string]::IsNullOrWhiteSpace($JsonReport)) {
    New-Item -ItemType Directory -Force -Path (Split-Path -Parent ([IO.Path]::GetFullPath($JsonReport))) | Out-Null
    Set-Content -LiteralPath $JsonReport -Value ($report | ConvertTo-Json -Depth 6) -Encoding utf8NoBOM
}
Write-Host ("Exo Cinema build complete in {0:N2} s -> {1}" -f $pipelineWatch.Elapsed.TotalSeconds, $publishDir) -ForegroundColor Green
