$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
[Console]::OutputEncoding = New-Object System.Text.UTF8Encoding($false)
$repo = 'https://github.com/Ntdpz/NZN-TRIM/releases/download'
$target = $env:NZN_UPDATE_TARGET
$folder = [IO.Path]::GetDirectoryName($target)
$asset = $env:NZN_UPDATE_ASSET
$work = $env:NZN_UPDATE_WORK

function Confirm-Download($path) {
    if ((Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash -ne $env:NZN_UPDATE_HASH) {
        throw 'The downloaded update failed its SHA-256 check.'
    }
}

try {
    switch ($env:NZN_UPDATE_ACTION) {
        'check' {
            [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
            $release = Invoke-RestMethod -UseBasicParsing -TimeoutSec 20 -MaximumRedirection 0 -Uri 'https://api.github.com/repos/Ntdpz/NZN-TRIM/releases/latest'
            $tag = $release.tag_name
            if ($tag -cnotmatch '^v[0-9]+\.[0-9]+\.[0-9]+$') { throw 'Unexpected release tag.' }
            if ($release.draft -or $release.prerelease -or
                [version]($tag.Substring(1)) -le [version]$env:NZN_UPDATE_VERSION) {
                'null'
                break
            }

            $registry = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\NZN-TRIM_is1'
            $location = (Get-ItemProperty -LiteralPath $registry -ErrorAction SilentlyContinue).InstallLocation
            $name = if ($location -and $target -eq (Join-Path $location 'NZN-TRIM.exe')) {
                'NZN-TRIM-Setup.exe'
            } else {
                'NZN-TRIM.exe'
            }
            $download = $release.assets | Where-Object { $_.name -ceq $name -and $_.state -eq 'uploaded' }
            if ($download.digest -cnotmatch '^sha256:[0-9a-f]{64}$' -or
                $download.browser_download_url -cne "$repo/$tag/$name") {
                throw "Release $tag has no verifiable $name."
            }
            @{ tag = $tag; name = $name; hash = $download.digest.Substring(7) } | ConvertTo-Json -Compress
        }
        'download' {
            [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
            Invoke-WebRequest -UseBasicParsing -TimeoutSec 180 -Uri "$repo/$env:NZN_UPDATE_TAG/$env:NZN_UPDATE_NAME" -OutFile $asset
            Confirm-Download $asset
        }
        'apply' {
            $backup = $null
            $stage = $null
            $ready = Join-Path $work 'ready'
            $parentProcess = Get-Process -Id ([int]$env:NZN_UPDATE_PID) -ErrorAction SilentlyContinue
            try {
                if ($parentProcess -and !$parentProcess.WaitForExit(30000)) {
                    throw 'Close NZN-TRIM and try the update again.'
                }
                Confirm-Download $asset
                if ($env:NZN_UPDATE_NAME -eq 'NZN-TRIM-Setup.exe') {
                    $setup = Start-Process -FilePath $asset -PassThru -Wait -ArgumentList @(
                        '/SP-', '/SILENT', '/SUPPRESSMSGBOXES', '/NORESTART', '/RESTARTEXITCODE=9',
                        '/NOCLOSEAPPLICATIONS', ('/DIR="' + $folder + '"')
                    )
                    if ($setup.ExitCode -ne 0) { throw "Setup exited with code $($setup.ExitCode)." }
                    Start-Process -FilePath $target -WorkingDirectory $folder
                } else {
                    $token = [guid]::NewGuid().ToString('N')
                    $stage = Join-Path $folder ".nzn-update-$token.exe"
                    $backup = Join-Path $folder ".nzn-backup-$token.exe"
                    [IO.File]::Copy($asset, $stage)
                    [IO.File]::Replace($stage, $target, $backup)
                    try {
                        $env:NZN_UPDATE_READY = $ready
                        $app = Start-Process -FilePath $target -WorkingDirectory $folder -PassThru
                        $deadline = [DateTime]::UtcNow.AddSeconds(25)
                        while (![IO.File]::Exists($ready) -and !$app.HasExited -and [DateTime]::UtcNow -lt $deadline) {
                            Start-Sleep -Milliseconds 150
                        }
                        if (![IO.File]::Exists($ready)) { throw 'The new version did not confirm startup.' }
                    } catch {
                        if (!$app -or $app.HasExited) {
                            [IO.File]::Replace($backup, $target, [NullString]::Value)
                            Remove-Item Env:NZN_UPDATE_READY -ErrorAction SilentlyContinue
                            Start-Process -FilePath $target -WorkingDirectory $folder
                            throw 'The new version failed to start. The previous version was restored.'
                        }
                        throw "Startup could not be confirmed. The previous executable is at $backup."
                    }
                    [IO.File]::Delete($backup)
                }
            } finally {
                if ($stage) { [IO.File]::Delete($stage) }
                [IO.File]::Delete($ready)
                [IO.File]::Delete($asset)
                [IO.Directory]::Delete($work)
            }
        }
        default { throw 'Unknown update action.' }
    }
} catch {
    if ($env:NZN_UPDATE_ACTION -eq 'apply') {
        Add-Type -AssemblyName System.Windows.Forms
        [void][Windows.Forms.MessageBox]::Show($_.Exception.Message, 'NZN-TRIM update')
    } else {
        [Console]::Error.WriteLine($_.Exception.Message)
    }
    exit 1
}
