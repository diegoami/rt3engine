<#
.SYNOPSIS
    Replays the interrupted Go West! journey (P5, #349) in the real rt3play
    window with the real mouse pointer: three processes, no key.

.DESCRIPTION
    The plan comes from the rehearsal test, on any machine with the
    installation:

        $env:RT3_REHEARSAL = "plans"
        cargo test -p rt3play --test rehearsal

    It writes a folder for each game (with costs at 800x600, a sandbox at
    1280x960): the pixel of each click, what the window's title then says, and
    the picture the window then shows.

    Each process starts at the launcher (through play.cmd, with -PlayCmd). While
    the clock has not run, the window's pixels are compared with the test's
    picture: they say what was lettered and drawn, whatever the title says.
    A game must be opened with exactly what it was closed with, and must have
    been closed once with three orders and no medal before the train is
    bought. record.json in -Out holds what was seen.

    It needs the installation (RT3_HOME, or -Install), the release binaries
    (-Bin: rt3play.exe and rt3ctl.exe) and a desktop session: it moves the
    mouse pointer and reads the window's pixels, so leave the mouse alone while
    it runs (two to six minutes). The captures in -Out show the installation's
    art: keep them private. It is no acceptance by a person.

.EXAMPLE
    tools\windows-smoke.ps1 -Bin target\release -Plan plans\costs-800x600 -Out captures
.EXAMPLE
    tools\windows-smoke.ps1 -Bin target\release -Plan plans\costs-800x600 -Out captures-2x -Scale 2
.EXAMPLE
    tools\windows-smoke.ps1 -Record captures\record.json
    Checks a record that was made before, and opens nothing.
#>
param(
    [string]$Bin = "",
    [string]$Plan = "",
    [string]$Out = "",
    [string]$Record = "",
    [string]$Install = "",
    [int]$Scale = 1,
    [string]$PlayCmd = ""
)

$ErrorActionPreference = "Stop"

# Why the processes of a record show no interruption before the purchase, or
# nothing when they do.
function Test-Interruption($processes) {
    for ($i = 0; $i + 1 -lt $processes.Count; $i++) {
        $one = $processes[$i]; $other = $processes[$i + 1]
        if ($one.closed.orders -eq 3 -and $other.closed.orders -gt 4) {
            if ($one.outcome -ne "pending") { return "the outcome was $($one.outcome) already" }
            foreach ($key in "tick", "orders", "digest") {
                if ($one.closed.$key -ne $other.opened.$key) {
                    return "the game was not opened with the $key it was closed with"
                }
            }
            return $null
        }
    }
    "no process was closed with three orders and followed by the purchase"
}

# Why the processes of a record are not the whole journey, or nothing when they
# are: as not_the_whole_journey in journey_proof.py.
function Test-Journey($processes) {
    if ($processes.Count -lt 3) { return "$($processes.Count) process(es), not three" }
    $why = Test-Interruption $processes
    if ($why) { return $why }
    $same = { param($a, $b) $a.tick -eq $b.tick -and $a.orders -eq $b.orders -and $a.digest -eq $b.digest }
    for ($i = 0; $i -lt $processes.Count; $i++) {
        $one = $processes[$i]
        if ($i -and -not (& $same $processes[$i - 1].closed $one.opened)) {
            return "$($one.part) did not open what $($processes[$i - 1].part) closed"
        }
        if ($one.replayed -ne $one.closed.digest) { return "$($one.part): rt3ctl replays another state" }
        if ($one.outcome -ne $one.replayed_outcome) {
            return "$($one.part): the window says $($one.outcome), rt3ctl $($one.replayed_outcome)"
        }
    }
    $won = $processes[-2]; $last = $processes[-1]
    if (($won.outcome -split " in ")[0] -notin "gold", "silver", "bronze") {
        return "no medal before the last start: $($won.outcome)"
    }
    if ($last.outcome -ne $won.outcome) { return "the last start shows $($last.outcome), not $($won.outcome)" }
    if (-not (& $same $last.opened $last.closed)) { return "the last process changed the game it was to show" }
    $null
}

if ($Record) {
    $why = Test-Journey @((Get-Content $Record -Raw | ConvertFrom-Json).processes)
    if ($why) { "FAIL not the whole journey: $why"; exit 1 }
    "ok   interrupted before the purchase, won, and the same in a third process"
    exit 0
}
if (-not ($Bin -and $Plan -and $Out)) { throw "Give -Bin, -Plan and -Out, or -Record." }

Add-Type -AssemblyName System.Drawing
Add-Type -ReferencedAssemblies System.Drawing -TypeDefinition @"
using System;
using System.Drawing;
using System.Drawing.Imaging;
using System.Runtime.InteropServices;
using System.Text;
public static class Win32 {
    [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
    [DllImport("user32.dll")] public static extern bool SetCursorPos(int X, int Y);
    [DllImport("user32.dll")] public static extern void mouse_event(uint dwFlags, int dx, int dy, int dwData, UIntPtr dwExtraInfo);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hWnd, out RECT lpRect);
    [DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr hWnd, ref POINT lpPoint);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr hWnd, IntPtr hWndInsertAfter, int X, int Y, int cx, int cy, uint uFlags);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetWindowText(IntPtr hWnd, StringBuilder lpString, int nMaxCount);
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
    [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X, Y; }

    static int[] Pixels(Bitmap picture) {
        var whole = new Rectangle(0, 0, picture.Width, picture.Height);
        var data = picture.LockBits(whole, ImageLockMode.ReadOnly, PixelFormat.Format32bppRgb);
        var pixels = new int[picture.Width * picture.Height];
        Marshal.Copy(data.Scan0, pixels, 0, pixels.Length);
        picture.UnlockBits(data);
        return pixels;
    }

    // How many pixels of a frame's part differ between two pictures of it,
    // each with its own number of pixels for one of the frame's.
    public static int Differing(Bitmap one, int oneScale, Bitmap other, int otherScale, int x, int y, int w, int h) {
        int[] a = Pixels(one), b = Pixels(other);
        int count = 0;
        for (int row = y; row < y + h; row++)
            for (int column = x; column < x + w; column++)
                if (((a[row * oneScale * one.Width + column * oneScale]
                    ^ b[row * otherScale * other.Width + column * otherScale]) & 0xFFFFFF) != 0) count++;
        return count;
    }
}
"@
# Pixels are the screen's own, also where Windows enlarges programs.
[Win32]::SetProcessDPIAware() | Out-Null

if (-not $Install) { $Install = $env:RT3_HOME }
if (-not $Install) {
    $found = Get-ChildItem "C:\Program Files*\GOG Galaxy\Games\*" -Directory -ErrorAction SilentlyContinue |
        Where-Object { $_.Name -eq "Railroad Tycoon 3" } | Select-Object -First 1
    if (-not $found) { throw "No installation found; pass -Install." }
    $Install = $found.FullName
}
$journey = Get-Content (Join-Path $Plan "plan.json") -Raw | ConvertFrom-Json
$steps = @($journey.steps)
$size = $journey.size
$w, $h = $size.Split("x") | ForEach-Object { [int]$_ }
$folder = (Resolve-Path $Plan).Path
$Bin = (Resolve-Path $Bin).Path
if ($PlayCmd) {
    if ($size -ne "800x600" -or $Scale -ne 1) { throw "play.cmd opens a window of 800x600 at scale 1." }
    $PlayCmd = (Resolve-Path $PlayCmd).Path
}
New-Item -ItemType Directory -Force -Path $Out | Out-Null
$Out = (Resolve-Path $Out).Path
$saves = Join-Path $Out "saves"
if ((Test-Path $saves) -and (Get-ChildItem $saves)) { throw "$saves holds games already; name a new -Out." }
New-Item -ItemType Directory -Force -Path $saves | Out-Null
$env:RT3_HOME = $Install
$env:RT3_SAVES = $saves
$months = "January", "February", "March", "April", "May", "June", "July",
    "August", "September", "October", "November", "December"
$script:failures = @()
$processes = @()

function Check([bool]$good, [string]$words) {
    if ($good) { Write-Host "ok   $words" }
    else { Write-Host "FAIL $words"; $script:failures += $words }
}

function Wait-Until([string]$what, [int]$seconds, [scriptblock]$check) {
    $end = (Get-Date).AddSeconds($seconds)
    while ((Get-Date) -lt $end) {
        if (& $check) { return }
        Start-Sleep -Milliseconds 200
    }
    throw "${what}: not within $seconds s"
}

function Said { if (Test-Path $stdout) { Get-Content $stdout -Raw } else { "" } }

function Title {
    $text = New-Object System.Text.StringBuilder 2048
    [Win32]::GetWindowText($hwnd, $text, 2048) | Out-Null
    $text.ToString()
}

# The months since year 0 of the title's date.
function Month {
    if ((Title) -match "($($months -join '|')) (\d{4})") {
        [int]$Matches[2] * 12 + [array]::IndexOf($months, $Matches[1]) + 1
    } else { 0 }
}

function Picture {
    $at = New-Object Win32+POINT
    [Win32]::ClientToScreen($hwnd, [ref]$at) | Out-Null
    $picture = New-Object System.Drawing.Bitmap(($w * $Scale), ($h * $Scale))
    $graphics = [System.Drawing.Graphics]::FromImage($picture)
    $graphics.CopyFromScreen($at.X, $at.Y, 0, 0, $picture.Size)
    $graphics.Dispose()
    $picture
}

function Click($x, $y) {
    if ([Win32]::GetForegroundWindow() -ne $hwnd) { throw "The window is not in front; not clicking." }
    $at = New-Object Win32+POINT
    [Win32]::ClientToScreen($hwnd, [ref]$at) | Out-Null
    [Win32]::SetCursorPos(($at.X + [Math]::Floor($x * $Scale)), ($at.Y + [Math]::Floor($y * $Scale))) | Out-Null
    foreach ($kind in 0x0002, 0x0004) {
        Start-Sleep -Milliseconds 150
        [Win32]::mouse_event($kind, 0, 0, 0, [UIntPtr]::Zero)
    }
}

# What the program's lines say it holds: the first when it opened the game,
# the last when it closed it.
function Held {
    @([regex]::Matches((Said), "tick (\d+) orders (\d+) digest ([0-9a-f]{64})") | ForEach-Object {
        [pscustomobject]@{
            tick = [int]$_.Groups[1].Value; orders = [int]$_.Groups[2].Value; digest = $_.Groups[3].Value
        }
    })
}

$process = $null
try {
    $parts = @($steps | ForEach-Object { $_.part } | Select-Object -Unique)
    foreach ($part in $parts) {
        $stdout = Join-Path $Out "$part.txt"
        $stderr = Join-Path $Out "$part.errors.txt"
        $own = @(Get-Process rt3play -ErrorAction SilentlyContinue | ForEach-Object { $_.Id })
        if ($PlayCmd) {
            $started = Start-Process $PlayCmd -WindowStyle Minimized -PassThru `
                -RedirectStandardOutput $stdout -RedirectStandardError $stderr
        } else {
            $started = Start-Process (Join-Path $Bin "rt3play.exe") -PassThru `
                -ArgumentList "--size", $size, "--scale", $Scale `
                -RedirectStandardOutput $stdout -RedirectStandardError $stderr
        }
        # Asking for the handle keeps the exit code readable.
        $null = $started.Handle
        Wait-Until "${part}: the window" 60 {
            $script:process = Get-Process rt3play -ErrorAction SilentlyContinue |
                Where-Object { $_.Id -notin $own -and $_.MainWindowHandle -ne [IntPtr]::Zero } |
                Select-Object -First 1
            $null -ne $script:process
        }
        $hwnd = $process.MainWindowHandle
        Wait-Until "${part}: the launcher" 60 { (Said) -match "launcher:" }
        [Win32]::SetWindowPos($hwnd, [IntPtr]::Zero, 40, 40, 0, 0, 0x0041) | Out-Null
        Start-Sleep -Milliseconds 700
        # Bring it to the front with a click on its title bar.
        $edge = New-Object Win32+RECT
        [Win32]::GetWindowRect($hwnd, [ref]$edge) | Out-Null
        [Win32]::SetCursorPos([int](($edge.Left + $edge.Right) / 2), ($edge.Top + 14)) | Out-Null
        foreach ($kind in 0x0002, 0x0004) {
            Start-Sleep -Milliseconds 150
            [Win32]::mouse_event($kind, 0, 0, 0, [UIntPtr]::Zero)
        }
        Start-Sleep -Milliseconds 700

        $ran = $false; $first = $true; $outcome = "pending"
        foreach ($step in $steps | Where-Object { $_.part -eq $part }) {
            $name = "$part`: $($step.name)"
            $before = Picture
            if ($step.until) {
                # The month after, so that the whole month has passed.
                Wait-Until $name 900 { (Month) -gt $step.until }
                $ran = $true
                $m = $step.moves
                # The month may have passed already: then it moves next.
                Wait-Until "$name, on the map" 30 {
                    $after = Picture
                    $script:moved = [Win32]::Differing($before, $Scale, $after, $Scale, $m[0], $m[1], $m[2], $m[3])
                    $after.Dispose()
                    $script:moved -gt 0
                }
                Check ($moved -gt 0) "$name`: $moved pixels of the map moved"
                $before.Dispose()
                continue
            }
            if (-not $step.frame) { $ran = $true }
            Click $step.x $step.y
            if ($step.name -eq "quit") { $before.Dispose(); continue }
            if ($first) {
                $first = $false
                Wait-Until $name 60 { (Said) -match "opened " }
                Start-Sleep -Milliseconds 1000
            }
            Start-Sleep -Milliseconds 700
            $title = Title
            $outcome = if ($title -match "outcome: ([^|]*)") { $Matches[1].Trim() } else { "?" }
            # How long the clock ran is the machine's, so is the medal's date.
            $late = $ran -or $part -eq $parts[-1]
            $wanted = if ($late) { ($step.outcome -split " in ")[0] } else { $step.outcome }
            $good = "$title |".Contains("| $($step.orders) order(s) |") -and $outcome.StartsWith($wanted)
            $words = "$name`: $($step.orders) orders, $outcome"
            $after = Picture
            $after.Save((Join-Path $Out ("{0:00}-$part-$($step.name).png" -f ($steps.IndexOf($step) + 1))), [System.Drawing.Imaging.ImageFormat]::Png)
            if ($late) {
                $words += "; $([Win32]::Differing($before, $Scale, $after, $Scale, 0, 0, $w, $h)) pixels changed"
            } else {
                $expected = New-Object System.Drawing.Bitmap (Join-Path $folder $step.frame)
                $wrong = [Win32]::Differing($after, $Scale, $expected, 1, 0, 0, $w, $h)
                $expected.Dispose()
                $good = $good -and $wrong -eq 0
                $words += "; $wrong pixels differ from the test's"
            }
            $before.Dispose(); $after.Dispose()
            Check $good $words
        }
        if (-not $started.WaitForExit(60000)) { throw "$part`: the program did not end after Quit." }
        Check ($started.ExitCode -eq 0) "$part`: the process ended with $($started.ExitCode)"
        $process = $null
        $held = Held
        if ($held.Count -lt 2) { throw "$part`: the program did not say what it opened and closed." }
        $game = Get-ChildItem $saves -Filter *.json | Sort-Object LastWriteTime | Select-Object -Last 1
        $again = & (Join-Path $Bin "rt3ctl.exe") sim session resume --json --checkpoint $game.FullName `
            --log ($game.FullName -replace "\.json$", ".orders.jsonl") | Select-Object -Last 1 | ConvertFrom-Json
        $processes += [pscustomobject]@{
            part = $part; opened = $held[0]; closed = $held[-1]; outcome = $outcome
            date = $again.date; replayed = $again.state_sha256; replayed_outcome = $again.outcome
        }
        Check ($again.state_sha256 -eq $held[-1].digest) "$part`: rt3ctl replays the digest it was closed with"
        if ($processes.Count -gt 1) {
            $last = $processes[-2]
            Check (($last.closed | ConvertTo-Json) -eq ($held[0] | ConvertTo-Json)) `
                "$part`: opened with what $($last.part) closed with"
        }
    }
    $why = Test-Interruption $processes
    Check (-not $why) "interrupted before the purchase$(if ($why) { ": $why" })"
    $why = Test-Journey $processes
    Check (-not $why) "three processes, a medal, and the same game and medal in the last$(if ($why) { ": $why" })"
    # The older proof, a restart after the medal only, must not pass.
    Check ([bool](Test-Interruption @($processes | Select-Object -Skip 1))) `
        "a restart after the medal alone is no interruption"
} catch {
    Check $false "stopped: $_"
} finally {
    if ($process -and -not $process.HasExited) { $process.Kill() }
    [pscustomobject]@{
        plan = Split-Path $folder -Leaf; scale = $Scale; windows = [Environment]::OSVersion.VersionString
        playCmd = [bool]$PlayCmd; processes = $processes; failures = @($script:failures)
    } | ConvertTo-Json -Depth 5 | Set-Content (Join-Path $Out "record.json") -Encoding ASCII
}
if ($script:failures.Count) { "$($script:failures.Count) check(s) failed"; exit 1 }
"all checks passed"
