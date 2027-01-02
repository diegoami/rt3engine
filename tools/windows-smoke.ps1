<#
.SYNOPSIS
    Replays a rehearsed journey (P5, #349; #412) in the real rt3play window with
    the real mouse pointer: several processes, no key. The plan says which: Go
    West!, interrupted before the purchase and won, or the opening years of
    Eastern Canada.

.DESCRIPTION
    The plan comes from the rehearsal test, on any machine with the
    installation:

        $env:RT3_REHEARSAL = "plans"
        cargo test -p rt3play --test rehearsal

    It writes a folder for each game (Go West! with costs at 800x600 and as a
    sandbox at 1280x960, Eastern Canada with costs at 800x600): the pixel of each click, what the window's title then says, and
    the picture the window then shows.

    Each process starts at the launcher (through play.cmd, with -PlayCmd). While
    the clock has not run, the window's pixels are compared with the test's
    picture: they say what was lettered and drawn, whatever the title says.
    After it the pictures differ by the day and what goes with it: how many pixels do is
    written down and not judged, and the last lines and record.json name each picture that
    was not compared. What stands open over the world is compared at every click.
    A game must be opened with exactly what it was closed with. Whatever the
    plan asks for, the record must hold all that belongs to its kind, as in
    journey_proof.py. Go West!: closed once with three orders and no medal
    before the train is bought, and won. record.json in -Out holds what was seen.

    Played together with the bot each step is one click, after which the window comes to
    stand still: at once, or at what the next days bring. The bot works as a month begins, and
    the player answers while the clock stands, so the state is the plan's whatever the
    machine's clock did, and is compared: orders, month, what is open, the panel's pixels and
    all outside the world.

    Once the clock runs, news comes on the machine's own day: it is read when the
    program says that it is open, and a question the plan does not wait for fails
    the run.

    A plan of the kind start-screen needs no installation: it clicks through the start
    screen alone, as the project's own checks do on Windows.

    Where a graphics card draws the world, the part of the window in which the world is
    seen is not compared, for its sea moves. The rest is. A card has another camera than the
    processor, so the plan must be made by the same: RT3_REHEARSAL_RENDERER=auto for the
    test, as windows-play.ps1 does.

    Windows enlarges a program like this one on a screen set to more than 100 %. The script
    has it opened at its own size, so that a pixel is a pixel. Where Windows enlarges it all
    the same, the clicks are placed by the window's real size, no picture can be compared, and
    the run fails for that: set the screen to 100 % for it.

    It needs the installation (RT3_HOME, or -Install), the release binaries
    (-Bin: rt3play.exe and rt3ctl.exe) and a desktop session: it moves the
    mouse pointer and reads the window's pixels, so leave the mouse alone while
    it runs (two to six minutes). A bump does no harm: a window that was moved, resized,
    covered or left is put back, the pointer too, and the step is looked at again.
    -Disturb does all that to it at each step, to show that it holds. The captures in -Out show the installation's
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
    [string]$Renderer = "",
    [string]$PlayCmd = "",
    [switch]$Disturb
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

# The months of "January 1895" since the year 0, or 0.
$months = "January", "February", "March", "April", "May", "June", "July",
    "August", "September", "October", "November", "December"
function Get-Months([string]$date) {
    if ($date -cmatch "^($($months -join '|')) (\d+)$") {
        [int]$Matches[2] * 12 + [array]::IndexOf($months, $Matches[1]) + 1
    } else { 0 }
}

# Why the processes of a record are not all of the opening years, or nothing when they
# are: as not_the_opening_years in journey_proof.py.
function Test-OpeningYears($processes) {
    $list = @(
        @{ part = "build"
           orders = "issue-bond", "build-trackside-station", "build-trackside-station", "build-track-path"
           seen = "bonds", "briefing", "company money", "news: newspaper", "question of money" }
        @{ part = "play"
           orders = "buy-train", "choose-cargo", "assign-schedule", "build-service",
               "build-service", "build-service", "buy-industry"
           seen = "cargo choice", "company money", "industry", "ledger", "news: question",
               "question of industry", "train window" }
        @{ part = "answer"; orders = @("answer-choice"); seen = "news: newspaper", "news: question" }
        @{ part = "return"; orders = @(); seen = @("company money") }
    )
    if ($processes.Count -ne $list.Count) { return "$($processes.Count) process(es), not $($list.Count)" }
    $same = { param($a, $b) $a.tick -eq $b.tick -and $a.orders -eq $b.orders -and $a.digest -eq $b.digest }
    for ($i = 1; $i -lt $processes.Count; $i++) {
        if (-not (& $same $processes[$i - 1].closed $processes[$i].opened)) {
            return "$($processes[$i].part) did not open what $($processes[$i - 1].part) closed"
        }
    }
    $count = 0
    for ($i = 0; $i -lt $list.Count; $i++) {
        $one = $processes[$i]; $part = $list[$i].part; $orders = @($list[$i].orders)
        if ($one.part -cne $part) { return "$($one.part) stands where $part belongs" }
        if (-not "$($one.game)".StartsWith("eastern-canada-")) { return "${part}: $($one.game) is another scenario" }
        if ($one.replayed -ne $one.closed.digest) { return "${part}: rt3ctl replays another state" }
        if ($one.outcome -cne "pending" -or $one.replayed_outcome -cne "pending") {
            return "${part}: the window says $($one.outcome), rt3ctl $($one.replayed_outcome), not pending"
        }
        $given = @($one.ordered | Where-Object { $null -ne $_ } | ForEach-Object { $_.kind })
        if (($given -join ", ") -cne ($orders -join ", ")) {
            return "${part}: ordered $($given -join ', '), not $($orders -join ', ')"
        }
        if ($one.opened.orders -ne $count) { return "${part}: opened with $($one.opened.orders) orders, not $count" }
        $count += $orders.Count
        if ($one.closed.orders -ne $count) { return "${part}: closed with $($one.closed.orders) orders, not $count" }
        foreach ($order in $one.ordered) {
            if ($order.tick -lt $one.opened.tick -or $order.tick -gt $one.closed.tick) {
                return "${part}: $($order.kind) at tick $($order.tick), when it did not run"
            }
        }
        $all = @($one.shown | ForEach-Object { $_ })
        $missing = @($list[$i].seen | Where-Object { $_ -cnotin $all })
        if ($missing.Count) { return "${part}: never seen: $($missing -join ', ')" }
    }
    $build, $play, $answer, $last = $processes
    if ($build.opened.tick -or $build.closed.tick) { return "build: the clock ran before the line was laid" }
    if (@($play.ordered | Select-Object -First 3 | Where-Object { $_.tick }).Count) {
        return "play: the clock ran before the train was sent"
    }
    $farm = $play.ordered[-1].tick
    if ($farm -lt 360) { return "play: the industry was bought at tick $farm, within the year" }
    if ((Get-Months $play.date) -ne (Get-Months "January 1895")) {
        return "play: closed in $($play.date), not as January 1895 asks"
    }
    # Under the file menu, by which one quits, the question waits (#769).
    $before = $null
    foreach ($state in $play.shown) { if ("$state" -cne "file menu") { $before = @($state) } }
    if ($before -cnotcontains "news: question") { return "play: not closed at the question" }
    if (@($answer.shown[0]) -cnotcontains "news: question") { return "answer: the question did not come back" }
    if (@($answer.ordered)[0].tick -ne $answer.opened.tick) {
        return "answer: the clock ran before the question was answered"
    }
    if ((Get-Months $answer.date) -le (Get-Months "January 1898")) {
        return "answer: closed in $($answer.date), before the papers of 1898"
    }
    if (@($last.shown | ForEach-Object { $_ }) -ccontains "news: question") { return "return: it was asked again" }
    if (-not (& $same $last.opened $last.closed)) { return "the last process changed the game it was to show" }
    $null
}

# Why the processes of a record are not some years together with the bot, or nothing.
function Test-Together($processes) {
    $parts = "begin", "go-on", "return"
    if ($processes.Count -ne 3) { return "$($processes.Count) process(es), not three" }
    for ($i = 0; $i -lt 3; $i++) {
        $one = $processes[$i]; $part = $parts[$i]
        if ($one.part -cne $part) { return "$($one.part) stands where $part belongs" }
        if ($one.replayed -ne $one.closed.digest) { return "${part}: rt3ctl replays another state" }
        if ($one.outcome -cne $one.replayed_outcome) {
            return "${part}: the window says $($one.outcome), rt3ctl $($one.replayed_outcome)"
        }
        $before = if ($i) { $processes[$i - 1].closed } else { $null }
        if ($before) {
            foreach ($key in "tick", "orders", "digest") {
                if ($before.$key -ne $one.opened.$key) { return "$part did not open what was closed" }
            }
        }
        if (@($one.shown | ForEach-Object { $_ }) -cnotcontains "plan of the month") {
            return "${part}: the bot never asked"
        }
    }
    $begin, $on, $last = $processes
    if ($begin.opened.orders -or $begin.opened.tick) { return "begin: no new game" }
    if ($on.closed.orders -le $begin.closed.orders) { return "go-on: nothing was ordered" }
    if ($on.closed.tick -lt 3 * 360) { return "go-on: closed at tick $($on.closed.tick), within three years" }
    if ($last.asked -lt 10) { return "the record has $($last.asked) question(s), not ten" }
    if ($last.closed.digest -ne $last.opened.digest) { return "the last process changed the game it was to show" }
    $null
}

# Why the processes of a record are no start screen that was clicked through and left.
function Test-StartScreen($processes) {
    if ($processes.Count -ne 1) { return "$($processes.Count) process(es), not one" }
    if ($processes[0].ended -ne 0) { return "the program ended with $($processes[0].ended)" }
    if ($processes[0].steps -lt 4) { return "$($processes[0].steps) step(s), not four" }
    $null
}

# Why the record is not the whole of a plan's kind, or nothing.
function Test-Whole([string]$kind, $processes) {
    switch -CaseSensitive ($kind) {
        "go-west" { return Test-Journey $processes }
        "opening-years" { return Test-OpeningYears $processes }
        "start-screen" { return Test-StartScreen $processes }
        "together" { return Test-Together $processes }
    }
    "no list for a journey of the kind '$kind'"
}
$wholes = @{
    "go-west" = "three processes, a medal, and the same game and medal in the last"
    "opening-years" = "all that belongs to opening-years"
    "start-screen" = "the start screen was clicked through and left"
    "together" = "years together with the bot, closed at its question and opened at it"
}

if ($Record) {
    $made = Get-Content $Record -Raw | ConvertFrom-Json
    # A record from before the plans named their kind is of Go West!.
    $kind = if ($made.PSObject.Properties["kind"]) { "$($made.kind)" } else { "go-west" }
    $why = Test-Whole $kind @($made.processes)
    if ($why) { "FAIL not the whole journey: $why"; exit 1 }
    "ok   $($wholes[$kind])"
    if ($made.PSObject.Properties["pictures"]) {
        foreach ($one in @($made.pictures | Where-Object { -not $_.compared })) {
            "     not compared with the test's: $($one.picture), $($one.told)"
        }
    } else { "     it does not say which pictures were compared: after the clock ran none was" }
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
    [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr hWnd, out RECT lpRect);
    [DllImport("user32.dll")] public static extern bool GetCursorPos(out POINT lpPoint);
    [DllImport("user32.dll")] public static extern int GetSystemMetrics(int nIndex);
    [DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr hWnd, ref POINT lpPoint);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint lpdwProcessId);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr hWnd, int nCmdShow);
    [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern bool IsZoomed(IntPtr hWnd);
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

$journey = Get-Content (Join-Path $Plan "plan.json") -Raw | ConvertFrom-Json
$steps = @($journey.steps)
$kind = "$($journey.kind)"
$startOnly = $kind -ceq "start-screen"
if ($startOnly) {
    # The plan's pictures are of a machine without the game.
    foreach ($name in "RT3_HOME", "RT3_HOME_106", "RT3_HOME_106_FULL") {
        Remove-Item "Env:$name" -ErrorAction SilentlyContinue
    }
} elseif (-not $Install) { $Install = $env:RT3_HOME }
if (-not $Install -and -not $startOnly) {
    $found = Get-ChildItem "C:\Program Files*\GOG Galaxy\Games\*" -Directory -ErrorAction SilentlyContinue |
        Where-Object { $_.Name -eq "Railroad Tycoon 3" } | Select-Object -First 1
    if (-not $found) { throw "No installation found; pass -Install." }
    $Install = $found.FullName
}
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
if (-not $startOnly) { $env:RT3_HOME = $Install }
# The start screen names the folder: in the plan's pictures it is called so.
$env:RT3_SAVES = if ($startOnly) { "saves" } else { $saves }
# How many of the screen's pixels Windows makes of one of the program's.
$real = 1.0
# What the program says of who draws the world.
$drawn = ""
$script:failures = @()
$processes = @()

function Check([bool]$good, [string]$words) {
    if ($good) { Write-Host "ok   $words" }
    else { Write-Host "FAIL $words"; $script:failures += $words }
}

# Each picture that was taken, and whether it was held against the test's. One that was not
# is told at the end: it has shown nothing yet (#770).
$pictures = @()
function Keep($after, $step, [string]$part, $compared, [string]$told) {
    $file = "{0:00}-$part-$($step.name).png" -f ($steps.IndexOf($step) + 1)
    $after.Save((Join-Path $Out $file), [System.Drawing.Imaging.ImageFormat]::Png)
    $script:pictures += [pscustomobject]@{ picture = $file; compared = [bool]$compared; told = $told }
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

# Where the window stood as its part began, and where the pointer was put last.
$place = $null
$rests = $null

# Puts the window back where it was, as large as it was and before all others, if somebody
# moved, resized, covered or left it. True if anything was amiss.
function Put-Back {
    if (-not $place) { return $false }
    $amiss = $false
    if ([Win32]::IsIconic($hwnd) -or [Win32]::IsZoomed($hwnd)) {
        [Win32]::ShowWindow($hwnd, 9) | Out-Null
        Start-Sleep -Milliseconds 500
        $amiss = $true
    }
    $now = New-Object Win32+RECT
    [Win32]::GetWindowRect($hwnd, [ref]$now) | Out-Null
    if ($now.Left -ne $place.Left -or $now.Top -ne $place.Top -or
        $now.Right -ne $place.Right -or $now.Bottom -ne $place.Bottom) {
        # Before all others (-1), at its place and size, and shown.
        [Win32]::SetWindowPos($hwnd, [IntPtr](-1), $place.Left, $place.Top,
            $place.Right - $place.Left, $place.Bottom - $place.Top, 0x0040) | Out-Null
        $amiss = $true
    }
    $front = [Win32]::GetForegroundWindow()
    if ($front -ne $hwnd) {
        [uint32]$id = 0
        [Win32]::GetWindowThreadProcessId($front, [ref]$id) | Out-Null
        $whose = (Get-Process -Id $id -ErrorAction SilentlyContinue).ProcessName
        Write-Host "     a window of '$whose' came to the front"
        [Win32]::SetForegroundWindow($hwnd) | Out-Null
        Start-Sleep -Milliseconds 300
        if ([Win32]::GetForegroundWindow() -ne $hwnd) {
            # Windows lets a program not always take the front; a click on the title does.
            Point ([int](($place.Left + $place.Right) / 2)) ($place.Top + 14)
            foreach ($press in 0x0002, 0x0004) {
                Start-Sleep -Milliseconds 150
                [Win32]::mouse_event($press, 0, 0, 0, [UIntPtr]::Zero)
            }
        }
        $amiss = $true
    }
    if ($amiss) {
        Write-Host "     the window was moved, resized or left: put back"
        Start-Sleep -Milliseconds 700
    }
    if ($rests) {
        $at = New-Object Win32+POINT
        [Win32]::GetCursorPos([ref]$at) | Out-Null
        # What lies under the pointer is lit: it goes back to where the step left it.
        if ([Math]::Abs($at.X - $rests[0]) -gt 1 -or [Math]::Abs($at.Y - $rests[1]) -gt 1) {
            [Win32]::SetCursorPos($rests[0], $rests[1]) | Out-Null
            Start-Sleep -Milliseconds 200
            $amiss = $true
        }
    }
    $amiss
}

# What a hand could do by accident, for -Disturb: each step another thing.
$bumps = 0
function Bump {
    $script:bumps++
    switch ($script:bumps % 4) {
        0 { [Win32]::SetWindowPos($hwnd, [IntPtr]::Zero, 90, 70, 0, 0, 0x0015) | Out-Null }
        1 { [Win32]::SetCursorPos($place.Left + 60, $place.Top + 90) | Out-Null }
        2 { [Win32]::SetWindowPos($hwnd, [IntPtr]::Zero, 40, 40,
                $place.Right - $place.Left + 70, $place.Bottom - $place.Top + 50, 0x0014) | Out-Null }
        3 { [Win32]::ShowWindow($hwnd, 6) | Out-Null }
    }
    Start-Sleep -Milliseconds 400
}

function Picture {
    $at = New-Object Win32+POINT
    [Win32]::ClientToScreen($hwnd, [ref]$at) | Out-Null
    $wide = [int]($w * $Scale * $real); $high = [int]($h * $Scale * $real)
    $picture = New-Object System.Drawing.Bitmap($wide, $high)
    $graphics = [System.Drawing.Graphics]::FromImage($picture)
    try { $graphics.CopyFromScreen($at.X, $at.Y, 0, 0, $picture.Size) }
    catch { throw "REFUSED: the screen cannot be read here ($($_.Exception.InnerException.Message))" }
    finally { $graphics.Dispose() }
    if ($real -eq 1.0) { return $picture }
    $own = New-Object System.Drawing.Bitmap($picture, ($w * $Scale), ($h * $Scale))
    $picture.Dispose()
    $own
}

# Whether a picture is the test's, and what to say of it. Where a card draws, the world's
# part is the card's; where Windows enlarges the window, no pixel is the program's.
function Compare-Frame($after, $step) {
    if ($real -ne 1.0) { return $true, "not compared, Windows enlarges it" }
    $expected = New-Object System.Drawing.Bitmap (Join-Path $folder $step.frame)
    $wrong = [Win32]::Differing($after, $Scale, $expected, 1, 0, 0, $w, $h)
    $of = "pixels"
    $words = "$wrong pixels differ from the test's"
    if ($null -ne $step.stands) {
        # The trains, the sea and the lines that fade are the world's; the bot's panel is not.
        $v = $step.world
        $wrong -= [Win32]::Differing($after, $Scale, $expected, 1, $v[0], $v[1], $v[2], $v[3])
        $of = "pixels outside the world"
        if ($step.panel) {
            $v = $step.panel
            $wrong += [Win32]::Differing($after, $Scale, $expected, 1, $v[0], $v[1], $v[2], $v[3])
            $of = "pixels of the panel and outside the world"
        }
        $words = "$wrong $of differ from the test's"
    } elseif ($drawn -match "drawn on " -and $step.world) {
        $v = $step.world
        $inside = [Win32]::Differing($after, $Scale, $expected, 1, $v[0], $v[1], $v[2], $v[3])
        $wrong -= $inside
        $of = "pixels outside the world"
        $words = "$wrong $of differ from the test's"
    } elseif ($step.fades) {
        # The lines in the world's corner fade by the clock on the wall.
        $v = $step.fades
        $wrong -= [Win32]::Differing($after, $Scale, $expected, 1, $v[0], $v[1], $v[2], $v[3])
        $words = "$wrong pixels differ from the test's"
    }
    # Windows 11 rounds a window's lower corners off, and what lies behind it shows there.
    $round = 0
    if ($wrong -gt 0) {
        $c = [int][Math]::Ceiling(12 / $Scale)
        foreach ($x in 0, ($w - $c)) {
            $round += [Win32]::Differing($after, $Scale, $expected, 1, $x, ($h - $c), $c, $c)
        }
    }
    if ($round) {
        $wrong = [Math]::Max(0, $wrong - $round)
        $words = "$wrong $of differ from the test's, beside $round in the window's two rounded corners"
    }
    $expected.Dispose()
    ($wrong -eq 0), $words
}

# The window's picture, whether it is the test's, and what to say of it: as soon as it is, or
# after eight seconds, for a slow machine needs its time to lay a long line.
function Look-At($step) {
    if ($Disturb) { Bump }
    $again = 0
    $end = (Get-Date).AddSeconds(8)
    while ($true) {
        # Time that a hand took away is given back, but not without end.
        if ((Put-Back) -and ++$again -lt 20) { $end = (Get-Date).AddSeconds(8) }
        $after = Picture
        $right, $words = Compare-Frame $after $step
        if ($right -or (Get-Date) -gt $end) { return $after, $right, $words }
        $after.Dispose()
        Start-Sleep -Milliseconds 300
    }
}

# Puts the pointer somewhere, and makes sure that it is there.
function Point([int]$x, [int]$y) {
    [Win32]::SetCursorPos($x, $y) | Out-Null
    $now = New-Object Win32+POINT
    $known = [Win32]::GetCursorPos([ref]$now)
    if (-not $known -or [Math]::Abs($now.X - $x) -gt 1 -or [Math]::Abs($now.Y - $y) -gt 1) {
        throw "REFUSED: the pointer cannot be moved here (asked for $x, $y; it is at $($now.X), $($now.Y))"
    }
}

function Click($x, $y) {
    $null = Put-Back
    if ([Win32]::GetForegroundWindow() -ne $hwnd) { throw "The window is not in front; not clicking." }
    $at = New-Object Win32+POINT
    [Win32]::ClientToScreen($hwnd, [ref]$at) | Out-Null
    $script:rests = [int]($at.X + [Math]::Floor($x * $Scale * $real)), [int]($at.Y + [Math]::Floor($y * $Scale * $real))
    Point $script:rests[0] $script:rests[1]
    foreach ($press in 0x0002, 0x0004) {
        Start-Sleep -Milliseconds 150
        [Win32]::mouse_event($press, 0, 0, 0, [UIntPtr]::Zero)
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

# What a line of the program says is open over the world, without the number of a piece of
# news, which is the day's: as shown in journey_proof.py. Each state is an array.
function States {
    $states = New-Object System.Collections.ArrayList
    foreach ($line in [regex]::Matches((Said), "(?m)^shows: (.*?)\r?$")) {
        $words = $line.Groups[1].Value -replace "\bnews \d+(?: again)?: ", "news: "
        $null = $states.Add([string[]]@(if ($words -ne "nothing") { $words -split ", " }))
    }
    , $states.ToArray()
}

# The number and the kind of the piece of news that is open now, or nothing.
function News {
    $now = [regex]::Matches((Said), "(?m)^shows: (.*?)\r?$") | Select-Object -Last 1
    if ($now -and $now.Groups[1].Value -match "\bnews (\d+): (\w+)") {
        [pscustomobject]@{ number = $Matches[1]; kind = $Matches[2] }
    }
}

# Reads the news that is open, if any: closes it, and waits until it is closed. True at
# a question that is waited for.
function Read-News($at, [string]$wanted) {
    $one = News
    if (-not $one) { return $false }
    if ($one.kind -eq "question") {
        if ($wanted -eq "question") { return $true }
        throw "${name}: a question the plan has no answer to"
    }
    $sheet = Picture
    $sheet.Save((Join-Path $Out "$part-news-$($one.number).png"), [System.Drawing.Imaging.ImageFormat]::Png)
    $sheet.Dispose()
    Click $at[0] $at[1]
    Wait-Until "${name}: news $($one.number) is read" 10 {
        $now = News
        -not $now -or $now.number -ne $one.number
    }
    Write-Host "     ${name}: read news $($one.number), a $($one.kind)"
    $false
}

# Lets the clock run to the step's month or question, and reads what comes. The train
# must be seen to move with no sheet in between. Gives how many pixels moved.
function Play-On($step) {
    $seen = $null; $moved = 0; $m = $step.moves
    $end = (Get-Date).AddSeconds(900)
    while ((Get-Date) -lt $end) {
        $month = Month
        $asked = Read-News $step.read $step.wait
        # Two pictures of the window at one place are compared.
        if (Put-Back) { if ($seen) { $seen.Dispose(); $seen = $null } }
        if (-not $moved -and -not (News)) {
            $now = Picture
            # News that came meanwhile may be in the picture.
            if (News) { $now.Dispose() }
            elseif (-not $seen) { $seen = $now }
            else {
                $moved = [Win32]::Differing($seen, $Scale, $now, $Scale, $m[0], $m[1], $m[2], $m[3])
                $now.Dispose()
            }
        }
        if ($step.wait) {
            if ($asked) { return $moved }
            if ($month -gt $step.until) { throw "${name}: no $($step.wait) came" }
        } elseif ($month -gt $step.until -and $moved -and -not (News)) { return $moved }
        Start-Sleep -Milliseconds 200
    }
    throw "${name}: not within 900 s"
}

# Pauses, reading first what news stands before it.
function Pause-Clock($step) {
    for ($try = 0; $try -lt 20; $try++) {
        $null = Read-News $step.read
        if ((Title) -match "^rt3play . Paused") { if (-not (News)) { return } }
        else { Click $step.x $step.y }
        Start-Sleep -Milliseconds 700
    }
    throw "${name}: it does not pause"
}

$process = $null
$enlargedTold = $false
# Whether the clock ran in an earlier process.
$late = $false
try {
    $parts = @($steps | ForEach-Object { $_.part } | Select-Object -Unique)
    foreach ($part in $parts) {
        $stdout = Join-Path $Out "$part.txt"
        $stderr = Join-Path $Out "$part.errors.txt"
        $own = @(Get-Process rt3play -ErrorAction SilentlyContinue | ForEach-Object { $_.Id })
        # At its own size, whatever the screen is set to.
        $layer = $env:__COMPAT_LAYER
        $env:__COMPAT_LAYER = "HighDpiAware"
        $given = @("--size", $size, "--scale", "$Scale")
        if ($Renderer) { $given += "--renderer", $Renderer }
        if ($PlayCmd) {
            $started = Start-Process $PlayCmd -WindowStyle Minimized -PassThru `
                -RedirectStandardOutput $stdout -RedirectStandardError $stderr
        } else {
            $started = Start-Process (Join-Path $Bin "rt3play.exe") -PassThru `
                -ArgumentList $given -WorkingDirectory $Out `
                -RedirectStandardOutput $stdout -RedirectStandardError $stderr
        }
        $env:__COMPAT_LAYER = $layer
        # Asking for the handle keeps the exit code readable.
        $null = $started.Handle
        Wait-Until "${part}: the window" 60 {
            $script:process = Get-Process rt3play -ErrorAction SilentlyContinue |
                Where-Object { $_.Id -notin $own -and $_.MainWindowHandle -ne [IntPtr]::Zero } |
                Select-Object -First 1
            $null -ne $script:process
        }
        $hwnd = $process.MainWindowHandle
        $place = $null; $rests = $null
        Wait-Until "${part}: the launcher" 60 { (Said) -match "launcher:" }
        # Before all others (-1), so that nothing that opens meanwhile covers it.
        [Win32]::SetWindowPos($hwnd, [IntPtr](-1), 40, 40, 0, 0, 0x0041) | Out-Null
        Start-Sleep -Milliseconds 700
        $client = New-Object Win32+RECT
        [Win32]::GetClientRect($hwnd, [ref]$client) | Out-Null
        $real = $client.Right / ($w * $Scale)
        if ([Math]::Abs($real - 1) -lt 0.01) { $real = 1.0 }
        elseif (-not $enlargedTold) {
            $enlargedTold = $true
            Check $false "Windows shows the window $real times as large, so no picture can be compared: set the screen to 100 %"
        }
        # Bring it to the front with a click on its title bar.
        $edge = New-Object Win32+RECT
        [Win32]::GetWindowRect($hwnd, [ref]$edge) | Out-Null
        # The screens together, in pixels.
        $right = [Win32]::GetSystemMetrics(76) + [Win32]::GetSystemMetrics(78)
        $bottom = [Win32]::GetSystemMetrics(77) + [Win32]::GetSystemMetrics(79)
        if ($edge.Right -gt $right -or $edge.Bottom -gt $bottom) {
            throw "the screen has no room for a window of $size"
        }
        Point ([int](($edge.Left + $edge.Right) / 2)) ($edge.Top + 14)
        foreach ($press in 0x0002, 0x0004) {
            Start-Sleep -Milliseconds 150
            [Win32]::mouse_event($press, 0, 0, 0, [UIntPtr]::Zero)
        }
        Start-Sleep -Milliseconds 700
        $place = New-Object Win32+RECT
        [Win32]::GetWindowRect($hwnd, [ref]$place) | Out-Null

        $ran = $late; $first = $true; $outcome = "pending"
        foreach ($step in $steps | Where-Object { $_.part -eq $part }) {
            $name = "$part`: $($step.name)"
            if ($step.launcher) {
                Click $step.x $step.y
                if ($step.name -eq "quit") { continue }
                Start-Sleep -Milliseconds 700
                $after, $right, $words = Look-At $step
                Keep $after $step $part ($real -eq 1.0) $words
                $after.Dispose()
                Check $right "$name`: $words"
                continue
            }
            if ($step.read -and $step.until) {
                $moved = Play-On $step
                $ran = $true
                $came = if ($step.wait) { ", and the $($step.wait) came" } else { "" }
                Check ($moved -gt 0) "$name`: $moved pixels of the train's part of the map moved$came"
                continue
            }
            $null = Put-Back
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
            if ($step.pauses) { Pause-Clock $step } else { Click $step.x $step.y }
            if ($step.name -eq "quit") { $before.Dispose(); continue }
            if ($first) {
                $first = $false
                Wait-Until $name 60 { (Said) -match "opened " }
                Start-Sleep -Milliseconds 1000
                $drawn = [regex]::Match((Said), "the 3D view is drawn[^\r\n]*").Value
                Write-Host "     ${part}: $drawn"
                $card = $drawn -match "drawn on "
                if ($card -ne ("$($journey.drawn)" -match "drawn on ")) {
                    throw "the plan was made with another camera; see RT3_REHEARSAL_RENDERER"
                }
            }
            # A plan's step rests until words that stand for a moment are gone.
            Start-Sleep -Milliseconds (700 + 1000 * [int]$step.rest)
            $counted = "| $($step.orders) order(s) |"
            if ($null -ne $step.stands) {
                # The days that pass until then, and the bot's thinking, take their time.
                $wanted = (@($step.open) -join ", ") -replace "\bnews \d+(?: again)?: ", "news: "
                $end = (Get-Date).AddSeconds(600)
                while ((Get-Date) -lt $end) {
                    $there = "$(Title) |".Contains($counted) -and (Month) -eq $step.stands
                    if ($there -and (@((States)[-1]) -join ", ") -ceq $wanted) { break }
                    Start-Sleep -Milliseconds 300
                }
                $ran = $false
            }
            if (-not $ran) { $after, $right, $told = Look-At $step }
            else {
                # A slow machine needs its time to lay a long line.
                $end = (Get-Date).AddSeconds(20)
                while (-not "$(Title) |".Contains($counted) -and (Get-Date) -lt $end) {
                    Start-Sleep -Milliseconds 200
                }
            }
            $title = Title
            $outcome = if ($title -match "outcome: ([^|]*)") { $Matches[1].Trim() } else { "?" }
            # How long the clock ran is the machine's, so is the medal's date.
            $wanted = if ($ran) { ($step.outcome -split " in ")[0] } else { $step.outcome }
            $good = "$title |".Contains($counted) -and $outcome.StartsWith($wanted)
            $words = "$name`: $($step.orders) orders, $outcome"
            if ($null -ne $step.open) {
                $wanted = (@($step.open) -join ", ") -replace "\bnews \d+(?: again)?: ", "news: "
                # News of the day may have come over it while the clock runs.
                $now = @((States)[-1])
                if (-not $step.frame -and -not $step.pauses -and $now -cnotcontains "file menu") {
                    $now = @($now | Where-Object { -not $_.StartsWith("news: ") })
                    $wanted = (@($wanted -split ", ") | Where-Object { -not $_.StartsWith("news: ") }) -join ", "
                }
                $now = $now -join ", "
                $good = $good -and $now -ceq $wanted
                $words += ", open: $(if ($now) { $now } else { 'nothing' })"
            }
            if ($ran) {
                $null = Put-Back
                $after = Picture
                $told = "the clock ran"
                if ($step.frame) { $told += ", $((Compare-Frame $after $step)[1])" }
            }
            Keep $after $step $part (-not $ran -and $real -eq 1.0) $told
            if ($ran) {
                $words += "; $([Win32]::Differing($before, $Scale, $after, $Scale, 0, 0, $w, $h)) pixels changed; NOT COMPARED: $told"
            } else {
                $good = $good -and $right
                $words += "; $told"
            }
            $before.Dispose(); $after.Dispose()
            Check $good $words
        }
        $late = $ran
        if (-not $started.WaitForExit(60000)) { throw "$part`: the program did not end after Quit." }
        Check ($started.ExitCode -eq 0) "$part`: the process ended with $($started.ExitCode)"
        $process = $null
        if ($startOnly) {
            $processes += [pscustomobject]@{
                part = $part; ended = $started.ExitCode; steps = $steps.Count
            }
            continue
        }
        $held = Held
        if ($held.Count -lt 2) { throw "$part`: the program did not say what it opened and closed." }
        $game = Get-ChildItem $saves -Filter *.json | Sort-Object LastWriteTime | Select-Object -Last 1
        $log = @(Get-Content ($game.FullName -replace "\.json$", ".orders.jsonl") | ForEach-Object {
            $entry = $_ | ConvertFrom-Json
            if ($null -ne $entry.order) {
                $called = if ($entry.order -is [string]) { $entry.order } else {
                    @($entry.order.PSObject.Properties)[0].Name
                }
                [pscustomobject]@{ kind = $called; tick = [int]$entry.at_tick }
            }
        })
        $again = & (Join-Path $Bin "rt3ctl.exe") sim session resume --json --checkpoint $game.FullName `
            --log ($game.FullName -replace "\.json$", ".orders.jsonl") | Select-Object -Last 1 | ConvertFrom-Json
        # What the bot asked, where it sat beside the player.
        $record = $game.FullName -replace "\.json$", ".record"
        $asked = if (Test-Path $record) { @(Select-String -Path $record -Pattern '"what":"asked"').Count } else { 0 }
        $processes += [pscustomobject]@{
            part = $part; asked = $asked; opened = $held[0]; closed = $held[-1]; outcome = $outcome
            game = $game.BaseName; shown = (States)
            ordered = @($log | Select-Object -Skip $held[0].orders)
            date = $again.date; replayed = $again.state_sha256; replayed_outcome = $again.outcome
        }
        Check ($again.state_sha256 -eq $held[-1].digest) "$part`: rt3ctl replays the digest it was closed with"
        if ($processes.Count -gt 1) {
            $last = $processes[-2]
            Check (($last.closed | ConvertTo-Json) -eq ($held[0] | ConvertTo-Json)) `
                "$part`: opened with what $($last.part) closed with"
        }
    }
    if ($kind -ceq "go-west") {
        $why = Test-Interruption $processes
        Check (-not $why) "interrupted before the purchase$(if ($why) { ": $why" })"
        # The older proof, a restart after the medal only, must not pass.
        Check ([bool](Test-Interruption @($processes | Select-Object -Skip 1))) `
            "a restart after the medal alone is no interruption"
    }
    $why = Test-Whole $kind $processes
    Check (-not $why) "$($wholes[$kind])$(if ($why) { ": $why" })"
    Check ([bool](Test-Whole $kind @($processes | Select-Object -SkipLast 1))) `
        "the journey without its last start is not the whole"
} catch {
    Check $false "stopped: $_"
    $refused = "$_" -match "REFUSED|not in front"
} finally {
    if ($process -and -not $process.HasExited) { $process.Kill() }
    [pscustomobject]@{
        plan = Split-Path $folder -Leaf; kind = $kind; scale = $Scale; enlarged = $real
        drawn = $drawn; windows = [Environment]::OSVersion.VersionString
        playCmd = [bool]$PlayCmd; processes = $processes; pictures = @($pictures)
        failures = @($script:failures)
    } | ConvertTo-Json -Depth 8 | Set-Content (Join-Path $Out "record.json") -Encoding ASCII
}
$unseen = @($pictures | Where-Object { -not $_.compared })
"$($pictures.Count - $unseen.Count) of $($pictures.Count) pictures were compared with the test's"
if ($unseen) { "NOT compared, look at them: $(@($unseen | ForEach-Object { $_.picture }) -join ', ')" }
if ($refused) { "this desktop lets no program move the pointer or read the screen"; exit 2 }
if ($script:failures.Count) { "$($script:failures.Count) check(s) failed"; exit 1 }
"every check that was made passed"
