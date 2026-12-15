# Starts the game with vcrr.exe in this folder and waits for it to end. Started by series-x.cmd
# (the game sees an Xbox Series X) and series-s.cmd (which passes -SeriesS); both hand on -Intro,
# which keeps the game's intro video.
#
# The game's folder and the options are read from options.ini in the package's folder (options.ps1;
# configure.ps1 writes the folder and the output size into it, at the first launch or from
# configure.cmd), at each launch. The shader cache,
# the game's saves and settings, and the log stay in the package's folder too: cache\, data\,
# logs\play.log (written anew at each launch); data_dir in options.ini moves the saves and settings
# elsewhere. DLSS's, Streamline's and FSR's libraries come with
# the package; the game starts without any that are missing (configure.cmd downloads them).
param([switch]$Intro, [switch]$SeriesS)
$ErrorActionPreference = 'Stop'
$bin = $PSScriptRoot
$here = Split-Path -Parent $bin

. (Join-Path $bin 'options.ps1')
. (Join-Path $bin 'libraries.ps1')
$ini = Join-Path $here 'options.ini'
$opt = Read-Options $ini

# The first launch sets the package up (configure.ps1 asks for the game's folder and the output
# size), as does a launch whose folder no longer has the game.
$title = if ($opt['game_dir']) { Join-Path $opt['game_dir'] 'game_scarlett_master.exe' } else { '' }
if (-not $title -or -not (Test-Path -LiteralPath $title)) {
    & (Join-Path $bin 'configure.ps1') -FromLaunch
    $opt = Read-Options $ini
    $title = Join-Path $opt['game_dir'] 'game_scarlett_master.exe'
} else {
    Confirm-ShaderHeap $bin
}

# The package's own switches below; a VCRR_* switch set in the shell this is started in (as
# `set VCRR_FRAME_GENERATION=off` before series-s.cmd) is kept and wins over the package's value
# for the same switch, and is listed at the start. LARP_* switches of other builds are dropped.
$shell = @{}
Get-ChildItem env:VCRR_* | ForEach-Object { $shell[$_.Name] = $_.Value }
Get-ChildItem env:VCRR_*, env:LARP_* | ForEach-Object { Remove-Item "env:$($_.Name)" }
$env:VCRR_CACHE_DIR = Join-Path $here 'cache'
$env:VCRR_DATA_DIR = Resolve-DataDir $opt['data_dir'] $here
# A number in options.ini fixes the frame rate; default leaves it to F10, which changes it at once.
if ($opt['frame_rate'] -ne 'default') { $env:VCRR_FRAME_RATE = $opt['frame_rate'] }
# The output size the game renders at; without the variable the game keeps the one its settings hold.
if ($opt['resolution'] -ne 'default') { $env:VCRR_RESOLUTION = $opt['resolution'] }
# DLSS's and FSR's libraries, where configure.cmd put them. Streamline's folder is bin\streamline,
# where the program looks for it by itself.
$env:VCRR_DLSS_PATH = Join-Path $bin 'dlss'
$env:VCRR_FSR_PATH = Join-Path $bin 'fsr'
# DLSS frame generation through NVIDIA Streamline (bin\streamline), when it is turned on in F10.
# Streamline needs NVIDIA's driver (nvapi64.dll); on other cards vcrr keeps its own backend.
# (Its pacing is F10's: Streamline by default on NVIDIA, picked by vcrr.exe itself.)
# Borderless full screen from the start, over the monitor the window opens on.
$env:VCRR_DISPLAY_MODE = 'borderless'
foreach ($name in $shell.Keys) { Set-Item "env:$name" $shell[$name] }
$absent = @(Get-LibrarySets | Where-Object { @(Get-MissingFiles $bin $_).Count } | ForEach-Object { $_.name })

$logs = Join-Path $here 'logs'
New-Item -ItemType Directory -Force $env:VCRR_CACHE_DIR, $env:VCRR_DATA_DIR, $logs | Out-Null
$log = Join-Path $logs 'play.log'
Set-Location $here
$args_ = @('run', "`"$title`"", '--execute')
if ($SeriesS) { $args_ += @('--console', 'series-s') }
if ($opt['stream_budget'] -ne 'default') { $args_ += @('--stream-budget', $opt['stream_budget']) }
$args_ += '--'
if (-not $Intro) { $args_ += '-skipToIIS' }
Write-Host "game: $title, as an Xbox Series $(if ($SeriesS) { 'S' } else { 'X' })"
Write-Host "options.ini: $($opt['frame_rate']) frames a second, output size $($opt['resolution']), stream budget $($opt['stream_budget'])"
if ($shell.Count) { Write-Host "from the shell: $(($shell.Keys | Sort-Object | ForEach-Object { "$_=$($shell[$_])" }) -join ', ')" }
if ($absent.Count) { Write-Host "not in bin\: $($absent -join ', ') (the game runs without; configure.cmd downloads them)" }
Write-Host "log:  $log"
$p = Start-Process -FilePath (Join-Path $bin 'vcrr.exe') -ArgumentList $args_ -NoNewWindow -PassThru `
    -RedirectStandardOutput $log -RedirectStandardError "$log.err"
$null = $p.Handle
$p.WaitForExit()
Get-Content "$log.err" | Add-Content $log
Remove-Item -LiteralPath "$log.err"
Write-Host "exit $($p.ExitCode)"
exit $p.ExitCode
