[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][string]$ReleasesPath,
    [Parameter(Mandatory = $true)][string]$Version,
    [Parameter(Mandatory = $true)][string]$AssetName,
    [Parameter(Mandatory = $true)][long]$Bytes,
    [Parameter(Mandatory = $true)][string]$Sha256
)
$ErrorActionPreference = 'Stop'
if ($Version -notmatch '^\d+\.\d+\.\d+$') { throw "Version should be X.Y.Z, not '$Version'." }
if ($AssetName -match '[\\/]') { throw "Asset name should be a plain file name, not '$AssetName'." }
$hash = $Sha256.ToLowerInvariant()
if ($hash -notmatch '^[0-9a-f]{64}$') { throw "SHA-256 should be 64 hex characters, not '$Sha256'." }
$bytesText = $Bytes.ToString('N0', [Globalization.CultureInfo]::InvariantCulture)
$row = '| Exo Cinema | {0} | `{1}` | {2} | `{3}` |' -f $Version, $AssetName, $bytesText, $hash
$raw = [IO.File]::ReadAllText($ReleasesPath)
$eol = if ($raw.Contains("`r`n")) { "`r`n" } else { "`n" }
$lines = @($raw -split '\r\n|\n')
$replaced = $false
for ($i = 0; $i -lt $lines.Count; $i++) {
    if ($lines[$i] -like '| Exo Cinema |*') { $lines[$i] = $row; $replaced = $true; break }
}
if (-not $replaced) {
    $insertAt = -1
    for ($i = 0; $i -lt $lines.Count; $i++) {
        if ($lines[$i] -like '| ---*') { $insertAt = $i + 1; break }
    }
    if ($insertAt -lt 0) { throw "No Exo Cinema row or table separator found in $ReleasesPath." }
    $lines = @($lines[0..($insertAt - 1)]) + $row + @($lines[$insertAt..($lines.Count - 1)])
}
[IO.File]::WriteAllText($ReleasesPath, ($lines -join $eol), [Text.UTF8Encoding]::new($false))
