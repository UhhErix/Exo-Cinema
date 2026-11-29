[CmdletBinding()]
param(
    [string]$Root,
    [string[]]$Files,
    [string]$ExpectedVersion
)
$ErrorActionPreference = 'Stop'

if (-not ('ExoExeMetadataCheck' -as [type])) {
    Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
public static class ExoExeMetadataCheck {
    [DllImport("kernel32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
    static extern IntPtr LoadLibraryEx(string lpFileName, IntPtr hFile, uint dwFlags);
    [DllImport("kernel32.dll", SetLastError = true)]
    static extern bool FreeLibrary(IntPtr hModule);
    [DllImport("kernel32.dll", SetLastError = true)]
    static extern bool EnumResourceNames(IntPtr hModule, IntPtr lpszType, EnumResNameProc lpEnumFunc, IntPtr lParam);
    delegate bool EnumResNameProc(IntPtr hModule, IntPtr lpszType, IntPtr lpszName, IntPtr lParam);
    public static int CountResourceType(string path, int typeId) {
        IntPtr mod = LoadLibraryEx(path, IntPtr.Zero, 0x00000002 | 0x00000020);
        if (mod == IntPtr.Zero) return -1;
        int count = 0;
        try {
            EnumResourceNames(mod, (IntPtr)typeId, (m, t, n, l) => { count++; return true; }, IntPtr.Zero);
        } finally {
            FreeLibrary(mod);
        }
        return count;
    }
}
"@
}

$targets = [System.Collections.Generic.List[string]]::new()
if ($Root) {
    $resolvedRoot = (Resolve-Path -LiteralPath $Root).Path
    $found = Get-ChildItem -LiteralPath $resolvedRoot -Recurse -File -Filter '*.exe' |
        Where-Object {
            $rel = $_.FullName.Substring($resolvedRoot.Length).TrimStart('\', '/')
            $rel -notmatch '^RestartAgent\.exe$'
        }
    foreach ($item in $found) {
        $targets.Add($item.FullName)
    }
}
if ($Files) {
    foreach ($file in $Files) {
        if (-not (Test-Path -LiteralPath $file)) {
            throw "Executable not found: $file"
        }
        $targets.Add((Resolve-Path -LiteralPath $file).Path)
    }
}
if ($targets.Count -eq 0) {
    throw 'No executables specified for metadata verification.'
}

$failures = [System.Collections.Generic.List[string]]::new()
$results = [System.Collections.Generic.List[psobject]]::new()

foreach ($path in $targets) {
    $item = Get-Item -LiteralPath $path
    $vi = $item.VersionInfo
    $iconGroups = [ExoExeMetadataCheck]::CountResourceType($path, 14)
    $icons = [ExoExeMetadataCheck]::CountResourceType($path, 3)
    $versions = [ExoExeMetadataCheck]::CountResourceType($path, 16)
    $manifests = [ExoExeMetadataCheck]::CountResourceType($path, 24)

    $desc = if ($null -ne $vi.FileDescription) { $vi.FileDescription.Trim() } else { '' }
    $prod = if ($null -ne $vi.ProductName) { $vi.ProductName.Trim() } else { '' }
    $comp = if ($null -ne $vi.CompanyName) { $vi.CompanyName.Trim() } else { '' }
    $fver = if ($null -ne $vi.FileVersion) { $vi.FileVersion.Trim() } else { '' }
    $pver = if ($null -ne $vi.ProductVersion) { $vi.ProductVersion.Trim() } else { '' }

    $issues = [System.Collections.Generic.List[string]]::new()
    if ([string]::IsNullOrWhiteSpace($desc)) {
        $issues.Add('missing FileDescription')
    } elseif ($desc -match '\.exe$') {
        $issues.Add("FileDescription looks like a filename ('$desc')")
    }
    if ([string]::IsNullOrWhiteSpace($prod)) {
        $issues.Add('missing ProductName')
    }
    if ([string]::IsNullOrWhiteSpace($comp)) {
        $issues.Add('missing CompanyName')
    }
    if ([string]::IsNullOrWhiteSpace($fver) -or $fver -eq '0.0.0.0') {
        $issues.Add("missing FileVersion ('$fver')")
    }
    if ([string]::IsNullOrWhiteSpace($pver)) {
        $issues.Add('missing ProductVersion')
    }
    if ($ExpectedVersion -and -not $fver.StartsWith($ExpectedVersion) -and -not $pver.StartsWith($ExpectedVersion)) {
        $issues.Add("version mismatch (expected $ExpectedVersion, got FileVersion='$fver' ProductVersion='$pver')")
    }
    if ($versions -lt 1) {
        $issues.Add('missing RT_VERSION resource')
    }
    if ($iconGroups -lt 1 -or $icons -lt 1) {
        $issues.Add("missing icon resource (groups=$iconGroups icons=$icons)")
    }
    if ($manifests -lt 1) {
        $issues.Add('missing RT_MANIFEST resource')
    }

    if ($issues.Count -gt 0) {
        $failures.Add("$($item.Name) ($path): $($issues -join '; ')")
    }
    $results.Add([PSCustomObject]@{
        File            = $item.Name
        FileDescription = $desc
        ProductName     = $prod
        CompanyName     = $comp
        FileVersion     = $fver
        ProductVersion  = $pver
        IconGroups      = $iconGroups
        Icons           = $icons
        VersionRes      = $versions
        ManifestRes     = $manifests
    })
}

if ($failures.Count -gt 0) {
    throw "Executable metadata check failed:`n - $($failures -join "`n - ")"
}

$results
