<#
.SYNOPSIS
Runs tests of the UI-free crates on Linux, in a WSL distro, from Windows.

.DESCRIPTION
Builds the tests here for x86_64-unknown-linux-musl and runs the programs in the distro, which needs
no Rust. The tests work in the temporary folder of the distro.

.EXAMPLE
scripts/test-linux.ps1 -Distro Ubuntu-24.04 -Package agent
#>
param(
    [Parameter(Mandatory)][string]$Distro,
    [Parameter(Mandatory)][string[]]$Package,
    # Only tests with this in their name.
    [string]$Filter = ''
)
$ErrorActionPreference = 'Stop'
$env:WSL_UTF8 = '1'

$packages = $Package | ForEach-Object { '-p', $_ }
$messages = cargo test --locked --no-run --target x86_64-unknown-linux-musl @packages --message-format json-render-diagnostics
if ($LASTEXITCODE -ne 0) { throw 'cargo test --no-run failed' }
$programs = $messages | ConvertFrom-Json | Where-Object { $_.reason -eq 'compiler-artifact' -and $_.executable }

function Get-LinuxPath([string]$path) {
    $linux = wsl.exe -d $Distro --exec wslpath -a ($path -replace '\\', '/')
    if ($LASTEXITCODE -ne 0) { throw "wslpath failed for ${path}: $linux" }
    $linux
}

# What cargo tells the tests of a package about its programs, whose paths are other ones in there.
$variables = @($programs | Where-Object { -not $_.profile.test } |
    ForEach-Object { "CARGO_BIN_EXE_$($_.target.name)=$(Get-LinuxPath $_.executable)" })
$failed = 0
foreach ($test in $programs | Where-Object { $_.profile.test }) {
    "== $($test.target.name)"
    wsl.exe -d $Distro --cd /tmp --exec env @variables (Get-LinuxPath $test.executable) $Filter
    if ($LASTEXITCODE -ne 0) { $failed++ }
}
if ($failed) { throw "$failed of the test programs failed" }
