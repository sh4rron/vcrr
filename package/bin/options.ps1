# options.ini of the package's folder: its keys, the values each takes, and reading and writing it.
# Dot-sourced by launch.ps1, which starts the game with them, and by configure.ps1, which asks for
# the game's folder and the output size.
#
# The file is `key = value` lines; `;` or `#` starts a comment. A key left out has the value here.
# It is read and written as UTF-8, so a folder's name keeps its characters.
$OptionDefaults = [ordered]@{ game_dir = ''; data_dir = 'default'; frame_rate = 'default'; resolution = 'default'; stream_budget = 'default' }
# The keys that name a folder: their value is the rest of the line as written, case kept.
$FolderOptions = 'game_dir', 'data_dir'
# The output sizes the game has a display mode for: what the program's VCRR_RESOLUTION takes.
$Resolutions = '3840x2160', '5120x1440', '3440x1440', '3840x1200', '2560x1600', '2560x1440', '1920x1200', '1920x1080', '1664x936', '1280x720'
# The options of $Ini as a table by key, every value checked but the game's folder, which may not
# be set yet: launch.ps1 and configure.ps1 look for the game in it.
function Read-Options([string]$Ini) {
    $opt = @{}
    foreach ($k in $OptionDefaults.Keys) { $opt[$k] = $OptionDefaults[$k] }
    if (Test-Path -LiteralPath $Ini) {
        foreach ($line in Get-Content -LiteralPath $Ini -Encoding UTF8) {
            $t = $line.Trim()
            if (-not $t -or $t -match '^[;#]') { continue }
            $k, $v = $t -split '=', 2 | ForEach-Object { $_.Trim() }
            $k = $k.ToLowerInvariant()
            if ($null -eq $v -or -not $opt.ContainsKey($k)) { throw "${Ini}: not an option: $line" }
            # A folder's name is the rest of its line as written (it may hold a ; or a #); any
            # other value ends where a comment starts.
            if ($k -in $FolderOptions) { $v = $v.Trim('"') } else { $v = ($v -replace '[;#].*$', '').Trim().ToLowerInvariant() }
            $opt[$k] = $v
        }
    }
    if ($opt['frame_rate'] -notin 'default', '30', '40', '60') {
        throw "${Ini}: frame_rate is default, 30, 40 or 60, not $($opt['frame_rate'])"
    }
    if ($opt['resolution'] -ne 'default' -and $opt['resolution'] -notin $Resolutions) {
        throw "${Ini}: resolution is default or one of $($Resolutions -join ', '), not $($opt['resolution'])"
    }
    if ($opt['stream_budget'] -notmatch '^(default|[1-9][0-9]{0,6})$') {
        throw "${Ini}: stream_budget is default or a number of MB (as 2000), not $($opt['stream_budget'])"
    }
    if (-not $opt['data_dir']) { $opt['data_dir'] = 'default' }
    $opt
}

# The folder for the game's saves and settings from data_dir: default is data\ in the package's
# folder ($Here); a path that is not whole is taken from there too (as ..\saves).
function Resolve-DataDir([string]$DataDir, [string]$Here) {
    if ($DataDir -eq 'default') { return Join-Path $Here 'data' }
    if ([System.IO.Path]::IsPathRooted($DataDir)) { return [System.IO.Path]::GetFullPath($DataDir) }
    [System.IO.Path]::GetFullPath((Join-Path $Here $DataDir))
}

# Writes `key = value` into $Ini in place of the key's line, every other line and comment kept; a key
# the file does not have goes at its end.
function Set-Option([string]$Ini, [string]$Key, [string]$Value) {
    $lines = @(if (Test-Path -LiteralPath $Ini) { Get-Content -LiteralPath $Ini -Encoding UTF8 })
    $at = -1
    for ($i = 0; $i -lt $lines.Count; $i++) {
        if ($lines[$i] -match "^\s*$([regex]::Escape($Key))\s*=") { $at = $i }
    }
    if ($at -ge 0) { $lines[$at] = "$Key = $Value" } else { $lines += "$Key = $Value" }
    $lines | Set-Content -LiteralPath $Ini -Encoding UTF8
}

# NVIDIA's shader heap setting (driver setting 0x001ABC0F) in the driver's profile for $Bin\vcrr.exe:
# without it the game's device is lost (0x887A0005) after loading. The driver keeps it by the
# program's file name, so a profile made for another build's exe does not count. Reading needs no
# rights; writing needs an administrator, so it runs as one after a yes. Nothing on a PC without an
# NVIDIA driver.
function Confirm-ShaderHeap([string]$Bin) {
    # On a PC without NVIDIA's driver, `vcrr nv-profile` says so on stderr; under the callers'
    # 'Stop', Windows PowerShell 5.1 turns that line into an error that ends the launch.
    $ErrorActionPreference = 'Continue'
    $vcrr = Join-Path $Bin 'vcrr.exe'
    $status = (& $vcrr nv-profile 2>&1 | Out-String)
    if ($status -match 'not an NVIDIA|no NVIDIA') { return }
    if ($status -match 'shader heap (1024|2048) MiB') { return }
    Write-Host $status.Trim()
    $answer = Read-Host 'Set the shader heap to 1024 MiB now (needed once; Windows asks for administrator rights) [Y/n]'
    if ($answer -match '^\s*n') {
        Write-Host 'not written: the game may stop with 0x887A0005 after loading; asked again at the next launch'
        return
    }
    try {
        $p = Start-Process -FilePath $vcrr -ArgumentList 'nv-profile', '--mb', '1024' -Verb RunAs -Wait -PassThru -WindowStyle Hidden
        if ($p.ExitCode -ne 0) { Write-Warning "vcrr nv-profile as administrator: exit code $($p.ExitCode)" }
        Write-Host (& $vcrr nv-profile 2>&1 | Out-String).Trim()
    } catch {
        # 1223 (ERROR_CANCELLED): Windows' administrator prompt was declined, or closed before
        # it was seen (it can open behind other windows and blink on the taskbar).
        $code = $_.Exception.InnerException.NativeErrorCode
        if ($null -eq $code) { $code = $_.Exception.NativeErrorCode }
        if ($code -eq 1223 -or $_.Exception.Message -match 'canceled by the user|cancelled by the user') {
            Write-Warning ('not written: the Windows administrator prompt was declined or closed. It may have opened behind ' +
                'this window: look for a blinking shield on the taskbar next time. To set it yourself, run in an ' +
                "administrator Command Prompt: `"$vcrr`" nv-profile --mb 1024. Asked again at the next launch.")
        } else {
            Write-Warning "not written: $($_.Exception.Message). Asked again at the next launch."
        }
    }
}
