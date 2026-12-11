# Sets the package up, and changes its setup when run again. Started by configure.cmd. In turn:
#
# 1. The game's folder (the one holding game_scarlett_master.exe). Asked for only while options.ini
#    names no folder with the game in it.
# 2. The output size. Enter keeps what options.ini has.
#    Both are written into options.ini in the package's folder, on its `game_dir` and
#    `resolution` lines (options.ps1).
# 3. DLSS's, Streamline's and FSR's libraries: the package carries them; a set missing from bin\
#    is asked about and downloaded on a yes (libraries.ps1).
# 4. NVIDIA's shader heap setting in the driver's profile for bin\vcrr.exe (1024 MiB), as
#    administrator after a yes.
#
#   configure.cmd
#   configure.cmd -GameDir D:\Games\Game    names the folder, also where one is already named
param([string]$GameDir, [switch]$FromLaunch)
$ErrorActionPreference = 'Stop'
$bin = $PSScriptRoot
$here = Split-Path -Parent $bin
. (Join-Path $bin 'options.ps1')
. (Join-Path $bin 'libraries.ps1')

# One of $Items (each a value and what it is) by its number; Enter keeps $Now.
function Read-Choice([string]$Title, [object[]]$Items, [string]$Now) {
    Write-Host ''
    Write-Host "$Title (now: $Now)"
    for ($i = 0; $i -lt $Items.Count; $i++) {
        Write-Host ('  {0}  {1,-11}{2}' -f ($i + 1), $Items[$i].value, $Items[$i].what)
    }
    while ($true) {
        $answer = Read-Host "Number, or Enter to keep $Now"
        $answer = "$answer".Trim()
        if (-not $answer) { return $Now }
        $n = 0
        if ([int]::TryParse($answer, [ref]$n) -and $n -ge 1 -and $n -le $Items.Count) { return $Items[$n - 1].value }
        Write-Host "  not a number from 1 to $($Items.Count)"
    }
}

$ini = Join-Path $here 'options.ini'
$opt = Read-Options $ini

# 1. The game's folder.
$exe = 'game_scarlett_master.exe'
$known = ''
if (-not $GameDir) { $known = $opt['game_dir'] }
if ($known -and -not (Test-Path -LiteralPath (Join-Path $known $exe))) {
    Write-Host "options.ini names $known as the game's folder, which has no $exe"
    $known = ''
}
if ($known) {
    Write-Host "game folder: $known (configure.cmd -GameDir <folder> names another)"
} else {
    if (-not $GameDir) { $GameDir = Read-Host "Folder of the game (the one with $exe)" }
    $GameDir = $GameDir.Trim().Trim('"')
    if (-not $GameDir -or -not (Test-Path -LiteralPath (Join-Path $GameDir $exe))) {
        throw "no $exe in $GameDir"
    }
    $GameDir = (Resolve-Path -LiteralPath $GameDir).Path
    Set-Option $ini 'game_dir' $GameDir
    Write-Host "game folder: $GameDir"
}

# 2. The output size.
$sizes = @(@{ value = 'default'; what = "the size the game's own settings hold" })
$sizes += $Resolutions | ForEach-Object { @{ value = $_; what = '' } }
$resolution = Read-Choice 'Output size the game renders at' $sizes $opt['resolution']
if ($resolution -ne $opt['resolution']) { Set-Option $ini 'resolution' $resolution }
Write-Host ''
Write-Host "options.ini: resolution = $resolution"

# 3. The libraries the package does not carry.
Get-UpscalerLibraries $bin

# 4. NVIDIA's shader heap setting for bin\vcrr.exe (Confirm-ShaderHeap, options.ps1).
Confirm-ShaderHeap $bin

if (-not $FromLaunch) {
    Write-Host ''
    Write-Host 'now start series-x.cmd or series-s.cmd'
}
