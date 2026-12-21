param(
    [Parameter(Mandatory)][string]$AppDirectory,
    [int]$SetupProcessId = 0,
    [int]$AskSeconds = 12,
    [int]$KillSeconds = 5,
    [switch]$DefinitionsOnly
)
$ErrorActionPreference = 'Stop'

function Stop-ExoCinemaInstalledApp {
    param(
        [string]$AppDirectory,
        [int]$SetupProcessId = 0,
        [int]$AskSeconds = 12,
        [int]$KillSeconds = 5
    )
    $app = [IO.Path]::GetFullPath($AppDirectory).TrimEnd('\')
    $hostExe = Join-Path $app 'ExoCinema.exe'
    $uiExe = Join-Path $app 'exo-cinema-ui.exe'

    function Get-InstalledCinemaProcesses {
        @(Get-CimInstance Win32_Process -Filter "Name = 'ExoCinema.exe' OR Name = 'exo-cinema-ui.exe'" | Where-Object {
            $_.ProcessId -ne $SetupProcessId -and $_.ExecutablePath -and (
                [StringComparer]::OrdinalIgnoreCase.Equals([IO.Path]::GetFullPath($_.ExecutablePath), $hostExe) -or
                [StringComparer]::OrdinalIgnoreCase.Equals([IO.Path]::GetFullPath($_.ExecutablePath), $uiExe)
            )
        })
    }

    foreach ($proc in @(Get-InstalledCinemaProcesses)) {
        try { [void](Get-Process -Id $proc.ProcessId -ErrorAction Stop).CloseMainWindow() } catch {}
    }

    $deadline = [DateTime]::UtcNow.AddSeconds($AskSeconds)
    while (@(Get-InstalledCinemaProcesses).Count -gt 0 -and [DateTime]::UtcNow -lt $deadline) {
        Start-Sleep -Milliseconds 200
    }

    $killDeadline = [DateTime]::UtcNow.AddSeconds($KillSeconds)
    do {
        $remaining = @(Get-InstalledCinemaProcesses)
        if ($remaining.Count -eq 0) { return 0 }
        foreach ($proc in $remaining) {
            Stop-Process -Id $proc.ProcessId -Force -ErrorAction SilentlyContinue
        }
        Start-Sleep -Milliseconds 150
    } while ([DateTime]::UtcNow -lt $killDeadline)

    if (@(Get-InstalledCinemaProcesses).Count -eq 0) { return 0 }
    return 1
}

if ($DefinitionsOnly) { return }
exit (Stop-ExoCinemaInstalledApp -AppDirectory $AppDirectory -SetupProcessId $SetupProcessId -AskSeconds $AskSeconds -KillSeconds $KillSeconds)
