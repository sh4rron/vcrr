# DLSS's, Streamline's, FSR's and XeSS's libraries: NVIDIA's, AMD's and Intel's own files, which the
# package carries in bin\dlss, bin\streamline, bin\fsr and bin\xess (tools\package.ps1 checks them
# against the pins here, or the signature of the maker an archive's files carry).
# A set missing from bin\ is fetched again from their public repositories on GitHub when the user
# agrees.
#
# configure.ps1 calls Get-UpscalerLibraries: a set whose files are all there is not asked about, one
# with a file missing is asked about, and yes downloads what is missing. Running configure.cmd again
# asks again about a set that is not there. Without a set the game runs without it: without DLSS and
# FSR on its own upscaler, without Streamline with no DLSS frame generation; launch.ps1 names the
# sets that are not there (Get-MissingFiles) and starts the game. A download that fails (no network)
# says so.
#
# DLSS's and FSR's files are taken one by one at a fixed commit of their repository, each kept only
# if its SHA-256 is the one here. Streamline's and XeSS's are published inside their release
# archives: the archive is downloaded, checked by its SHA-256, the files named here are taken out of
# it and the archive is deleted.

# The sets: for each its folder's name in bin\, what it is, and where its files come from.
function Get-LibrarySets {
    @(
        @{
            name  = 'dlss'
            what  = 'NVIDIA DLSS 310.9.16 (upscaling and Ray Reconstruction on RTX cards)'
            from  = 'github.com/NVIDIA/DLSS'
            size  = 'about 107 MB'
            base  = 'https://github.com/NVIDIA/DLSS/raw/9981c6350dc58c0ce21f024fd65e31e851c31689/lib/Windows_x86_64/rel'
            files = [ordered]@{
                'nvngx_dlss.dll'  = 'd00b5b0ab29c3ca101b70c3a5ecb3a01b7ef33766a3383a28a18623083e6123e'
                'nvngx_dlssd.dll' = 'b49435ae346f227feafe7bbe937d88277ea0ee7323975ec06488f377fdb46cee'
            }
        },
        @{
            name    = 'streamline'
            what    = 'NVIDIA Streamline 2.14.16 (DLSS frame generation on RTX 40 and 50 cards)'
            from    = 'github.com/NVIDIA-RTX/Streamline'
            size    = 'a 276 MB archive, of which 10 MB is kept'
            archive = 'https://github.com/NVIDIA-RTX/Streamline/releases/download/v2.14.16/streamline-sdk-v2.14.16.zip'
            sha256  = '32041e51db0cab709a271b72a352281b690c2abbd669a827809401a5dd23956b'
            inside  = 'bin/x64/'
            signer  = 'NVIDIA Corporation'
            files   = [ordered]@{
                'sl.interposer.dll' = ''
                'sl.common.dll'     = ''
                'sl.dlss_g.dll'     = ''
                'sl.reflex.dll'     = ''
                'sl.pcl.dll'        = ''
                'nvngx_dlssg.dll'   = ''
            }
        },
        @{
            name  = 'fsr'
            what  = 'AMD FidelityFX 2.4.0 (FSR upscaling and frame generation on any card)'
            from  = 'github.com/GPUOpen-LibrariesAndSDKs/FidelityFX-SDK'
            size  = 'about 84 MB'
            base  = 'https://github.com/GPUOpen-LibrariesAndSDKs/FidelityFX-SDK/raw/7539ae8b6568ad29ed78a753404351daf3b5cca7/Kits/FidelityFX/signedbin'
            files = [ordered]@{
                'amd_fidelityfx_loader_dx12.dll'          = 'e2191d3c0828be45eb8affd4e3ec0378f2293adc345b772a7170edcf3b021ecb'
                'amd_fidelityfx_upscaler_dx12.dll'        = 'aad4fccccb29084a655f9a4f9f613bd22c8c03fb4a0f8840148cc6543b4ccace'
                'amd_fidelityfx_framegeneration_dx12.dll' = 'e6843252f58b0341a0d80f6a20bc0d840643ee95bc48c22cac08745344577bb6'
            }
        },
        @{
            name    = 'xess'
            what    = 'Intel XeSS SDK 3.0.2 (XeSS upscaling and frame generation on any card, chosen in the F10 menu)'
            from    = 'github.com/intel/xess'
            size    = 'a 73 MB archive, of which a few MB is kept'
            archive = 'https://github.com/intel/xess/releases/download/v3.0.2/XeSS_SDK_3.0.2.zip'
            sha256  = '88b8a373f30e33f3558a77a93e634f11b8132fc3047ea1a8edeead32b8471990'
            inside  = 'bin/'
            signer  = 'Intel Corporation'
            files   = [ordered]@{
                'libxess.dll'    = ''
                'libxess_fg.dll' = ''
                'libxell.dll'    = ''
            }
        }
    )
}

# The files of a set that are not in its folder under $Bin.
function Get-MissingFiles([string]$Bin, $Set) {
    $dir = Join-Path $Bin $Set.name
    @($Set.files.Keys | Where-Object { -not (Test-Path -LiteralPath (Join-Path $dir $_)) })
}

# Asks about each set with a file missing and downloads what is missing of those agreed to.
function Get-UpscalerLibraries([string]$Bin) {
    foreach ($s in Get-LibrarySets) {
        $dir = Join-Path $Bin $s.name
        $missing = @(Get-MissingFiles $Bin $s)
        Write-Host ''
        if ($missing.Count -eq 0) {
            Write-Host "$($s.what): in $dir"
            continue
        }
        Write-Host "$($s.what) is not in this folder."
        $answer = Read-Host "Download it now from $($s.from) ($($s.size))? [Y/n]"
        if ($answer -match '^\s*n') {
            Write-Host 'not downloaded; configure.cmd asks again'
            continue
        }
        try {
            # Windows PowerShell 5.1: TLS 1.2 is not on by default there, and its progress display makes
            # a download many times slower.
            [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
            $ProgressPreference = 'SilentlyContinue'
            New-Item -ItemType Directory -Force $dir | Out-Null
            if ($s.archive) {
                $part = Join-Path $dir 'archive.part'
                Write-Host '  the archive ...'
                Invoke-WebRequest -Uri $s.archive -OutFile $part -UseBasicParsing
                $hash = (Get-FileHash -Algorithm SHA256 -LiteralPath $part).Hash
                if ($hash -ne $s.sha256) {
                    Remove-Item -LiteralPath $part
                    throw "the archive is not the file expected (its SHA-256 is $hash)"
                }
                Add-Type -AssemblyName System.IO.Compression.FileSystem
                $zip = [IO.Compression.ZipFile]::OpenRead($part)
                try {
                    foreach ($f in $missing) {
                        # At the archive's top, or in the one folder it may wrap everything in.
                        $entry = $zip.Entries | Where-Object { $_.FullName -eq "$($s.inside)$f" -or $_.FullName.EndsWith("/$($s.inside)$f") } |
                            Sort-Object { $_.FullName.Length } | Select-Object -First 1
                        if (-not $entry) { throw "the archive has no $($s.inside)$f" }
                        [IO.Compression.ZipFileExtensions]::ExtractToFile($entry, (Join-Path $dir $f), $true)
                    }
                } finally {
                    $zip.Dispose()
                }
                Remove-Item -LiteralPath $part
            } else {
                foreach ($f in $missing) {
                    $part = Join-Path $dir "$f.part"
                    Write-Host "  $f ..."
                    Invoke-WebRequest -Uri "$($s.base)/$f" -OutFile $part -UseBasicParsing
                    $hash = (Get-FileHash -Algorithm SHA256 -LiteralPath $part).Hash
                    if ($hash -ne $s.files[$f]) {
                        Remove-Item -LiteralPath $part
                        throw "$f is not the file expected (its SHA-256 is $hash)"
                    }
                    Move-Item -LiteralPath $part -Destination (Join-Path $dir $f) -Force
                }
            }
            Write-Host "  in $dir"
        } catch {
            Write-Warning "not downloaded: $($_.Exception.Message). The game runs without it; configure.cmd asks again."
        }
    }
}
