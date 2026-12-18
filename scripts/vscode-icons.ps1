# Writes crates/theme/icon-themes/vscode-icons.vsix: vscode-icons from Open VSX, with only what its
# icon theme needs (the manifest, the licence, the theme file and the icons), so it can be built
# into the app. To move to a new version, change $version and $sha256 and run it again.
#
#   pwsh scripts/vscode-icons.ps1

$ErrorActionPreference = 'Stop'
$version = '13.0.0'
$sha256 = '89aa767f87f09dc966efe2e70bed20321d5cb5b2f43fd413598fb6913a9f99c5'
$url = "https://open-vsx.org/api/vscode-icons-team/vscode-icons/$version/file/vscode-icons-team.vscode-icons-$version.vsix"
$out = Join-Path $PSScriptRoot '..\crates\theme\icon-themes\vscode-icons.vsix'

Add-Type -AssemblyName System.IO.Compression
$download = Join-Path ([System.IO.Path]::GetTempPath()) "vscode-icons-$version.vsix"
Invoke-WebRequest -Uri $url -OutFile $download
$actual = (Get-FileHash -Algorithm SHA256 $download).Hash.ToLowerInvariant()
if ($actual -ne $sha256) { throw "vscode-icons $version has SHA-256 $actual, not $sha256" }

function Test-Kept([string] $name) {
    return $name -in @('extension/package.json', 'extension/LICENSE.txt', 'extension/dist/src/vsicons-icon-theme.json') -or
        ($name.StartsWith('extension/icons/') -and -not $name.EndsWith('/'))
}

$source = [System.IO.Compression.ZipFile]::OpenRead($download)
New-Item -ItemType Directory -Force (Split-Path $out) | Out-Null
if (Test-Path $out) { Remove-Item $out }
$target = [System.IO.Compression.ZipFile]::Open($out, 'Create')
try {
    # Sorted, with a fixed time, so the same version gives the same bytes.
    foreach ($entry in $source.Entries | Where-Object { Test-Kept $_.FullName } | Sort-Object FullName) {
        $copy = $target.CreateEntry($entry.FullName, [System.IO.Compression.CompressionLevel]::SmallestSize)
        $copy.LastWriteTime = [DateTimeOffset]::new(2026, 1, 1, 0, 0, 0, [TimeSpan]::Zero)
        $from = $entry.Open(); $to = $copy.Open()
        $from.CopyTo($to)
        $to.Dispose(); $from.Dispose()
    }
} finally {
    $target.Dispose()
    $source.Dispose()
    Remove-Item $download
}
Write-Host "$out $((Get-Item $out).Length) bytes"
