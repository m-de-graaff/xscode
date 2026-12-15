<#
.SYNOPSIS
Prepares VS Code 1.150.0 for the benchmarks (docs/reference/benchmarks.md).

.DESCRIPTION
Downloads the pinned release zip, which never updates itself, to <Root>\vscode-1.150.0, and
creates two profiles under <Root>\profiles, each with its own user-data and extensions folder:
  bare   only the WSL extension, so WSL projects can open; built-in extensions stay on
  daily  the extensions of your everyday VS Code (code --list-extensions), plus the WSL extension
Both get the same settings.json, which turns off what would make runs differ: restored windows,
the startup editor, hot exit, update and extension checks, telemetry, the workspace trust prompt.
Safe to run again: it keeps the download and reinstalls the extensions.
#>
param(
    [string]$Root = 'D:\bench',
    # Defaults to the extensions of the VS Code on PATH.
    [string[]]$DailyExtensions
)
$ErrorActionPreference = 'Stop'
if (-not $PSBoundParameters.ContainsKey('DailyExtensions')) {
    $null = Get-Command code -ErrorAction Stop
    $DailyExtensions = @(code --list-extensions)
    if ($LASTEXITCODE -ne 0 -or $DailyExtensions.Count -eq 0) {
        throw 'code --list-extensions listed nothing; pass -DailyExtensions'
    }
}
$version = '1.150.0'
$vscode = Join-Path $Root "vscode-$version"
$cli = Join-Path $vscode 'bin\code.cmd'

if (-not (Test-Path (Join-Path $vscode 'Code.exe'))) {
    New-Item -ItemType Directory -Force $Root | Out-Null
    $zip = Join-Path $Root "vscode-$version.zip"
    Invoke-WebRequest "https://update.code.visualstudio.com/$version/win32-x64-archive/stable" -OutFile $zip
    Expand-Archive $zip $vscode
    Remove-Item $zip
}
if (-not (Test-Path (Join-Path $vscode 'Code.exe'))) { throw "Code.exe is not at the top of $vscode" }

$settings = [ordered]@{
    'window.restoreWindows'             = 'none'
    'workbench.startupEditor'           = 'none'
    'files.hotExit'                     = 'off'
    'update.mode'                       = 'none'
    'telemetry.telemetryLevel'          = 'off'
    'extensions.autoUpdate'             = $false
    'extensions.autoCheckUpdates'       = $false
    'extensions.ignoreRecommendations'  = $true
    'workbench.enableExperiments'       = $false
    'workbench.tips.enabled'            = $false
    'security.workspace.trust.enabled'  = $false
} | ConvertTo-Json

$wsl = 'ms-vscode-remote.remote-wsl'
$profiles = [ordered]@{
    bare  = @($wsl)
    daily = @($wsl) + @($DailyExtensions | Where-Object { $_ -and $_ -ne $wsl })
}
foreach ($name in $profiles.Keys) {
    $userData = Join-Path $Root "profiles\$name\user-data"
    $extensions = Join-Path $Root "profiles\$name\extensions"
    New-Item -ItemType Directory -Force (Join-Path $userData 'User'), $extensions | Out-Null
    [IO.File]::WriteAllText((Join-Path $userData 'User\settings.json'), ($settings -replace "`r`n", "`n") + "`n")
    foreach ($id in $profiles[$name]) {
        & $cli --user-data-dir $userData --extensions-dir $extensions --install-extension $id --force | Out-Null
        if ($LASTEXITCODE -ne 0) { throw "installing $id into the $name profile failed" }
    }
    $installed = & $cli --user-data-dir $userData --extensions-dir $extensions --list-extensions --show-versions
    "${name}: $($installed -join ', ')"
}
"VS Code: $((& $cli --version) -join ' ')"
