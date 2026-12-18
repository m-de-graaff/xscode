<#
.SYNOPSIS
Checks that killing the app loses no edits (the P13 "done when").

.DESCRIPTION
Starts the app with a new, empty --user-data-dir on a new file, types into it, waits for the
backup, and kills the process. Starts it again and checks that the text is back, unsaved, with the
file on disk as it was. The window is moved onto the leftmost screen. Then closes the window the way the close button does (WM_CLOSE) and checks
that it closes without a question and keeps the backup. Prints one PASS or FAIL line per case and
exits 1 on any FAIL.
#>
param(
    [string]$Exe = (Join-Path $PSScriptRoot '..\target\debug\app.exe'),
    # A --user-data-dir whose saved window placement the first start uses, so that the window
    # opens on that screen from the start.
    [string]$StartFrom
)
$ErrorActionPreference = 'Stop'

Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class XsKeys {
    [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr hWnd, uint msg, IntPtr wParam, IntPtr lParam);
    [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr value);
    [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr hWnd, IntPtr insertAfter, int x, int y, int cx, int cy, uint flags);
}
'@
# Per-monitor DPI aware (-4), so the screens are in device pixels.
[void][XsKeys]::SetProcessDpiAwarenessContext([IntPtr]-4)
Add-Type -AssemblyName System.Windows.Forms
$area = ([System.Windows.Forms.Screen]::AllScreens | Sort-Object { $_.Bounds.X } | Select-Object -First 1).WorkingArea
$SWP_NOSIZE_NOZORDER = 0x0005

$WM_CHAR = 0x0102
$WM_CLOSE = 0x0010
$DIRTY = [char]0x25CF
$Exe = (Resolve-Path $Exe).Path

$root = Join-Path ([IO.Path]::GetTempPath()) "xscode-hot-exit-$PID"
$dataDir = Join-Path $root 'user-data'
$file = Join-Path $root 'a.txt'
New-Item -ItemType Directory -Force $root | Out-Null
if ($StartFrom) {
    New-Item -ItemType Directory -Force $dataDir | Out-Null
    Copy-Item (Join-Path $StartFrom 'state.redb') $dataDir
}
[IO.File]::WriteAllText($file, 'one')

function Start-App {
    $p = Start-Process -FilePath $Exe -ArgumentList @('--user-data-dir', "`"$dataDir`"", "`"$file`"") -NoNewWindow -PassThru
    $deadline = (Get-Date).AddSeconds(30)
    while ($p.MainWindowHandle -eq [IntPtr]::Zero) {
        if ($p.HasExited) { throw "the app exited with code $($p.ExitCode) before showing a window" }
        if ((Get-Date) -gt $deadline) { throw 'no window within 30 s' }
        Start-Sleep -Milliseconds 100
        $p.Refresh()
    }
    [void][XsKeys]::SetWindowPos($p.MainWindowHandle, [IntPtr]::Zero, $area.X + 100, $area.Y + 100, 0, 0, $SWP_NOSIZE_NOZORDER)
    $p
}

# Waits until the window title is this, and returns whether it got there.
function Wait-Title($p, [string]$title) {
    $deadline = (Get-Date).AddSeconds(10)
    while ((Get-Date) -lt $deadline) {
        $p.Refresh()
        if ($p.MainWindowTitle -eq $title) { return $true }
        Start-Sleep -Milliseconds 100
    }
    Write-Host "  the title is '$($p.MainWindowTitle)'"
    $false
}

$failures = 0
function Report([string]$name, [bool]$passed) {
    if ($passed) { Write-Host "PASS $name" } else { Write-Host "FAIL $name"; $script:failures++ }
}

try {
    $p = Start-App
    [void](Wait-Title $p 'a.txt - xscode')
    foreach ($c in 'typed '.ToCharArray()) {
        [void][XsKeys]::PostMessage($p.MainWindowHandle, $WM_CHAR, [IntPtr][int]$c, [IntPtr]1)
    }
    $typed = Wait-Title $p "$DIRTY a.txt - xscode"
    # The backup is written a second after the last change.
    Start-Sleep -Seconds 3
    Stop-Process -Id $p.Id -Force
    $p.WaitForExit()
    $backups = Get-ChildItem (Join-Path $dataDir 'Backups') -Recurse -File -ErrorAction SilentlyContinue
    $backedUp = $typed -and ($backups | Where-Object { (Get-Content -Raw $_.FullName) -match 'typed one$' })
    Report 'a backup is written while typing' ([bool]$backedUp)

    $p = Start-App
    $restored = Wait-Title $p "$DIRTY a.txt - xscode"
    $unchanged = [IO.File]::ReadAllText($file) -eq 'one'
    Report 'killing the process loses no edits' ($restored -and $unchanged)

    [void][XsKeys]::PostMessage($p.MainWindowHandle, $WM_CLOSE, [IntPtr]::Zero, [IntPtr]::Zero)
    $closed = $p.WaitForExit(10000)
    if (-not $closed) { $p.Kill() }
    $kept = @(Get-ChildItem (Join-Path $dataDir 'Backups') -Recurse -File -ErrorAction SilentlyContinue).Count -eq 1
    Report 'closing keeps the backup and asks nothing' ($closed -and $kept)
} finally {
    Get-Process -Id $p.Id -ErrorAction SilentlyContinue | Stop-Process -Force
    Start-Sleep -Milliseconds 500
    Remove-Item -Recurse -Force $root -ErrorAction SilentlyContinue
}

if ($failures -gt 0) { exit 1 }
