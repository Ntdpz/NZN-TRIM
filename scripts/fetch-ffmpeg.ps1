$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'

$root = Split-Path $PSScriptRoot
$bin = Join-Path $root 'bin'
$toolHashes = [ordered]@{
    'ffmpeg.exe' = 'ABA2CC7ECCCC3ADCA53D95C0EFA8085D05EC9E34C7741A202DA8265271B2037E'
    'ffprobe.exe' = 'F0085D59F972789879D0827BE2DF93D4D1DD842D37A814520DBD6732BCAEA971'
}
$archiveUrl = 'https://github.com/FFmpeg-Builds/FFmpeg-Builds/releases/download/autobuild-2026-12-21-12-44/ffmpeg-n8.1.4-43-gfc652537fd-win64-lgpl-8.1.zip'
$archiveHash = 'B98F12E741DFBF29EFAA58D9501A1BE39BB695D64000D52C7831ED79DE238005'

$missing = @($toolHashes.Keys | Where-Object {
    $path = Join-Path $bin $_
    !(Test-Path -LiteralPath $path -PathType Leaf) -or (Get-FileHash -LiteralPath $path).Hash -ne $toolHashes[$_]
})
if ($missing.Count -eq 0) {
    Write-Output 'FFmpeg and FFprobe are ready.'
    return
}

$stage = Join-Path ([IO.Path]::GetTempPath()) ('nzn-trim-media-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $stage | Out-Null
$archive = Join-Path $stage 'ffmpeg.zip'
try {
    Invoke-WebRequest -Uri $archiveUrl -OutFile $archive
    if ((Get-FileHash -LiteralPath $archive).Hash -ne $archiveHash) {
        throw 'FFmpeg archive checksum mismatch.'
    }

    $zip = [IO.Compression.ZipFile]::OpenRead($archive)
    try {
        foreach ($name in $missing) {
            $entries = @($zip.Entries | Where-Object FullName -Like "*/bin/$name")
            if ($entries.Count -ne 1) { throw "FFmpeg archive must contain one bin/$name." }
            $staged = Join-Path $stage $name
            [IO.Compression.ZipFileExtensions]::ExtractToFile($entries[0], $staged)
            if ((Get-FileHash -LiteralPath $staged).Hash -ne $toolHashes[$name]) {
                throw "Checksum mismatch for $name."
            }
        }
    } finally {
        $zip.Dispose()
    }

    New-Item -ItemType Directory -Path $bin -Force | Out-Null
    foreach ($name in $missing) {
        Copy-Item -LiteralPath (Join-Path $stage $name) -Destination (Join-Path $bin $name) -Force
    }
    Write-Output 'FFmpeg and FFprobe are ready.'
} finally {
    foreach ($file in @($archive) + @($toolHashes.Keys | ForEach-Object { Join-Path $stage $_ })) {
        if (Test-Path -LiteralPath $file) { Remove-Item -LiteralPath $file }
    }
    Remove-Item -LiteralPath $stage
}
