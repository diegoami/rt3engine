<#
.SYNOPSIS
    One command that plays Go West! to its medal in the real window on this Windows PC,
    with the real mouse pointer, at three sizes, then five years of the British Isles
    together with the bot, and leaves pictures to look at.

.DESCRIPTION
        powershell -ExecutionPolicy Bypass -File tools\windows-play.ps1

    It builds the program, lets the rehearsal test write what is to be clicked, and has
    windows-smoke.ps1 click it: each game is begun, closed before the train is bought,
    opened again, won, closed and opened once more. Leave the mouse alone meanwhile. The
    original game is only read; the games it plays are kept in the run's own folder.

    -Install names the folder of Railroad Tycoon 3 where RT3_HOME does not and it is not
    in GOG's place. -Bin takes programs that are built already. -StartOnly clicks through
    the start screen alone, which needs no game. -Renderer cpu has the processor draw.
    -Only plays one of the games again, as -Only sandbox-640x480 (or costs-800x600,
    sandbox-1280x960, together-1280x960). A window that is moved or covered by accident is put back.

    Exit code 0: every check that was made passed; the pictures that were not
    compared are named. 1: some failed. 2: this desktop lets no program move
    the pointer or read the screen, as in a sandbox or a locked session; then it prints the
    same journey in ten steps for a hand.

    The pictures show the original's art: keep them private. docs/windows-play.md
#>
param(
    [string]$Install = "",
    [string]$Bin = "",
    [string]$Out = "",
    [string]$Renderer = "",
    [string]$Only = "",
    [switch]$StartOnly,
    [switch]$Disturb
)

$ErrorActionPreference = "Stop"
$here = Split-Path $PSScriptRoot -Parent

$byHand = @"

By hand, in ten steps:
  1. Drop the folder of your Railroad Tycoon 3 on tools\play.cmd. The start screen opens.
  2. It says "Play Go West!" (else click Other, then Go West!). Click Play sandbox, then Start.
  3. Click the station hammer, then Boston at the top. Click the land beside the town.
  4. Click Buffalo at the top. Click the land beside that town.
  5. Click the track hammer, then Route: a line joins the two stations.
  6. Click the folder at the bottom, then Quit. Open tools\play.cmd again and click Continue:
     the same railway is there.
  7. Click the train hammer, then Buy. Click the two towns to add them as stops, then Dispatch.
  8. Click a green lamp at the bottom. When the month ends, gold is told. Click Continue.
  9. Open each list, the ledger, the company's page and the folder. Make the window as small as
     it goes, then as large as the screen, and look again: is a word cut, does a thing cover another?
 10. Click the folder, then Quit. Open the program once more: the game and its medal are there.
Write down the graphics card, its driver, and what you saw.
"@

function Run([string]$what, [scriptblock]$command) {
    Write-Host "     $what"
    # Cargo tells its progress where errors go, which is no error.
    $ErrorActionPreference = "Continue"
    & $command
    if ($LASTEXITCODE) { throw "$what failed with $LASTEXITCODE" }
}

if (-not $Install) { $Install = $env:RT3_HOME }
if (-not $Install -and -not $StartOnly) {
    $found = Get-ChildItem "C:\Program Files*\GOG Galaxy\Games\*", "C:\GOG Games\*" -Directory `
        -ErrorAction SilentlyContinue | Where-Object { $_.Name -like "Railroad Tycoon 3*" } |
        Select-Object -First 1
    if (-not $found) { throw "Railroad Tycoon 3 was not found: name its folder with -Install." }
    $Install = $found.FullName
}
if (-not $Out) { $Out = Join-Path $here "target\windows-play\$(Get-Date -Format yyyyMMdd-HHmmss)" }
New-Item -ItemType Directory -Force -Path $Out | Out-Null
$Out = (Resolve-Path $Out).Path
$plans = Join-Path $Out "plans"

foreach ($card in Get-CimInstance Win32_VideoController) {
    Write-Host "     card: $($card.Name), driver $($card.DriverVersion)"
}
$kept = $env:RT3_HOME, $env:RT3_REHEARSAL, $env:RT3_REHEARSAL_RENDERER
Push-Location $here
try {
    [string[]]$profileOf = "--release"
    if ($Bin) { $Bin = (Resolve-Path $Bin).Path; $profileOf = @() }
    else {
        Run "building" { cargo build --release -p rt3play -p rt3ctl }
        $Bin = Join-Path $here "target\release"
    }
    $env:RT3_REHEARSAL = $plans
    # The card has another camera than the processor: who draws the game makes the plan.
    $env:RT3_REHEARSAL_RENDERER = if ($Renderer) { $Renderer } else { "auto" }
    if (-not $StartOnly) { $env:RT3_HOME = $Install }
    [string[]]$tests = @()
    if ($StartOnly) { $tests += "start_screen" }
    Run "rehearsing" { cargo test @profileOf -p rt3play --test rehearsal @tests }
} finally {
    Pop-Location
    $env:RT3_HOME, $env:RT3_REHEARSAL, $env:RT3_REHEARSAL_RENDERER = $kept
}

$names = @("start-640x480", "start-800x600")
if (-not $StartOnly) { $names += "sandbox-640x480", "costs-800x600", "sandbox-1280x960", "together-1280x960" }
if ($Only) {
    if ($Only -notin $names) { throw "-Only is one of: $($names -join ', ')" }
    $names = @($Only)
}
$results = @()
foreach ($name in $names) {
    Write-Host ""
    Write-Host "== $name"
    $run = Join-Path $Out $name
    $given = @{ Bin = $Bin; Plan = (Join-Path $plans $name); Out = $run }
    if ($Install) { $given.Install = $Install }
    if ($Renderer) { $given.Renderer = $Renderer }
    if ($Disturb) { $given.Disturb = $true }
    $before = $env:RT3_HOME, $env:RT3_SAVES
    & (Join-Path $PSScriptRoot "windows-smoke.ps1") @given | Write-Host
    $code = $LASTEXITCODE
    $env:RT3_HOME, $env:RT3_SAVES = $before
    if ($code -eq 2) {
        Write-Host $byHand
        exit 2
    }
    $results += [pscustomobject]@{ name = $name; passed = ($code -eq 0) }
}
Write-Host ""
foreach ($one in $results) {
    Write-Host "$(if ($one.passed) { 'ok  ' } else { 'FAIL' }) $($one.name)"
}
foreach ($name in $names) {
    $record = Join-Path $Out "$name\record.json"
    if (Test-Path $record) {
        $all = @((Get-Content $record -Raw | ConvertFrom-Json).pictures)
        $held = @($all | Where-Object { $_.compared }).Count
        Write-Host "     ${name}: $held of $($all.Count) pictures compared with the test's, the others by eye"
    }
}
Write-Host "Look at the pictures, one after every click: $Out"
Write-Host "Is a word cut, does a thing cover another? They show the original's art: keep them private."
if (@($results | Where-Object { -not $_.passed }).Count) { exit 1 }
exit 0
