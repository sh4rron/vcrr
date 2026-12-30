# Packs a Windows NVIDIA release: dist\vcrr-v<Version>-windows-nvidia-FULL.zip (one folder, VCRR\)
# and its .sha256.
#
#   tools\package.ps1 -Version 0.1.0 -Runtime <folder>
#
# The zip holds package\ (launchers, scripts, options.ini, README.txt), LICENSE as LICENSE.txt,
# BUILD.txt (the commit), vcrr-launcher.exe (-Launcher, default target\fast\vcrr-launcher.exe) at the top, and in bin\: vcrr.exe (-Exe, default target\fast\vcrr.exe), the compiled
# replacement shaders (target\shader-replace, made by the build) and the redistributable runtime
# taken from -Runtime: SDL3.dll, the Visual C++ runtime (vcruntime140.dll, vcruntime140_1.dll,
# msvcp140.dll), the Agility SDK's D3D12\ (D3D12Core.dll, d3d12SDKLayers.dll), and NVIDIA's and
# AMD's libraries in dlss\, streamline\ and fsr\, each file checked first: DLSS's and FSR's by the
# SHA-256 libraries.ps1 pins, Streamline's by a valid NVIDIA signature. The package then plays as
# unpacked: nothing is downloaded.
#
# The exe must be built as this release, from the committed tree, so its log names it:
#   $env:VCRR_BUILD = 'nv-v<Version>'; cargo build --profile fast -p vcrr   (on a clean checkout)
# The script refuses an exe without that name or built from changed files, and a checkout with
# uncommitted changes.
#
# -Engine 0.1.0 packs a release that only changes the launcher or the package: vcrr.exe is the one
# of that earlier release, refused where any of its sources changed since the tag.
param(
    [Parameter(Mandatory)][string]$Version,
    [Parameter(Mandatory)][string]$Runtime,
    [string]$Exe,
    [string]$Launcher,
    [string]$NativeDir,
    [string]$Engine
)
$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent $PSScriptRoot
if (-not $Exe) { $Exe = Join-Path $repo 'target\fast\vcrr.exe' }
if (-not $Launcher) { $Launcher = Join-Path $repo 'target\fast\vcrr-launcher.exe' }
if (-not (Test-Path -LiteralPath $Launcher)) { throw "missing: $Launcher (cargo build --profile fast -p vcrr-launcher)" }
if ($Version -notmatch '^\d+\.\d+\.\d+(-[0-9A-Za-z.]+)?$') { throw "-Version: MAJOR.MINOR.PATCH, not $Version" }

$shaders = Join-Path $repo 'target\shader-replace'
$runtimeFiles = 'SDL3.dll', 'vcruntime140.dll', 'vcruntime140_1.dll', 'msvcp140.dll', 'D3D12\D3D12Core.dll', 'D3D12\d3d12SDKLayers.dll'
# NVIDIA's, AMD's and Intel's libraries, as libraries.ps1 names and pins them.
. (Join-Path $repo 'package\bin\libraries.ps1')
foreach ($set in Get-LibrarySets) {
    foreach ($file in $set.files.Keys) {
        $at = Join-Path $Runtime "$($set.name)\$file"
        if (-not (Test-Path -LiteralPath $at)) { throw "missing: $at" }
        $pin = $set.files[$file]
        if ($pin) {
            $hash = (Get-FileHash -LiteralPath $at -Algorithm SHA256).Hash.ToLowerInvariant()
            if ($hash -ne $pin) { throw "$at is not the published file (sha256 $hash, not $pin)" }
        } else {
            # An archive's files: signed by their maker (libraries.ps1's signer).
            $sig = Get-AuthenticodeSignature -LiteralPath $at
            if ($sig.Status -ne 'Valid' -or $sig.SignerCertificate.Subject -notmatch "CN=$([regex]::Escape($set.signer))") {
                throw "$at has no valid signature of $($set.signer) ($($sig.Status))"
            }
        }
        $runtimeFiles += "$($set.name)\$file"
    }
}
foreach ($f in @($Exe) + ($runtimeFiles | ForEach-Object { Join-Path $Runtime $_ })) {
    if (-not (Test-Path -LiteralPath $f)) { throw "missing: $f" }
}
# The build name and commit the exe carries (header.rs, build.rs), as plain bytes in it.
$commit = (& git -C $repo rev-parse --short=12 HEAD).Trim()
if (@(& git -C $repo status --porcelain --untracked-files=no).Count) { throw 'uncommitted changes: commit them, then build and pack' }
$exeText = [System.Text.Encoding]::GetEncoding(28591).GetString([System.IO.File]::ReadAllBytes($Exe))
$built = if ($Engine) { $Engine } else { $Version }
if (-not $exeText.Contains("nv-v$built")) { throw "$Exe was not built as nv-v${built}: set VCRR_BUILD and build again" }
# A commit that touches none of its sources (the launcher, the docs) leaves the exe as it is.
$from = 'HEAD'
if ($Engine) {
    $from = "v$Engine"
    $changed = @(& git -C $repo diff --name-only $from HEAD -- apps/vcrr crates Cargo.toml)
    if ($LASTEXITCODE -or $changed.Count) { throw "vcrr.exe's sources changed since ${from}: build it again ($($changed -join ', '))" }
    # The launcher's own version is the one line of the lock file that may differ.
    $lock = @(& git -C $repo diff -U0 $from HEAD -- Cargo.lock | Where-Object { $_ -match '^[+-][^+-]' -and $_ -notmatch '^[+-]version = "\d+\.\d+\.\d+"$' })
    if ($lock.Count) { throw "Cargo.lock changed since ${from}: build vcrr.exe again" }
}
$sources = (& git -C $repo log -1 --format=%h --abbrev=12 $from -- apps/vcrr crates Cargo.toml Cargo.lock).Trim()
$carried = @($commit, $sources) | Where-Object { $exeText.Contains($_) } | Select-Object -First 1
if (-not $carried -or $exeText.Contains("$carried-dirty")) { throw "$Exe was not built from commit $commit with no changes: build again" }
if (-not @(Get-ChildItem -LiteralPath $shaders -Filter *.dxil -ErrorAction SilentlyContinue).Count) {
    throw "no compiled replacement shaders in ${shaders}: build vcrr first"
}

$name = "vcrr-v$Version-windows-nvidia-FULL"
$dist = Join-Path $repo 'dist'
# Unpacked, the zip is one folder, VCRR\.
$work = Join-Path $dist "$name.tmp"
$stage = Join-Path $work 'VCRR'
if (Test-Path -LiteralPath $work) { Remove-Item -LiteralPath $work -Recurse -Force }
New-Item -ItemType Directory -Force $stage | Out-Null
Copy-Item -Path (Join-Path $repo 'package\*') -Destination $stage -Recurse
New-Item -ItemType Directory -Force (Join-Path $stage 'bin\D3D12'), (Join-Path $stage 'bin\shader-replace') | Out-Null
# Each library set's folder, as libraries.ps1 names them.
foreach ($set in Get-LibrarySets) { New-Item -ItemType Directory -Force (Join-Path $stage "bin\$($set.name)") | Out-Null }
Copy-Item -LiteralPath (Join-Path $repo 'LICENSE') -Destination (Join-Path $stage 'LICENSE.txt')
Copy-Item -LiteralPath $Exe -Destination (Join-Path $stage 'bin\vcrr.exe')
Copy-Item -LiteralPath $Launcher -Destination (Join-Path $stage 'vcrr-launcher.exe')
if ($NativeDir) {
    foreach ($nf in @('vcrr-native.exe', 'vcrr_native.dll', 'vcrr-pack.exe')) {
        $src = Join-Path $NativeDir $nf
        if (-not (Test-Path -LiteralPath $src)) { throw "missing native binary: $src" }
        Copy-Item -LiteralPath $src -Destination (Join-Path $stage "bin\$nf")
    }
    foreach ($catalog in @('render.pipelines.zlib', 'more.pipelines')) {
        $srcCatalog = Join-Path $repo "native\$catalog"
        if (Test-Path -LiteralPath $srcCatalog) {
            Copy-Item -LiteralPath $srcCatalog -Destination (Join-Path $stage "bin\$catalog")
        }
    }
}
Copy-Item -Path (Join-Path $shaders '*') -Destination (Join-Path $stage 'bin\shader-replace') -Recurse
foreach ($f in $runtimeFiles) { Copy-Item -LiteralPath (Join-Path $Runtime $f) -Destination (Join-Path $stage "bin\$f") }

$exeHash = (Get-FileHash -LiteralPath $Exe -Algorithm SHA256).Hash.ToLowerInvariant()
@(
    "VCRR v$Version (Windows, NVIDIA)"
    "commit $commit"
    "packed $(Get-Date -Format 'yyyy-MM-dd HH:mm')"
    "bin\vcrr.exe sha256 $exeHash"
) | Set-Content -LiteralPath (Join-Path $stage 'BUILD.txt') -Encoding UTF8

$zip = Join-Path $dist "$name.zip"
if (Test-Path -LiteralPath $zip) { Remove-Item -LiteralPath $zip -Force }
# Entries named with forward slashes, as the zip format has them (Windows PowerShell's
# Compress-Archive writes backslashes, which other unpackers take as part of the name).
Add-Type -AssemblyName System.IO.Compression, System.IO.Compression.FileSystem
$archive = [System.IO.Compression.ZipFile]::Open($zip, 'Create')
try {
    foreach ($file in Get-ChildItem -LiteralPath $stage -Recurse -File) {
        $entry = 'VCRR/' + $file.FullName.Substring($stage.Length + 1).Replace('\', '/')
        $null = [System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive, $file.FullName, $entry, 'Optimal')
    }
} finally {
    $archive.Dispose()
}
$zipHash = (Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash.ToLowerInvariant()
"$zipHash  $name.zip" | Set-Content -LiteralPath "$zip.sha256" -Encoding ASCII
Remove-Item -LiteralPath $work -Recurse -Force
Write-Host "$zip"
Write-Host "sha256 $zipHash"
