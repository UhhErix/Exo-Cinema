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
    foreach ($sub in @('src\ExoCinema', 'src\Exo.Identity')) {
        foreach ($f in (Get-FilesRecursive -BaseDir (Join-Path $RootDir $sub) -ExcludeDirNames @('bin', 'obj'))) {
            $files.Add($f)
        }
    }
    return Get-ContentFingerprint -BaseRoot $RootDir -FilePaths $files.ToArray() -ExtraTokens @(
        'layer:cinema-host:v1',
        $DotnetTok,
        "r2r:$(-not $SkipR2R)"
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
        & robocopy $SourceDir (Join-Path $tmpDir 'payload') /MIR /MT:16 /NFL /NDL /NJH /NJS /NP | Out-Null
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

function Restore-DirMirrored {
    param([string]$SourceDir, [string]$DestDir)
    New-Item -ItemType Directory -Force -Path $DestDir | Out-Null
    & robocopy $SourceDir $DestDir /MIR /MT:16 /NFL /NDL /NJH /NJS /NP | Out-Null
    if ($LASTEXITCODE -ge 8) { throw "robocopy restore $SourceDir -> $DestDir failed ($LASTEXITCODE)." }
    $global:LASTEXITCODE = 0
}

function Test-AssembliesPrecompiled {
    param([string]$Dir)
    $names = @('ExoCinema.dll', 'Microsoft.WinUI.dll')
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
$hostHash = Get-HostLayerHash -RootDir $repo -SkipR2R ([bool]$NoR2R) -DotnetTok $dotnetTok
$hasLocalMpv = [IO.File]::Exists((Join-Path $repo 'lib\mpv\libmpv-2.dll'))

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

$report = [ordered]@{
    version    = $version
    mode       = $Mode
    hostHash   = $hostHash
    hostStatus = $hostStatus
    publishDir = $publishDir
    gates      = @()
    smoke      = $null
    totalMs    = 0
}

Write-Host ("Exo Cinema build plan (mode={0}, version={1}, host={2}, hash={3})" -f $Mode, $version, $hostStatus, $hostHash) -ForegroundColor Cyan

if ($DryRun) {
    if (-not [string]::IsNullOrWhiteSpace($JsonReport)) {
        New-Item -ItemType Directory -Force -Path (Split-Path -Parent ([IO.Path]::GetFullPath($JsonReport))) | Out-Null
        Set-Content -LiteralPath $JsonReport -Value ($report | ConvertTo-Json -Depth 6) -Encoding utf8NoBOM
    }
    return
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
    $r2rDir = Join-Path $repo "src\ExoCinema\obj\x64\Release\$tfm\win-x64\R2R"
    foreach ($cleanPath in @($publishDir, $r2rDir)) {
        if (Test-Path -LiteralPath $cleanPath) { Remove-Item -LiteralPath $cleanPath -Recurse -Force }
    }
    $pubArgs = @('publish', $project, '-c', 'Release', '-r', 'win-x64', '-p:Platform=x64', '--self-contained', 'true', '--nologo')
    if ($NoR2R) { $pubArgs += '-p:PublishReadyToRun=false' }
    & dotnet @pubArgs
    if ($LASTEXITCODE) { throw "dotnet publish failed ($LASTEXITCODE)." }
    New-Item -ItemType Directory -Force -Path (Split-Path -Parent $hostStampPath) | Out-Null
    Set-Content -LiteralPath $hostStampPath -Value $hostHash -NoNewline -Encoding ascii
    Save-LayerCache -Layer 'host' -Hash $hostHash -SourceDir $publishDir
    Write-Host ("  host publish       BUILT ({0:N1} s)" -f $swHost.Elapsed.TotalSeconds) -ForegroundColor Green
}
$swHost.Stop()

if ($Verify) {
    $gateTasks = @(
        @{
            Name             = 'dotnet-test'
            FileName         = 'dotnet'
            Arguments        = 'test --project tests/ExoCinema.Tests/ExoCinema.Tests.csproj -c Release -p:Platform=x64 --nologo'
            WorkingDirectory = $repo
        },
        @{
            Name             = 'node-tests'
            FileName         = 'node'
            Arguments        = '--test tests/'
            WorkingDirectory = $repo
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
    $requiredParts = @(
        'ExoCinema.exe', 'ExoCinema.dll', 'ExoCinema.deps.json', 'ExoCinema.runtimeconfig.json',
        'wwwroot\index.html', 'LICENSE.txt', 'licenses\THIRD_PARTY_NOTICES.md'
    )
    if ($hasLocalMpv) { $requiredParts += 'libmpv-2.dll' }
    $missingParts = @($requiredParts | Where-Object { -not (Test-Path -LiteralPath (Join-Path $publishDir $_)) })
    if ($missingParts.Count -gt 0) {
        throw "Publish folder lacks required parts: $($missingParts -join ', ')"
    }
    $leakedPdbs = @(Get-ChildItem -Recurse -File -Filter '*.pdb' -Path $publishDir)
    if ($leakedPdbs.Count -gt 0) {
        throw "Debug symbols leaked into publish: $(($leakedPdbs | ForEach-Object Name) -join ', ')"
    }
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
    & (Join-Path $repo 'tools\Test-ExeMetadata.ps1') -Root $publishDir -ExpectedVersion $version | Out-Null
    if ($LASTEXITCODE) { throw "Test-ExeMetadata.ps1 failed ($LASTEXITCODE)." }
    $swSmoke.Stop()
    $report.smoke = [ordered]@{
        ok           = $true
        ms           = [int]$swSmoke.ElapsedMilliseconds
        checkedParts = $requiredParts.Count
        mpvLoaded    = $mpvLoaded
        r2rVerified  = (-not $NoR2R)
    }
    Write-Host ("  smoke headless     PASS ({0} ms; {1} parts, mpv={2}, R2R={3})" -f $report.smoke.ms, $requiredParts.Count, $mpvLoaded, (-not $NoR2R)) -ForegroundColor Green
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
