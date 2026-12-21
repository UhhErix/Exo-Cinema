[CmdletBinding(DefaultParameterSetName='Measure')]
param(
    [Parameter(Mandatory, ParameterSetName='Prepare')][switch]$PrepareBase,
    [Parameter(ParameterSetName='Prepare')][string]$Revision = '851faf1',
    [Parameter(Mandatory, ParameterSetName='Measure')][string]$BaseBin,
    [Parameter(Mandatory, ParameterSetName='Measure')][string]$HeadBin
)

$ErrorActionPreference = 'Stop'
$root = (Resolve-Path "$PSScriptRoot/../..").Path
$fixture = [IO.Directory]::CreateTempSubdirectory('cinema-first-frame-').FullName
if ($PrepareBase) {
    git -C $root archive -o "$fixture/base.tar" $Revision native-ui VERSION src/ExoCinema/Assets/ExoCinema.ico
    if ($LASTEXITCODE) { throw "Could not archive $Revision" }
    tar -xf "$fixture/base.tar" -C $fixture
    if ($LASTEXITCODE) { throw "Could not extract $Revision" }
    $test = 'native-ui/crates/exo-cinema-ui/src/library_proof.rs'
    $source = Get-Content "$root/$test" -Raw
    $start = $source.IndexOf('#[ignore = "measures the first rendered library frame')
    $end = $source.IndexOf('#[test]', $start)
    $body = $source.Substring($start, $end-$start)
    Add-Content "$fixture/$test" "`n#[test]`n$body"
    Write-Output "$fixture/native-ui"
    return
}

function Measure-Frame([string]$Binary, [bool]$Cached) {
    $psi = [Diagnostics.ProcessStartInfo]::new((Resolve-Path $Binary).Path)
    $psi.UseShellExecute = $false
    $psi.RedirectStandardOutput = $true
    $psi.RedirectStandardError = $true
    $psi.Arguments = '--ignored --exact library_proof::delayed_start --nocapture'
    $psi.Environment['LOCALAPPDATA'] = "$fixture/local"
    $psi.Environment['EXO_CINEMA_DATA'] = $fixture
    $psi.Environment['EXO_LIBRARY_PROOF_CHILD'] = '1'
    $psi.Environment['EXO_FRAME_TIMING'] = '1'
    $psi.Environment.Remove('EXO_CINEMA_TEST_LIBRARY') | Out-Null
    $process = [Diagnostics.Process]::Start($psi)
    $start = ([DateTimeOffset]$process.StartTime).ToUnixTimeMilliseconds()
    $stdoutTask = $process.StandardOutput.ReadToEndAsync()
    $stderrTask = $process.StandardError.ReadToEndAsync()
    $process.WaitForExit()
    $stdout = $stdoutTask.GetAwaiter().GetResult()
    $stderr = $stderrTask.GetAwaiter().GetResult()
    if ($process.ExitCode -or $stdout -notmatch 'frame_ms=(\d+)') { throw "$stdout`n$stderr" }
    $ms = [long]$Matches[1] - $start
    if ($Cached -and !$stdout.Contains('first_content="library-snapshot"')) { throw "Snapshot missed: $stdout" }
    "library first frame: $ms ms, snapshot=$Cached"
    if ($stdout -match 'snapshot_read_us=(\d+)') { "snapshot read: $($Matches[1]) us" }
}

try {
    New-Item -ItemType Directory "$fixture/cache","$fixture/local" | Out-Null
    $saved = '{"schema":1,"server_id":"server-id","user_id":"viewer-id","saved_ms":100,"watch":{},"pages":[{"row":{"type":"latest","id":"latest/A","title":"New movies"},"items":[{"id":"jf:m1","type":"movie","name":"The Bay"}],"next_skip":null}]}'
    1..5 | ForEach-Object {
        $order = if ($_ % 2) { $false,$true } else { $true,$false }
        foreach ($cached in $order) {
            $cacheFile = "$fixture/cache/library.json"
            if ($cached) {
                [IO.File]::WriteAllText($cacheFile, $saved)
            } elseif (Test-Path -LiteralPath $cacheFile) {
                Remove-Item -LiteralPath $cacheFile -Force
            }
            $binary = if ($cached) { $HeadBin } else { $BaseBin }
            Measure-Frame $binary $cached
        }
    }
} finally {
    Remove-Item $fixture -Force -Recurse
}