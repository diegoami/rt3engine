<#
.SYNOPSIS
    Drives the real rt3play window of a fresh Go West! pair with the real
    mouse pointer, through the visible controls of the journey (#315).

.DESCRIPTION
    The clicks come from the smoke script that the journey test writes
    (RT3_SMOKE_SCRIPT): the window pixel of each control or map site, and
    what the window's title then says about the orders and the outcome.
    This script makes a fresh pair with rt3ctl, opens the window at the
    baseline size, moves the real mouse to each pixel and clicks, reads
    the title, captures the window where the script asks, closes the
    window (which saves), opens it again on the same pair and captures
    the reload.

    It needs the installation (RT3_HOME, or -Install), the release binaries
    (-Bin: rt3play.exe and rt3ctl.exe) and a desktop session: it moves
    the mouse pointer and reads the window's pixels. Captures go to -Out.

.EXAMPLE
    tools\windows-smoke.ps1 -Bin target\release -Script smoke-go-west.json -Out captures
#>
param(
    [Parameter(Mandatory = $true)][string]$Bin,
    [Parameter(Mandatory = $true)][string]$Script,
    [string]$Out = ".",
    [string]$Install = "",
    [string]$Pair = ""
)

$ErrorActionPreference = "Stop"
Add-Type -AssemblyName System.Drawing
Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
using System.Text;
public static class Win32 {
    [DllImport("user32.dll")] public static extern bool SetCursorPos(int X, int Y);
    [DllImport("user32.dll")] public static extern void mouse_event(uint dwFlags, int dx, int dy, int dwData, UIntPtr dwExtraInfo);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hWnd, out RECT lpRect);
    [DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr hWnd, ref POINT lpPoint);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr hWnd, IntPtr hWndInsertAfter, int X, int Y, int cx, int cy, uint uFlags);
    [DllImport("user32.dll", CharSet = CharSet.Auto)] public static extern int GetWindowText(IntPtr hWnd, StringBuilder lpString, int nMaxCount);
    [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr hWnd, uint Msg, IntPtr wParam, IntPtr lParam);
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
    [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X, Y; }
}
"@

if (-not $Install) {
    $found = Get-ChildItem "C:\Program Files*\GOG Galaxy\Games\*" -Directory -ErrorAction SilentlyContinue |
        Where-Object { $_.Name -eq "Railroad Tycoon 3" } | Select-Object -First 1
    if (-not $found) { throw "No installation found; pass -Install." }
    $Install = $found.FullName
}
$env:RT3_HOME = $Install
$plan = Get-Content $Script -Raw | ConvertFrom-Json
$size = $plan.size
$w, $h = $size.Split("x") | ForEach-Object { [int]$_ }
if (-not $Pair) {
    $Pair = Join-Path ([System.IO.Path]::GetTempPath()) ("rt3play-smoke-" + [System.IO.Path]::GetRandomFileName())
}
New-Item -ItemType Directory -Force -Path $Pair | Out-Null
New-Item -ItemType Directory -Force -Path $Out | Out-Null
$checkpoint = Join-Path $Pair "session.json"
$log = Join-Path $Pair "orders.jsonl"
$failures = 0

# A fresh pair, as the journey test makes it.
& "$Bin\rt3ctl.exe" sim session init --map "Go West!" --months 324 --seed 7 `
    --checkpoint $checkpoint --log $log --path $Install | Out-Null
if ($LASTEXITCODE -ne 0) { throw "rt3ctl could not make the pair." }
"pair: $Pair"

function Open-Window {
    $stdout = Join-Path $Pair "stdout.txt"
    $stderr = Join-Path $Pair "stderr.txt"
    $p = Start-Process -FilePath "$Bin\rt3play.exe" `
        -ArgumentList @("--checkpoint", $checkpoint, "--log", $log, "--size", $size, "--tick-ms", "250") `
        -PassThru -RedirectStandardOutput $stdout -RedirectStandardError $stderr
    $hwnd = [IntPtr]::Zero
    for ($i = 0; $i -lt 150; $i++) {
        $p.Refresh()
        $hwnd = $p.MainWindowHandle
        if ($hwnd -ne [IntPtr]::Zero) { break }
        Start-Sleep -Milliseconds 100
    }
    if ($hwnd -eq [IntPtr]::Zero) { $p.Kill(); throw "The window did not open." }
    Start-Sleep -Milliseconds 1500
    [Win32]::SetWindowPos($hwnd, [IntPtr]::Zero, 80, 80, 0, 0, 0x0001 -bor 0x0040) | Out-Null
    Start-Sleep -Milliseconds 500
    $wr = New-Object Win32+RECT
    [Win32]::GetWindowRect($hwnd, [ref]$wr) | Out-Null
    # Bring it to the front with a click on its title bar.
    [Win32]::SetCursorPos([int](($wr.Left + $wr.Right) / 2), [int]($wr.Top + 14)) | Out-Null
    Start-Sleep -Milliseconds 200
    [Win32]::mouse_event(0x0002, 0, 0, 0, [UIntPtr]::Zero)
    Start-Sleep -Milliseconds 150
    [Win32]::mouse_event(0x0004, 0, 0, 0, [UIntPtr]::Zero)
    Start-Sleep -Milliseconds 700
    if ([Win32]::GetForegroundWindow() -ne $hwnd) {
        $p.Kill()
        throw "The window is not in front; not clicking."
    }
    $origin = New-Object Win32+POINT
    $origin.X = 0; $origin.Y = 0
    [Win32]::ClientToScreen($hwnd, [ref]$origin) | Out-Null
    [pscustomobject]@{
        Process = $p; Hwnd = $hwnd; Ox = $origin.X; Oy = $origin.Y
        Stdout = $stdout; Stderr = $stderr
    }
}

function Close-Window($win) {
    [Win32]::PostMessage($win.Hwnd, 0x0010, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null
    if (-not $win.Process.WaitForExit(15000)) {
        $win.Process.Kill()
        $script:failures++
        "FAIL the window did not close"
    } else {
        $win.Process.WaitForExit()
        # Start-Process does not keep the process's exit code; the
        # window's own last line says what it did when it closed.
        $said = (Get-Content $win.Stdout -Raw).Trim()
        "closed; stdout: $said"
        if ($said -notmatch "orders $($plan.steps[-1].orders)\b") {
            $script:failures++
            "FAIL the window did not close on the orders it had"
        }
    }
    $errors = Get-Content $win.Stderr -Raw
    if ($errors) { "stderr: $($errors.Trim())" }
}

function Title($win) {
    $sb = New-Object System.Text.StringBuilder 1024
    [Win32]::GetWindowText($win.Hwnd, $sb, 1024) | Out-Null
    $sb.ToString()
}

function Shot($win, [string]$name) {
    $bmp = New-Object System.Drawing.Bitmap($w, $h)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.CopyFromScreen($win.Ox, $win.Oy, 0, 0, (New-Object System.Drawing.Size($w, $h)))
    $g.Dispose()
    $bmp.Save((Join-Path $Out "$name.png"), [System.Drawing.Imaging.ImageFormat]::Png)
    $bmp.Dispose()
    "captured $name.png"
}

function Check([string]$name, [string]$title, [int]$orders, [string]$outcome) {
    $ok = ($title -match "\| $orders order\(s\) \|") -and ($title -like "*outcome: $outcome*")
    if (-not $ok) { $script:failures++ }
    $mark = if ($ok) { "ok  " } else { "FAIL" }
    "$mark $name | $orders order(s), outcome $outcome | $(($title -replace ' \| objective:.*', ''))"
}

# The journey: each step of the script, with the real mouse.
$win = Open-Window
"window $size : client origin ($($win.Ox), $($win.Oy))"
Shot $win "opening"
foreach ($step in $plan.steps) {
    [Win32]::SetCursorPos(($win.Ox + $step.x), ($win.Oy + $step.y)) | Out-Null
    Start-Sleep -Milliseconds 400
    if ($step.click) {
        [Win32]::mouse_event(0x0002, 0, 0, 0, [UIntPtr]::Zero)
        Start-Sleep -Milliseconds 150
        [Win32]::mouse_event(0x0004, 0, 0, 0, [UIntPtr]::Zero)
    }
    Start-Sleep -Milliseconds 900
    Check $step.name (Title $win) $step.orders $step.outcome
    if ($step.capture) { Shot $win $step.capture }
}
Close-Window $win

# The reload: the same pair, opened again.
$win = Open-Window
$last = $plan.steps[-1]
Start-Sleep -Milliseconds 800
Check "reload" (Title $win) $last.orders $last.outcome
Shot $win "reload"
Close-Window $win

if ($failures -gt 0) { "$failures check(s) failed"; exit 1 }
"all checks passed"
