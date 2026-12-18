<#
.SYNOPSIS
Checks that the app reopens where it was closed (the P05 "done when").

.DESCRIPTION
Starts the app with a new, empty --user-data-dir, moves and resizes its window, closes it the way
the close button does (WM_CLOSE), starts it again and compares the placement Windows reports
(restore rectangle and maximized state). The window is moved onto the leftmost screen. Then the same with the window maximized. Prints one PASS
or FAIL line per case and exits 1 on any FAIL.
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
public static class XsWin {
    [StructLayout(LayoutKind.Sequential)]
    public struct RECT { public int Left, Top, Right, Bottom; }
    [StructLayout(LayoutKind.Sequential)]
    public struct POINT { public int X, Y; }
    [StructLayout(LayoutKind.Sequential)]
    public struct WINDOWPLACEMENT {
        public int length; public int flags; public int showCmd;
        public POINT ptMinPosition; public POINT ptMaxPosition; public RECT rcNormalPosition;
    }
    [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr value);
    [DllImport("user32.dll")] public static extern bool GetWindowPlacement(IntPtr hWnd, ref WINDOWPLACEMENT placement);
    [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr hWnd, IntPtr insertAfter, int x, int y, int cx, int cy, uint flags);
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr hWnd, int cmd);
    [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr hWnd, uint msg, IntPtr wParam, IntPtr lParam);
}
'@
# Per-monitor DPI aware (-4), so the numbers are device pixels on every display.
[void][XsWin]::SetProcessDpiAwarenessContext([IntPtr]-4)

$SW_MAXIMIZE = 3
$SW_SHOWMAXIMIZED = 3
$WM_CLOSE = 0x0010
$SWP_NOZORDER_NOACTIVATE = 0x0014
$Exe = (Resolve-Path $Exe).Path
Add-Type -AssemblyName System.Windows.Forms
# Device pixels, as the process is per-monitor DPI aware.
$area = ([System.Windows.Forms.Screen]::AllScreens | Sort-Object { $_.Bounds.X } | Select-Object -First 1).WorkingArea

function Start-App([string]$dataDir) {
    $p = Start-Process -FilePath $Exe -ArgumentList @('--user-data-dir', "`"$dataDir`"") -NoNewWindow -PassThru
    $deadline = (Get-Date).AddSeconds(30)
    while ($p.MainWindowHandle -eq [IntPtr]::Zero) {
        if ($p.HasExited) { throw "the app exited with code $($p.ExitCode) before showing a window" }
        if ((Get-Date) -gt $deadline) { throw 'no window within 30 s' }
        Start-Sleep -Milliseconds 100
        $p.Refresh()
    }
    Start-Sleep -Milliseconds 500
    $p
}

function Get-Placement([IntPtr]$hwnd) {
    $wp = New-Object XsWin+WINDOWPLACEMENT
    $wp.length = [Runtime.InteropServices.Marshal]::SizeOf($wp)
    if (-not [XsWin]::GetWindowPlacement($hwnd, [ref]$wp)) { throw 'GetWindowPlacement failed' }
    [pscustomobject]@{
        Maximized = $wp.showCmd -eq $SW_SHOWMAXIMIZED
        Left = $wp.rcNormalPosition.Left
        Top = $wp.rcNormalPosition.Top
        Right = $wp.rcNormalPosition.Right
        Bottom = $wp.rcNormalPosition.Bottom
    }
}

function Close-App($p) {
    [void][XsWin]::PostMessage($p.MainWindowHandle, $WM_CLOSE, [IntPtr]::Zero, [IntPtr]::Zero)
    if (-not $p.WaitForExit(10000)) { $p.Kill(); throw 'the app did not exit within 10 s of WM_CLOSE' }
}

$failures = 0
function Compare-Placement([string]$name, $closed, $reopened) {
    # Logical-pixel floats round-trip through device pixels: allow 2 px.
    $near = { param($a, $b) [Math]::Abs($a - $b) -le 2 }
    $same = ($closed.Maximized -eq $reopened.Maximized) -and
        (& $near $closed.Left $reopened.Left) -and (& $near $closed.Top $reopened.Top) -and
        (& $near $closed.Right $reopened.Right) -and (& $near $closed.Bottom $reopened.Bottom)
    if ($same) {
        Write-Host "PASS $name"
    } else {
        Write-Host "FAIL $name`n  closed:   $closed`n  reopened: $reopened"
        $script:failures++
    }
}

$dataDir = Join-Path ([IO.Path]::GetTempPath()) ("xscode-restore-" + [guid]::NewGuid())
$app = $null
try {
    if ($StartFrom) {
        New-Item -ItemType Directory -Force $dataDir | Out-Null
        Copy-Item (Join-Path $StartFrom 'state.redb') $dataDir
    }
    $app = Start-App $dataDir
    [void][XsWin]::SetWindowPos($app.MainWindowHandle, [IntPtr]::Zero, $area.X + 200, $area.Y + 150, 1000, 700, $SWP_NOZORDER_NOACTIVATE)
    Start-Sleep -Milliseconds 500
    $closed = Get-Placement $app.MainWindowHandle
    Close-App $app
    $app = Start-App $dataDir
    Compare-Placement 'moved and resized window' $closed (Get-Placement $app.MainWindowHandle)

    [void][XsWin]::ShowWindow($app.MainWindowHandle, $SW_MAXIMIZE)
    Start-Sleep -Milliseconds 500
    $closed = Get-Placement $app.MainWindowHandle
    Close-App $app
    $app = Start-App $dataDir
    Compare-Placement 'maximized window' $closed (Get-Placement $app.MainWindowHandle)
    Close-App $app
    $app = $null
} finally {
    if ($app -and -not $app.HasExited) { $app.Kill() }
    Remove-Item -Recurse -Force $dataDir -ErrorAction SilentlyContinue
}
if ($failures -gt 0) { exit 1 }
