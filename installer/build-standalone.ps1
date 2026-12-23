$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
Push-Location $root
try {
    cargo build --release --locked --features standalone
    if ($LASTEXITCODE) { throw 'Standalone build failed' }
    New-Item -ItemType Directory -Force dist | Out-Null
    $staged = Join-Path $root ('dist/.nzn-trim-' + [guid]::NewGuid().ToString('N'))
    try {
        Copy-Item -LiteralPath target/release/nzn-trim.exe -Destination $staged
        $app = [IO.File]::Open($staged, [IO.FileMode]::Append, [IO.FileAccess]::Write)
        try {
            $lengths = foreach ($name in 'ffmpeg.exe', 'ffprobe.exe') {
                $start = $app.Position
                $inputFile = [IO.File]::OpenRead((Join-Path $root "bin/$name"))
                try {
                    $gzip = [IO.Compression.GZipStream]::new($app, [IO.Compression.CompressionLevel]::Optimal, $true)
                    try { $inputFile.CopyTo($gzip) } finally { $gzip.Dispose() }
                } finally {
                    $inputFile.Dispose()
                }
                [uint64]($app.Position - $start)
            }
            $footer = [IO.BinaryWriter]::new($app, [Text.Encoding]::ASCII, $true)
            try {
                foreach ($length in $lengths) { $footer.Write([uint64]$length) }
                $footer.Write([Text.Encoding]::ASCII.GetBytes('NZNTOOLS'))
            } finally {
                $footer.Dispose()
            }
        } finally {
            $app.Dispose()
        }
        $destination = Join-Path $root 'dist/NZN-TRIM.exe'
        [IO.File]::Move($staged, $destination, $true)
    } finally {
        if (Test-Path -LiteralPath $staged) { Remove-Item -LiteralPath $staged }
    }
} finally {
    Pop-Location
}
