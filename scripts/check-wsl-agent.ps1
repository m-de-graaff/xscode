<#
.SYNOPSIS
Checks that the app connects to a WSL distro that has never seen it, upgrades its agent there, and uses
the files there.

.DESCRIPTION
Makes a new distro, xscode-check, from a root file system, and removes it at the end. No other distro
is touched, and no window opens. Prints OK or FAIL per check, and exits 1 when one failed.
Build the app first: cargo build -p app.

.EXAMPLE
scripts/check-wsl-agent.ps1
scripts/check-wsl-agent.ps1 -RootFs D:\ubuntu-base-24.04-base-amd64.tar.gz
#>
param(
    [string]$App = "$PSScriptRoot/../target/debug/app.exe",
    # The .tar or .tar.gz of a distro. Alpine is downloaded when this is empty.
    [string]$RootFs = ''
)
$ErrorActionPreference = 'Stop'
$env:WSL_UTF8 = '1'
$distro = 'xscode-check'
$App = (Resolve-Path $App).Path

if ((wsl.exe --list --quiet) -contains $distro) {
    throw "There is a distro $distro already. If an earlier check left it: wsl --unregister $distro"
}
$folder = Join-Path ([IO.Path]::GetTempPath()) "xscode-check-$PID"
New-Item -ItemType Directory $folder | Out-Null

$script:failed = 0
function Test-That([string]$what, [bool]$holds, $found) {
    if ($holds) { "OK: $what" } else { $script:failed++; "FAIL: $what. Found: $found" }
}
function Connect-Agent([string]$to = $distro) {
    $time = [Diagnostics.Stopwatch]::StartNew()
    $said = (& $App --check-wsl $to 2>&1) -join "`n"
    [pscustomobject]@{ Said = $said; Code = $LASTEXITCODE; Ms = $time.ElapsedMilliseconds }
}
function Invoke-Distro([string]$command) { (wsl.exe -d $distro --exec sh -c $command) -join "`n" }

try {
    if (-not $RootFs) {
        $RootFs = Join-Path $folder 'alpine.tar.gz'
        $url = 'https://dl-cdn.alpinelinux.org/alpine/v3.25/releases/x86_64/alpine-minirootfs-3.25.1-x86_64.tar.gz'
        Invoke-WebRequest $url -OutFile $RootFs
        $hash = (Get-FileHash $RootFs -Algorithm SHA256).Hash
        if ($hash -ne 'b1382140c8e6c1b83d2aa7a1e2f1ea96d049110e9e75f79ea64af63ec0fa5a53') {
            throw "The download is not the Alpine that was expected: $hash"
        }
    }
    wsl.exe --import $distro (Join-Path $folder 'distro') $RootFs --version 2 | Out-Null
    if ($LASTEXITCODE -ne 0) { throw 'wsl --import failed' }

    $expected = '^agent \S+ on linux x86_64, (/root/\.xscode-server/[^/]+)/agent\nfiles work: (.+)$'
    $first = Connect-Agent
    Test-That "a new distro connects ($($first.Ms) ms)" ($first.Code -eq 0 -and $first.Said -match $expected) $first.Said
    if ($script:failed) { exit 1 }
    $current = $Matches[1]
    "    files: $($Matches[2])"

    $inode = Invoke-Distro "stat -c %i $current/agent"
    $second = Connect-Agent
    $after = Invoke-Distro "stat -c %i $current/agent"
    Test-That "it connects again without installing ($($second.Ms) ms)" ($second.Code -eq 0 -and $inode -eq $after) "$($second.Said) $inode $after"

    Invoke-Distro "mv $current /root/.xscode-server/0.0.0-old" | Out-Null
    $upgrade = Connect-Agent
    $names = Invoke-Distro 'ls /root/.xscode-server'
    Test-That "an older agent is replaced ($($upgrade.Ms) ms)" ($upgrade.Code -eq 0 -and $names -eq (Split-Path $current -Leaf)) "$($upgrade.Said) $names"

    Invoke-Distro ": > $current/agent" | Out-Null
    $repair = Connect-Agent
    Test-That 'a damaged agent is installed again' ($repair.Code -eq 0) $repair.Said

    $left = Invoke-Distro 'ls /tmp'
    Test-That 'the check leaves no files behind' (-not $left) $left

    Start-Sleep -Milliseconds 500
    $running = Invoke-Distro 'ls -l /proc/[0-9]*/exe 2>/dev/null | grep xscode-server'
    Test-That 'no agent stays behind' (-not $running) $running

    $missing = Connect-Agent 'xscode-no-such-distro'
    Test-That 'a distro that is not there is an error' ($missing.Code -eq 1 -and $missing.Said -match 'WSL_E_DISTRO_NOT_FOUND') $missing.Said
} finally {
    if ((wsl.exe --list --quiet) -contains $distro) { wsl.exe --unregister $distro | Out-Null }
    Remove-Item -Recurse -Force $folder
}
if ($script:failed) { exit 1 }
